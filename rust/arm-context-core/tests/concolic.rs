//! Public concolic replay, independent arithmetic models and callback failure contracts.

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, ExecutionFault};
use ferriton_ast_foundation_core::{
    AstContext, Instruction, MemoryAccess, PathConstraint, VariableHandle,
};
use ferriton_modes_core::Mode;
use num_bigint::BigUint;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

fn program(
    arch: usize,
    mode: usize,
) -> (
    ArmContext,
    [VariableHandle; 2],
    Vec<Rc<RefCell<Instruction>>>,
) {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(if arch == 0 {
        Architecture::Aarch64
    } else {
        Architecture::Arm32
    });
    ctx.set_thumb(arch == 2);
    ctx.set_mode(Mode::PcTrackingSymbolic, false);
    if mode > 0 {
        ctx.set_mode(
            if mode == 1 {
                Mode::AlignedMemory
            } else {
                Mode::MemoryArray
            },
            true,
        );
    }
    let reg = ctx.register(if arch == 0 { "x0" } else { "r0" }).unwrap();
    let base = ctx
        .register(if arch == 0 {
            "x10"
        } else if arch == 1 {
            "r11"
        } else {
            "r3"
        })
        .unwrap();
    ctx.write_register(&reg, &37u32.into(), false).unwrap();
    ctx.write_register(&base, &0x1000u32.into(), false).unwrap();
    let mut memory = MemoryAccess::new(0x1000, if arch == 0 { 8 } else { 4 }).unwrap();
    ctx.write_memory(&memory, &5u32.into(), false).unwrap();
    let input = ctx
        .symbolize_register(&reg, "register input".into())
        .unwrap();
    let bytes = ctx
        .symbolize_memory(&mut memory, "memory input".into())
        .unwrap();
    let codes: Vec<Vec<u8>> = match arch {
        0 => [
            0xf9400141u32,
            0x8b010002,
            0xf9000542,
            0xf100a85f,
            0x54000040,
        ]
        .iter()
        .map(|v| v.to_le_bytes().to_vec())
        .collect(),
        1 => [
            0xe59b1000u32,
            0xe0802001,
            0xe58b2004,
            0xe352002a,
            0x0a000000,
        ]
        .iter()
        .map(|v| v.to_le_bytes().to_vec())
        .collect(),
        _ => [0x6819u16, 0x1842, 0x605a, 0x2a2a, 0xd001]
            .iter()
            .map(|v| v.to_le_bytes().to_vec())
            .collect(),
    };
    let mut instructions = Vec::new();
    let mut address = 0x4000;
    for code in codes {
        let mut instruction = Instruction::default();
        instruction.set_opcode(&code).unwrap();
        instruction.set_address(address);
        address += code.len() as u64;
        let instruction = Rc::new(RefCell::new(instruction));
        assert_eq!(
            ctx.processing(&instruction).unwrap(),
            ExecutionFault::NoFault
        );
        instructions.push(instruction);
    }
    (ctx, [input, bytes], instructions)
}

#[test]
fn three_architecture_routes_reevaluate_inputs_against_independent_integer_models() {
    for arch in 0..3 {
        for mode in 0..3 {
            let (mut ctx, inputs, _owners) = program(arch, mode);
            let width = if arch == 0 { 64 } else { 32 };
            let mask = (BigUint::from(1u32) << width) - 1u32;
            let result = ctx.register(if arch == 0 { "x2" } else { "r2" }).unwrap();
            let mut output = MemoryAccess::new(0x1000 + width / 8, (width / 8) as u32).unwrap();
            for input in [0, 1, 21, 37, u32::MAX as u64, 1u64 << 63, u64::MAX] {
                let value = BigUint::from(input) & &mask;
                for variable in &inputs {
                    ctx.set_concrete_variable_value(variable, value.clone())
                        .unwrap();
                }
                let expected = (&value + &value) & &mask;
                assert_eq!(ctx.symbolic_register_value(&result).unwrap(), expected);
                assert_eq!(ctx.symbolic_memory_value(&mut output).unwrap(), expected);
                let bytes = ctx
                    .symbolic_memory_area_value(output.address(), output.size() as usize)
                    .unwrap();
                assert_eq!(BigUint::from_bytes_le(&bytes), expected);
                assert_eq!(ctx.read_register(&result, false).unwrap(), 42u32.into());
                assert_eq!(ctx.read_memory(&output, false).unwrap(), 42u32.into());
                let path = &ctx.path_constraints().unwrap()[0];
                assert!(path.branch_constraints()[0].is_taken());
                assert_eq!(
                    path.branch_constraints()[0].predicate().evaluate(),
                    BigUint::from(u32::from(expected == 42u32.into()))
                );
            }
        }
    }
}

