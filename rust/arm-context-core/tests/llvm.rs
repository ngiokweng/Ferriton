//! LLVM capability guards, scoped calls and native ARM producer/consumer witnesses.
use ferriton_arm_context_core::{Architecture, ArmContext};
#[cfg(feature = "llvm")]
use ferriton_arm_context_core::{CallbackId, ExecutionFault};
use ferriton_ast_foundation_core::AstContext;
#[cfg(feature = "llvm")]
use ferriton_ast_foundation_core::{Instruction, print_node};
#[cfg(feature = "llvm")]
use serde_json::Value;
#[cfg(feature = "llvm")]
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

#[test]
fn llvm_feature_and_lifecycle_guards_keep_native_precedence() -> Result<(), String> {
    let mut owner = ArmContext::new();
    let literal = AstContext::bitvector(&owner.ast_context(), 42u8.into(), 8)?;
    let guard = "Context::checkLifting(): Lifting engine is undefined, you should define an architecture first.";
    assert_eq!(
        owner.lift_to_llvm(None, "f", false).err().as_deref(),
        Some(guard)
    );
    assert_eq!(
        owner.simplify_ast_via_llvm(None).err().as_deref(),
        Some(guard)
    );
    for architecture in [Architecture::Aarch64, Architecture::Arm32] {
        owner.set_architecture(architecture);
        #[cfg(feature = "llvm")]
        {
            assert!(
                owner
                    .lift_to_llvm(Some(&literal), "f", false)?
                    .contains("ret i8 42")
            );
            assert_eq!(
                owner
                    .simplify_ast_via_llvm(Some(&literal))?
                    .ok_or("missing literal")?
                    .evaluate(),
                42u8.into()
            );
        }
        #[cfg(not(feature = "llvm"))]
        {
            assert_eq!(
                owner.lift_to_llvm(None, "f", false).err().as_deref(),
                Some("Context::liftToLLVM(): Triton not built with LLVM")
            );
            assert_eq!(
                owner.simplify_ast_via_llvm(None).err().as_deref(),
                Some("Context::simplifyAstViaLLVM(): Triton not built with LLVM")
            );
        }
        assert!(
            owner
                .simplify_with_backends(Some(&literal), false, false)?
                .ok_or("missing callback result")?
                .ptr_eq(&literal)
        );
        owner.remove_engines();
        assert_eq!(
            owner.lift_to_llvm(None, "f", false).err().as_deref(),
            Some(guard)
        );
        owner.init_engines()?;
    }
    Ok(())
}

#[cfg(feature = "llvm")]
#[test]
fn scoped_llvm_calls_preserve_owners_and_skip_symbolic_callbacks() -> Result<(), String> {
    use ferriton_numeric_core::BinaryOp;
    let mut owner = ArmContext::new();
    owner.set_architecture(Architecture::Aarch64);
    let variable = owner.new_symbolic_variable(8, "callback_input".into())?;
    let ast = owner.ast_context();
    let node = AstContext::variable(&ast, variable.clone())?;
    let zero = AstContext::bitvector(&ast, 0u8.into(), 8)?;
    let expanded = AstContext::binary(&ast, BinaryOp::Add, &node, &zero)?;
    let observed = Rc::new(Cell::new(0));
    let seen = observed.clone();
    owner.on_register_read(CallbackId(142), move |scope, _| {
        assert!(
            scope
                .lift_to_llvm(Some(&expanded), "scoped", true)?
                .contains("ret i8 %SymVar_0")
        );
        let result = scope
            .simplify_ast_via_llvm(Some(&expanded))?
            .ok_or("missing scoped output")?;
        assert!(result.ptr_eq(&node));
        let expression = scope.new_expression(Some(&expanded), String::new())?;
        assert!(
            scope
                .lift_expression_to_llvm(&expression, "expression", false)?
                .contains("add i8")
        );
        assert!(
            scope
                .simplify_with_backends(Some(&expanded), false, true)?
                .is_some()
        );
        seen.set(seen.get() + 1);
        Ok(())
    });
    let register = owner.register("x0")?;
    owner.read_register(&register, true)?;
    assert_eq!(observed.get(), 1);
    owner.set_concrete_variable_value(&variable, 73u8.into())?;
    assert_eq!(owner.symbolic_variables()?.len(), 1);
    Ok(())
}

