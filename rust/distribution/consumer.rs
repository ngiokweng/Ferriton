//! This consumer is copied outside the checkout and depends only on the SDK facade.
use ferriton::{Architecture, ArmContext, ExecutionFault, Instruction, MemoryAccess};
use std::{cell::RefCell, rc::Rc};

fn main() -> Result<(), String> {
    for (arch, thumb, bytes, input, output) in [
        (
            Architecture::Aarch64,
            false,
            &0x91000401u32.to_le_bytes()[..],
            "x0",
            "x1",
        ),
        (
            Architecture::Arm32,
            false,
            &0xe2801001u32.to_le_bytes()[..],
            "r0",
            "r1",
        ),
        (
            Architecture::Arm32,
            true,
            &0x1c41u16.to_le_bytes()[..],
            "r0",
            "r1",
        ),
    ] {
        let mut ctx = ArmContext::new();
        ctx.set_architecture(arch);
        ctx.set_thumb(thumb);
        let source = ctx.register(input)?;
        let destination = ctx.register(output)?;
        ctx.write_register(&source, &41u32.into(), false)?;
        let variable = ctx.symbolize_register(&source, "input".into())?;
        let instruction = Rc::new(RefCell::new(Instruction::at(0x1000, bytes)?));
        assert_eq!(ctx.processing(&instruction)?, ExecutionFault::NoFault);
        assert_eq!(ctx.read_register(&destination, false)?, 42u32.into());
        let result = ctx.register_ast(&destination)?;
        assert!(result.is_symbolized());
        assert_eq!(result.evaluate(), 42u32.into());
        let memory = MemoryAccess::new(0x2000, 4)?;
        ctx.write_memory(&memory, &0x11223344u32.into(), false)?;
        assert_eq!(ctx.read_memory(&memory, false)?, 0x11223344u32.into());
        assert_eq!(variable.borrow().alias_bytes(), b"input");
        println!("{arch:?} thumb={thumb}: execution, symbolic dependency, memory OK");
    }
    let image = ferriton::stubs::StubImage::aarch64_libc();
    assert_eq!(image.code.len(), 79_935);
    assert_eq!(image.symbols.len(), 79);
    assert!(image.symbol_address(0x400000, "strlen").is_some());
    assert!(image.symbol_address(0x400000, "missing").is_none());
    println!("SDK consumer passed; 13 cores; libc image 79935 bytes / 79 symbols");
    backend_runtime()?;
    Ok(())
}

fn backend_runtime() -> Result<(), String> {
    #[cfg(any(feature = "z3", feature = "bitwuzla", feature = "llvm"))]
    let ast = ferriton::AstContext::shared(ferriton::AstContext::default_modes());
    #[cfg(any(feature = "z3", feature = "bitwuzla", feature = "llvm"))]
    let value = ferriton::AstContext::bitvector(&ast, 42u8.into(), 64)?;
    #[cfg(any(feature = "z3", feature = "bitwuzla"))]
    let predicate = ferriton::AstContext::equal(&ast, &value, &value)?;
    #[cfg(any(feature = "z3", feature = "bitwuzla"))]
    let mut solver = ferriton::solver::SolverEngine::new();
    #[cfg(feature = "z3")]
    {
        solver.set_solver(ferriton::solver::SolverKind::Z3)?;
        assert!(solver.is_sat(Some(&predicate), None, 0, None)?);
        println!("SDK Z3 runtime OK");
    }
    #[cfg(feature = "bitwuzla")]
    {
        solver.set_solver(ferriton::solver::SolverKind::Bitwuzla)?;
        assert!(solver.is_sat(Some(&predicate), None, 0, None)?);
        println!("SDK Bitwuzla runtime OK");
    }
    #[cfg(feature = "llvm")]
    {
        let ir = ferriton::llvm::lift_to_llvm(&value, "sdk_probe", true)?;
        assert!(ir.contains("@sdk_probe"));
        assert!(ir.contains("ret i64 42"));
        println!("SDK LLVM runtime OK");
    }
    Ok(())
}
