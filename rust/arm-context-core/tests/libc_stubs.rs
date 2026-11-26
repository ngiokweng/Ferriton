//! Public stub data, ownership and real guest-call acceptance tests.

use ferriton_arm_context_core::{
    Architecture, ArmContext, ExecutionFault,
    stubs::{StubImage, aarch64::libc},
};
use ferriton_ast_foundation_core::Instruction;
use std::{cell::RefCell, rc::Rc};

#[test]
fn entire_catalog_is_sorted_unique_and_inside_the_image() {
    assert_eq!(libc::CODE.len(), 79_935);
    assert_eq!(libc::SYMBOLS.len(), 79);
    assert!(libc::SYMBOLS.windows(2).all(|pair| pair[0].0 < pair[1].0));
    for &(name, offset) in libc::SYMBOLS {
        assert!(offset < libc::CODE.len() as u64, "{name}");
        assert_eq!(libc::symbol_address(0x4000, name), Some(0x4000 + offset));
    }
}

#[test]
fn relocation_wraps_and_names_are_exact() {
    let image = StubImage::aarch64_libc();
    for &(name, offset) in libc::SYMBOLS {
        assert_eq!(
            libc::symbol_address(u64::MAX, name),
            Some(offset.wrapping_sub(1))
        );
        assert_eq!(
            image.symbol_address(u64::MAX, name),
            libc::symbol_address(u64::MAX, name)
        );
    }
    for name in ["", "STRLEN", "strlen\0", "字元", "missing"] {
        assert_eq!(libc::symbol_address(0, name), None);
        assert_eq!(image.symbol_address(0, name), None);
    }
}

#[test]
fn owned_patches_do_not_modify_other_images_or_static_defaults() {
    let first = StubImage::aarch64_libc();
    let mut patched = first.clone();
    patched.code[0] ^= 0xff;
    patched.symbols.insert("strlen".into(), 0);
    patched.symbols.insert("new".into(), 7);
    patched.symbols.remove("memcpy");
    assert_ne!(patched.code[0], first.code[0]);
    assert_ne!(patched.symbols, first.symbols);
    assert_eq!(StubImage::aarch64_libc(), first);
    assert_eq!(libc::CODE, first.code);
}

#[test]
fn full_guest_image_loads_and_can_be_invalidated() -> Result<(), String> {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Aarch64);
    ctx.write_memory_area(0x4000, libc::CODE, false)?;
    assert!(ctx.is_memory_area_defined(0x4000, libc::CODE.len())?);
    assert_eq!(
        ctx.read_memory_area(0x4000, libc::CODE.len(), false)?,
        libc::CODE
    );
    ctx.clear_memory_area(0x4000, libc::CODE.len())?;
    assert!(!ctx.is_memory_area_defined(0x4000, libc::CODE.len())?);
    Ok(())
}

fn call(
    name: &str,
    data: &[u8],
    value: u64,
    symbolic: bool,
) -> Result<(u64, Vec<u8>, bool), String> {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Aarch64);
    ctx.write_memory_area(0x4000, libc::CODE, false)?;
    let mut input = data.to_vec();
    input.push(0);
    ctx.write_memory_area(0x20000, &input, false)?;
    ctx.write_memory_area(0x21000, &[0x55; 32], false)?;
    let args = match name {
        "memcpy" => [0x21000, 0x20000, data.len() as u64],
        "memset" => [0x21000, value, data.len() as u64],
        "abs" | "ffs" | "toupper" => [value, 0, 0],
        _ => [0x20000, 0x20000, data.len() as u64],
    };
    for (name, value) in [
        ("sp", 0x30000),
        ("x30", 0x1000),
        ("x0", args[0]),
        ("x1", args[1]),
        ("x2", args[2]),
    ] {
        let register = ctx.register(name)?;
        ctx.write_register(&register, &value.into(), false)?;
    }
    let result = ctx.register("x0")?;
    let _input = if symbolic {
        Some(ctx.symbolize_register(&result, "argument".into())?)
    } else {
        None
    };
    let pc_register = ctx.register("pc")?;
    let mut pc = libc::symbol_address(0x4000, name).ok_or("Unknown stub")?;
    for _ in 0..4096 {
        if pc == 0x1000 {
            let root = ctx.register_ast(&result)?;
            return Ok((
                ctx.read_register(&result, false)?
                    .iter_u64_digits()
                    .next()
                    .unwrap_or(0),
                ctx.read_memory_area(0x21000, 32, false)?,
                root.is_symbolized(),
            ));
        }
        let bytes = ctx.read_memory_area(pc, 4, false)?;
        let inst = Rc::new(RefCell::new(Instruction::at(pc, &bytes)?));
        assert_eq!(ctx.processing(&inst)?, ExecutionFault::NoFault);
        pc = ctx
            .read_register(&pc_register, false)?
            .iter_u64_digits()
            .next()
            .unwrap_or(0);
    }
    Err("Stub failed to return within the test instruction budget".into())
}

#[test]
fn real_libc_calls_return_and_write_expected_results() -> Result<(), String> {
    assert_eq!(call("strlen", b"Ferriton", 0, false)?.0, 8);
    assert_eq!(call("strlen", b"a\0tail", 0, false)?.0, 1);
    assert_eq!(call("strcmp", b"Ferriton", 0, false)?.0, 0);
    assert_eq!(call("atoi", b"-42", 0, false)?.0, (-42i64) as u64);
    assert_eq!(call("abs", b"", 37, false)?.0, 37);
    assert_eq!(call("ffs", b"", 8, false)?.0, 4);
    assert_eq!(call("toupper", b"", 97, false)?.0, 65);
    let copied = call("memcpy", b"Ferriton", 0, false)?;
    assert_eq!(copied.0, 0x21000);
    assert_eq!(&copied.1[..8], b"Ferriton");
    assert_eq!(&copied.1[8..], &[0x55; 24]);
    let filled = call("memset", b"12345678", 0xab, false)?;
    assert_eq!(filled.0, 0x21000);
    assert_eq!(&filled.1[..8], &[0xab; 8]);
    assert_eq!(&filled.1[8..], &[0x55; 24]);
    Ok(())
}

#[test]
fn guest_scalar_calls_retain_native_symbolic_dependencies() -> Result<(), String> {
    // The native ffs path computes its concrete bit position through branches.
    for (name, input, expected, symbolized) in [
        ("abs", 37, 37, true),
        ("ffs", 8, 4, false),
        ("toupper", 97, 65, true),
    ] {
        let result = call(name, b"", input, true)?;
        assert_eq!(result.0, expected);
        assert_eq!(result.2, symbolized, "{name}");
    }
    Ok(())
}