#[test]
fn solver_dispatch_wins_when_both_backends_are_selected() -> Result<(), String> {
    let mut owner = ArmContext::new();
    owner.set_architecture(Architecture::Aarch64);
    let literal = AstContext::bitvector(&owner.ast_context(), 9u8.into(), 8)?;
    let solver = owner.simplify_ast_via_solver(Some(&literal));
    let both = owner.simplify_with_backends(Some(&literal), true, true);
    match (solver, both) {
        (Ok(a), Ok(Some(b))) => assert_eq!(a.evaluate(), b.evaluate()),
        (Err(a), Err(b)) => assert_eq!(a, b),
        _ => return Err("backend precedence changed".into()),
    }
    Ok(())
}

#[cfg(feature = "llvm")]
#[test]
fn executed_arm_producers_and_consumers_match_native_llvm() -> Result<(), String> {
    let expected: Value =
        serde_json::from_str(include_str!("../../llvm-fixtures/native-guest.json"))
            .map_err(|e| e.to_string())?;
    for (index, (architecture, thumb, codes)) in [
        (
            Architecture::Aarch64,
            false,
            [0x2a2003e1u32, 0x11000421, 0x11000443],
        ),
        (
            Architecture::Arm32,
            false,
            [0xe1e01000, 0xe2811001, 0xe2823001],
        ),
        (Architecture::Arm32, true, [0x43c1, 0x1c49, 0x1c53]),
    ]
    .into_iter()
    .enumerate()
    {
        let mut owner = ArmContext::new();
        owner.set_architecture(architecture);
        owner.set_thumb(thumb);
        let a64 = architecture == Architecture::Aarch64;
        let registers = (0..4)
            .map(|i| owner.register(&format!("{}{i}", if a64 { "w" } else { "r" })))
            .collect::<Result<Vec<_>, _>>()?;
        owner.write_register(&registers[0], &37u32.into(), false)?;
        let variable = owner.symbolize_register(&registers[0], "guest_input".into())?;
        for (i, code) in codes[..2].iter().enumerate() {
            let bytes = code.to_le_bytes();
            let inst = Rc::new(RefCell::new(Instruction::at(
                0x4000 + i as u64 * if thumb { 2 } else { 4 },
                &bytes[..if thumb { 2 } else { 4 }],
            )?));
            assert_eq!(owner.processing(&inst)?, ExecutionFault::NoFault);
        }
        let source = owner.register_ast(&registers[1])?;
        let before = print_node(&source)?;
        let solver = owner.get_solver()?;
        assert_eq!(
            owner.lift_to_llvm(Some(&source), "guest", true)?,
            expected[index]["ir"]
        );
        let output = owner
            .simplify_ast_via_llvm(Some(&source))?
            .ok_or("Missing LLVM output")?;
        assert_eq!(before, expected[index]["input"]);
        assert_eq!(print_node(&output)?, expected[index]["output"]);
        assert_eq!(output.get_hash().to_string(), expected[index]["hash"]);
        assert_eq!(output.bitvector_size(), expected[index]["width"]);
        assert_eq!(output.level(), expected[index]["level"]);
        assert_eq!(owner.get_solver()?, solver);
        let assigned = if a64 {
            AstContext::zx(&owner.ast_context(), 32, &output)?
        } else {
            output.clone()
        };
        let expr = owner.new_expression(Some(&assigned), "LLVM guest value".into())?;
        let destination = if a64 {
            owner.register("x2")?
        } else {
            registers[2].clone()
        };
        owner.assign_register_expression(&expr, &destination)?;
        let bytes = codes[2].to_le_bytes();
        let inst = Rc::new(RefCell::new(Instruction::at(
            0x5000,
            &bytes[..if thumb { 2 } else { 4 }],
        )?));
        assert_eq!(owner.processing(&inst)?, ExecutionFault::NoFault);
        let mut values = Vec::new();
        for value in [0u32, 1, 37, u32::MAX] {
            owner.set_concrete_variable_value(&variable, value.into())?;
            values.push(vec![
                source.evaluate().to_string(),
                output.evaluate().to_string(),
                owner.register_ast(&registers[3])?.evaluate().to_string(),
            ]);
        }
        assert_eq!(
            serde_json::to_value(values).map_err(|e| e.to_string())?,
            expected[index]["values"]
        );
        assert_eq!(print_node(&source)?, before);
        assert_eq!(expected[index]["source_unchanged"], true);
    }
    Ok(())
}