#[test]
fn register_write_failure_preserves_graph_update_and_owner_before_physical_commit() {
    let (mut ctx, inputs, _owners) = program(0, 0);
    let observed = Rc::new(Cell::new(0));
    let calls = observed.clone();
    let variable = inputs[0].clone();
    ctx.on_register_write(CallbackId(3), move |scoped, _, value| {
        calls.set(calls.get() + 1);
        assert_eq!(scoped.concrete_variable_value(&variable)?, *value);
        assert_eq!(scoped.path_constraint_count()?, 1);
        assert!(scoped.symbolic_variable_by_name("register input").is_ok());
        Err("blocked".into())
    });
    assert_eq!(
        ctx.set_concrete_variable_value(&inputs[0], 9u32.into())
            .err()
            .as_deref(),
        Some("blocked")
    );
    let source = ctx.register("x0").unwrap();
    assert_eq!(
        ctx.concrete_variable_value(&inputs[0]).unwrap(),
        9u32.into()
    );
    assert_eq!(ctx.read_register(&source, false).unwrap(), 37u32.into());
    assert!(ctx.symbolic_register(&source).unwrap().is_some());
    ctx.set_concrete_variable_value(&inputs[0], 11u32.into())
        .unwrap();
    assert_eq!(observed.get(), 1);
    assert_eq!(ctx.read_register(&source, false).unwrap(), 11u32.into());
}

#[test]
fn memory_write_failure_keeps_symbolic_array_and_partial_native_state() {
    let (mut ctx, inputs, _owners) = program(1, 2);
    let input = inputs[1].clone();
    ctx.on_memory_write(CallbackId(4), move |scoped, memory, value| {
        assert_eq!(memory.address(), 0x1000);
        assert_eq!(scoped.concrete_variable_value(&input)?, *value);
        assert!(!scoped.symbolic_memory()?.is_empty());
        Err("blocked memory".into())
    });
    assert!(
        ctx.set_concrete_variable_value(&inputs[1], 17u32.into())
            .is_err()
    );
    assert_eq!(
        ctx.concrete_variable_value(&inputs[1]).unwrap(),
        17u32.into()
    );
    assert_eq!(
        ctx.read_memory(&MemoryAccess::new(0x1000, 4).unwrap(), false)
            .unwrap(),
        5u32.into()
    );
    let result = ctx.register("r2").unwrap();
    assert_eq!(ctx.symbolic_register_value(&result).unwrap(), 54u32.into());
}

#[test]
fn symbolized_reads_dispatch_callbacks_and_allow_nested_context_queries() {
    let (mut ctx, inputs, _owners) = program(0, 0);
    let seen = Rc::new(Cell::new(0));
    let calls = seen.clone();
    ctx.on_memory_read(CallbackId(5), move |scoped, _| {
        calls.set(calls.get() + 1);
        assert_eq!(scoped.path_constraint_count()?, 1);
        assert_eq!(scoped.path_constraints_of_thread(0)?.len(), 1);
        assert!(!scoped.path_predicate()?.evaluate().eq(&BigUint::from(0u32)));
        assert!(scoped.symbolic_expression_exists(0)?);
        Ok(())
    });
    assert_eq!(ctx.symbolic_memory_area_value(0x1008, 8).unwrap()[0], 42);
    assert_eq!(seen.get(), 8);
    assert!(
        ctx.symbolic_memory_area_value(u64::MAX, 0)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        ctx.concrete_variable_value(&inputs[0]).unwrap(),
        37u32.into()
    );
}

#[test]
fn path_editing_preserves_thread_comments_and_native_range_boundaries() {
    let (mut ctx, _inputs, _owners) = program(0, 0);
    assert!(ctx.path_constraints_in_range(0, 1).is_err());
    assert_eq!(ctx.path_constraints_in_range(0, 2).unwrap().len(), 1);
    assert!(ctx.path_constraints_in_range(2, 0).unwrap().is_empty());
    let mut copied = ctx.path_constraints().unwrap()[0].clone();
    copied.set_thread_id(12);
    copied.set_comment("kept\0路徑".into());
    ctx.push_path(&copied).unwrap();
    assert_eq!(
        ctx.path_constraints_of_thread(12).unwrap()[0].comment(),
        "kept\0路徑"
    );
    ctx.pop_path_constraint().unwrap();
    let ast = ctx.ast_context();
    let constant = AstContext::bitvector(&ast, 1u32.into(), 8).unwrap();
    let condition = AstContext::equal(&ast, &constant, &constant).unwrap();
    ctx.push_path_constraint(&condition, "manual\0中文".into())
        .unwrap();
    assert_eq!(ctx.path_constraint_count().unwrap(), 2);
    assert_eq!(ctx.path_constraints().unwrap()[1].comment(), "manual\0中文");
    ctx.clear_path_constraints().unwrap();
    ctx.pop_path_constraint().unwrap();
    assert_eq!(ctx.path_predicate().unwrap().evaluate(), 1u32.into());
}

