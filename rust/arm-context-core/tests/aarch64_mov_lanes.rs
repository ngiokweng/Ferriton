//! Partial vector MOV keeps untouched lanes, dependencies, and native read order.

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, ExecutionFault};
use ferriton_ast_foundation_core::Instruction;
use num_bigint::BigUint;
use std::{cell::RefCell, rc::Rc};

const SOURCE: u128 = 0x112233445566778899aabbccddeeff00;
const DESTINATION: u128 = 0xfedcba98765432100123456789abcdef;
const LANES: [(u32, u32, u32, u32); 10] = [
    (0x6e017c01, 8, 0, 15),
    (0x6e1f0401, 8, 15, 0),
    (0x6e027401, 16, 0, 7),
    (0x6e1e1401, 16, 7, 1),
    (0x6e042401, 32, 0, 1),
    (0x6e0c2401, 32, 1, 1),
    (0x6e142401, 32, 2, 1),
    (0x6e1c6401, 32, 3, 3),
    (0x6e084401, 64, 0, 1),
    (0x6e182401, 64, 1, 0),
];

fn context() -> ArmContext {
    let mut context = ArmContext::new();
    context.set_architecture(Architecture::Aarch64);
    for (name, value) in [("q0", SOURCE), ("q1", DESTINATION)] {
        context
            .write_register(&context.register(name).unwrap(), &value.into(), false)
            .unwrap();
    }
    context
}

fn expected(source: u128, destination: u128, bits: u32, dst: u32, src: u32) -> BigUint {
    let mask = (1u128 << bits) - 1;
    ((destination & !(mask << (bits * dst))) | (((source >> (bits * src)) & mask) << (bits * dst)))
        .into()
}

#[test]
fn each_lane_preserves_concrete_bytes_and_both_symbolic_inputs() {
    for (word, bits, dst, src) in LANES {
        for symbolic in [false, true] {
            let mut context = context();
            let q0 = context.register("q0").unwrap();
            let q1 = context.register("q1").unwrap();
            let variables = symbolic.then(|| {
                (
                    context.symbolize_register(&q0, "source".into()).unwrap(),
                    context
                        .symbolize_register(&q1, "destination".into())
                        .unwrap(),
                )
            });
            let previous = context.register_ast(&q1).unwrap();
            let mut instruction = Instruction::new(&word.to_le_bytes()).unwrap();
            instruction.set_address(0x1000);
            let instruction = Rc::new(RefCell::new(instruction));
            assert_eq!(
                context.processing(&instruction).unwrap(),
                ExecutionFault::NoFault
            );
            let result = context.register_ast(&q1).unwrap();
            assert_eq!(result.bitvector_size(), 128);
            assert_eq!(result.is_symbolized(), symbolic);
            assert_eq!(
                result.evaluate(),
                expected(SOURCE, DESTINATION, bits, dst, src)
            );
            assert_eq!(context.read_register(&q0, false).unwrap(), SOURCE.into());
            assert_eq!(
                context
                    .read_register(&context.register("pc").unwrap(), false)
                    .unwrap(),
                0x1004u32.into()
            );
            if let Some((source, destination)) = variables {
                for (a, b) in [(DESTINATION, SOURCE), (0, u128::MAX)] {
                    context
                        .set_concrete_register_variable(&source, a.into())
                        .unwrap();
                    context
                        .set_concrete_register_variable(&destination, b.into())
                        .unwrap();
                    assert_eq!(previous.evaluate(), b.into());
                    assert_eq!(result.evaluate(), expected(a, b, bits, dst, src));
                }
            }
        }
    }
}

#[test]
fn lane_taint_is_the_union_and_whole_vector_moves_still_assign() {
    for (source, destination) in [(false, false), (false, true), (true, false), (true, true)] {
        for (word, partial) in [(0x6e1c6401u32, true), (0x4ea01c01, false)] {
            let mut context = context();
            let q0 = context.register("q0").unwrap();
            let q1 = context.register("q1").unwrap();
            context.set_register_taint(&q0, source).unwrap();
            context.set_register_taint(&q1, destination).unwrap();
            let instruction = Rc::new(RefCell::new(Instruction::new(&word.to_le_bytes()).unwrap()));
            context.processing(&instruction).unwrap();
            let expected = source || (partial && destination);
            assert_eq!(
                context.taint_engine().unwrap().is_register_tainted(&q1),
                expected
            );
            assert_eq!(instruction.borrow().expressions()[0].is_tainted(), expected);
        }
    }
}

#[test]
fn overlapping_lanes_and_general_register_aliases_keep_their_native_values() {
    for (word, name, value) in [
        (0x6e142400u32, "q0", 0x1122334499aabbcc99aabbccddeeff00),
        (0x4e0c1c01, "q1", 0xfedcba98765432107654321089abcdef),
        (0x0e1c3c01, "x1", 0x11223344),
        (0x4ea01c01, "q1", SOURCE),
    ] {
        let mut context = context();
        context
            .write_register(
                &context.register("x0").unwrap(),
                &0xfedcba9876543210u64.into(),
                false,
            )
            .unwrap();
        let instruction = Rc::new(RefCell::new(Instruction::new(&word.to_le_bytes()).unwrap()));
        context.processing(&instruction).unwrap();
        assert_eq!(
            context
                .read_register(&context.register(name).unwrap(), false)
                .unwrap(),
            value.into()
        );
    }
}

#[test]
fn destination_read_failure_preserves_the_completed_source_read_without_publication() {
    let mut context = context();
    let reads = Rc::new(RefCell::new(Vec::new()));
    let observed = reads.clone();
    context.on_register_read(CallbackId(1), move |_, register| {
        if register.get_name() != "pc" {
            observed.borrow_mut().push(register.get_name().to_string());
        }
        if register.get_name() == "q1" {
            Err("destination read".into())
        } else {
            Ok(())
        }
    });
    let instruction = Rc::new(RefCell::new(
        Instruction::new(&0x6e1c6401u32.to_le_bytes()).unwrap(),
    ));
    assert_eq!(
        context.processing(&instruction).unwrap_err(),
        "destination read"
    );
    assert_eq!(*reads.borrow(), ["v0.1S", "q1"]);
    assert_eq!(instruction.borrow().reads().len(), 1);
    assert!(instruction.borrow().expressions().is_empty());
    assert_eq!(
        context
            .read_register(&context.register("q1").unwrap(), false)
            .unwrap(),
        DESTINATION.into()
    );
}
