//! Public Context Synthesis callers, lifecycle/scoped access and native ARM guest witnesses.

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, ExecutionFault};
use ferriton_ast_foundation_core::{AstContext, Instruction, print_node};
use ferriton_numeric_core::{BinaryOp, UnaryOp};
use serde_json::Value;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

#[test]
fn executed_arm_producers_and_consumers_match_native_synthesis() -> Result<(), String> {
    let expected: Value =
        serde_json::from_str(include_str!("../../synthesis-fixtures/native-guest.json"))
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
        let result = owner.synthesize(&source, false, true, false)?;
        assert!(result.successful());
        let output = result.output().ok_or("Missing synthesis output")?;
        assert_eq!(before, expected[index]["input"]);
        assert_eq!(print_node(&output)?, expected[index]["output"]);
        assert_eq!(output.get_hash().to_string(), expected[index]["hash"]);
        assert_eq!(output.bitvector_size(), expected[index]["width"]);
        assert_eq!(output.level(), expected[index]["level"]);
        assert!(
            result
                .input()
                .ok_or("Missing retained input")?
                .ptr_eq(&source)
        );
        assert_eq!(owner.get_solver()?, solver);
        let assigned = if a64 {
            AstContext::zx(&owner.ast_context(), 32, &output)?
        } else {
            output.clone()
        };
        let expr = owner.new_expression(Some(&assigned), "synthesized guest value".into())?;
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

#[test]
fn symbolic_guard_and_scoped_synthesis_follow_the_live_owner() -> Result<(), String> {
    let mut owner = ArmContext::new();
    let literal = AstContext::bitvector(&owner.ast_context(), 1u8.into(), 8)?;
    let guard = "Context::checkSymbolic(): Symbolic engine is undefined, you should define an architecture first.";
    assert_eq!(
        owner.synthesize_default(&literal).err().as_deref(),
        Some(guard)
    );
    owner.set_architecture(Architecture::Aarch64);
    let variable = owner.new_symbolic_variable(8, "callback_input".into())?;
    let node = AstContext::variable(&owner.ast_context(), variable)?;
    let expanded = AstContext::binary(&owner.ast_context(), BinaryOp::Add, &node, &literal)?;
    let input = AstContext::unary(&owner.ast_context(), UnaryOp::Not, &expanded)?;
    let negative = AstContext::unary(
        &owner.ast_context(),
        UnaryOp::Neg,
        &AstContext::binary(
            &owner.ast_context(),
            BinaryOp::Add,
            &node,
            &AstContext::bitvector(&owner.ast_context(), 0u8.into(), 8)?,
        )?,
    )?;
    let seen = Rc::new(Cell::new(0));
    let observe = seen.clone();
    owner.on_register_read(CallbackId(141), move |scope, _| {
        let result = scope.synthesize(&negative, false, false, false)?;
        assert!(result.successful());
        observe.set(observe.get() + 1);
        Ok(())
    });
    let register = owner.register("x0")?;
    owner.read_register(&register, true)?;
    assert_eq!(seen.get(), 1);
    owner.remove_engines();
    assert_eq!(
        owner.synthesize_default(&input).err().as_deref(),
        Some(guard)
    );
    owner.init_engines()?;
    assert!(
        !owner
            .synthesize(&literal, false, false, false)?
            .successful()
    );
    Ok(())
}