#[test]
fn free_inputs_resymbolization_and_expression_slices_keep_shared_owners() {
    let (mut ctx, _inputs, _owners) = program(0, 0);
    let ast = ctx.ast_context();
    let variable = ctx.new_symbolic_variable(8, "free".into()).unwrap();
    let node = AstContext::variable(&ast, variable.clone()).unwrap();
    let first = ctx.new_expression(Some(&node), String::new()).unwrap();
    let reference = AstContext::reference(&ast, first.clone()).unwrap();
    let second = ctx.new_expression(Some(&reference), String::new()).unwrap();
    assert_eq!(ctx.slice_expressions(Some(&second)).unwrap().len(), 2);
    assert!(ctx.slice_expressions(None).is_err());
    assert!(
        ctx.set_concrete_variable_value(&variable, 256u32.into())
            .is_err()
    );
    ctx.set_concrete_variable_value(&variable, 42u32.into())
        .unwrap();
    assert_eq!(reference.evaluate(), 42u32.into());
    let replacement = ctx
        .symbolize_expression(first.id(), 8, "replacement".into())
        .unwrap();
    ctx.set_concrete_variable_value(&replacement, 19u32.into())
        .unwrap();
    assert_eq!(reference.evaluate(), 19u32.into());
    assert_eq!(
        ctx.concrete_variable_value(&variable).unwrap(),
        42u32.into()
    );
    let id = variable.borrow().get_id();
    assert!(Rc::ptr_eq(&variable, &ctx.symbolic_variable(id).unwrap()));
    assert!(Rc::ptr_eq(
        &replacement,
        &ctx.symbolic_variable_by_name("replacement").unwrap()
    ));
}

#[test]
fn expired_expression_lookup_distinguishes_dead_from_removed() {
    let (mut ctx, _inputs, _owners) = program(0, 0);
    let node = AstContext::bitvector(&ctx.ast_context(), 7u32.into(), 8).unwrap();
    let expression = ctx.new_expression(Some(&node), String::new()).unwrap();
    let id = expression.id();
    drop(expression);
    assert!(!ctx.symbolic_expression_exists(id).unwrap());
    assert!(
        ctx.symbolic_expression(id)
            .err()
            .unwrap()
            .ends_with("not available anymore")
    );
    assert!(
        ctx.symbolic_expression(id)
            .err()
            .unwrap()
            .ends_with("id not found")
    );
}

#[test]
fn unconfigured_context_checks_engine_before_arguments_or_empty_operations() {
    let (mut ctx, inputs, _owners) = program(0, 0);
    let ast = ctx.ast_context();
    let node = AstContext::bitvector(&ast, 1u32.into(), 8).unwrap();
    let expression = ctx.new_expression(Some(&node), String::new()).unwrap();
    let register = ctx.register("x0").unwrap();
    let mut empty = ArmContext::new();
    let mut memory = MemoryAccess::new(0, 1).unwrap();
    let wanted = "Context::checkSymbolic(): Symbolic engine is undefined, you should define an architecture first.";
    macro_rules! check {
        ($value:expr) => {
            assert_eq!($value.err().as_deref(), Some(wanted));
        };
    }
    check!(empty.new_symbolic_variable(0, String::new()));
    check!(empty.symbolic_variable(0));
    check!(empty.symbolic_variable_by_name("missing"));
    check!(empty.concrete_variable_value(&inputs[0]));
    check!(empty.set_concrete_variable_value(&inputs[0], 0u32.into()));
    check!(empty.symbolic_register_value(&register));
    check!(empty.symbolic_memory_value(&mut memory));
    check!(empty.symbolic_byte_value(0));
    check!(empty.symbolic_memory_area_value(0, 0));
    check!(empty.symbolic_memory_byte(0));
    check!(empty.symbolic_memory());
    check!(empty.symbolic_registers());
    check!(empty.symbolic_expression(0));
    check!(empty.symbolic_expression_exists(0));
    check!(empty.slice_expressions(Some(&expression)));
    check!(empty.symbolize_expression(0, 0, String::new()));
    check!(empty.path_constraints());
    check!(empty.path_constraints_in_range(0, 0));
    check!(empty.path_constraints_of_thread(0));
    check!(empty.path_constraint_count());
    check!(empty.path_predicate());
    check!(empty.predicates_to_reach_address(0));
    check!(empty.push_path_constraint(&node, String::new()));
    check!(empty.push_path(&PathConstraint::new()));
    check!(empty.pop_path_constraint());
    check!(empty.clear_path_constraints());
}
