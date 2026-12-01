//! LSE exchanges and read/modify/write operations against independent integer models.

use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackId, ExecutionFault, InstructionHandle,
};
use ferriton_ast_foundation_core::{Instruction, MemoryAccess};
use std::{cell::RefCell, rc::Rc};

fn write(ctx: &mut ArmContext, name: &str, value: u128) {
    ctx.write_register(&ctx.register(name).unwrap(), &value.into(), false)
        .unwrap();
}

fn value(ctx: &mut ArmContext, name: &str) -> u128 {
    let mut bytes = ctx
        .read_register(&ctx.register(name).unwrap(), false)
        .unwrap()
        .to_bytes_le();
    bytes.resize(16, 0);
    u128::from_le_bytes(bytes.try_into().unwrap())
}

fn context(memory: u128) -> ArmContext {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Aarch64);
    write(&mut ctx, "x11", 0x1000);
    ctx.write_memory_area(0x1000, &memory.to_le_bytes(), false)
        .unwrap();
    ctx
}

fn instruction(word: u32) -> InstructionHandle {
    Rc::new(RefCell::new(
        Instruction::at(0x4000, &word.to_le_bytes()).unwrap(),
    ))
}

fn process(ctx: &mut ArmContext, word: u32) -> InstructionHandle {
    let instruction = instruction(word);
    assert_eq!(
        ctx.processing(&instruction).unwrap(),
        ExecutionFault::NoFault,
        "{}",
        instruction.borrow().disassembly()
    );
    instruction
}

fn memory(ctx: &mut ArmContext, bytes: usize) -> u128 {
    let mut data = ctx.read_memory_area(0x1000, bytes, false).unwrap();
    data.resize(16, 0);
    u128::from_le_bytes(data.try_into().unwrap())
}

fn signed(value: u128, bits: u32) -> i128 {
    ((value << (128 - bits)) as i128) >> (128 - bits)
}

#[test]
fn all_read_modify_write_operations_cover_sizes_orderings_and_discarded_result_aliases() {
    // Encoding fields from the Arm LSE encoding and assembler-checked LDADD X1,X2,[X11].
    for size in 0..4 {
        let bits = 8u32 << size;
        let mask = (1u128 << bits) - 1;
        for ordering in [0, 1 << 22, 1 << 23, 3 << 22] {
            for operation in 0..8 {
                for discard in [false, true] {
                    if discard && ordering & (1 << 23) != 0 {
                        continue;
                    }
                    for (old, source) in [
                        (0x81u128, 3u128),
                        (1u128 << (bits - 1), (1u128 << (bits - 1)) - 1),
                        (mask, 1),
                    ] {
                        let result = match operation {
                            0 => old.wrapping_add(source),
                            1 => old & !source,
                            2 => old ^ source,
                            3 => old | source,
                            4 => signed(old, bits).max(signed(source, bits)) as u128,
                            5 => signed(old, bits).min(signed(source, bits)) as u128,
                            6 => old.max(source),
                            _ => old.min(source),
                        } & mask;
                        let mut ctx = context(old);
                        write(&mut ctx, "x1", source);
                        write(&mut ctx, "x2", u64::MAX.into());
                        let word = 0x38210160
                            | (size << 30)
                            | ordering
                            | (operation << 12)
                            | if discard { 31 } else { 2 };
                        let instruction = process(&mut ctx, word);
                        assert_eq!(
                            memory(&mut ctx, (bits / 8) as usize),
                            result,
                            "{}",
                            instruction.borrow().disassembly()
                        );
                        if !discard {
                            assert_eq!(
                                value(&mut ctx, "x2"),
                                old,
                                "{}",
                                instruction.borrow().disassembly()
                            );
                        }
                        assert_eq!(instruction.borrow().loads().len(), 1);
                        assert_eq!(instruction.borrow().stores().len(), 1);
                    }
                }
            }
        }
    }
}

#[test]
fn swaps_capture_aliasing_inputs_and_clear_w_destination_upper_bits() {
    for size in 0..4 {
        let bits = 8u32 << size;
        for ordering in [0, 1 << 22, 1 << 23, 3 << 22] {
            let mut ctx = context(0x81);
            write(&mut ctx, "x1", 0x123456789abcdef0);
            let source = 0x123456789abcdef0u128 & ((1u128 << bits) - 1);
            process(&mut ctx, 0x38218161 | (size << 30) | ordering); // SWP source/result alias
            assert_eq!(value(&mut ctx, "x1"), 0x81);
            assert_eq!(memory(&mut ctx, (bits / 8) as usize), source);
        }
    }
    let mut ctx = context(7);
    write(&mut ctx, "x1", 17);
    process(&mut ctx, 0xf821816b); // SWP X1,X11,[X11]
    assert_eq!(value(&mut ctx, "x11"), 7);
    assert_eq!(memory(&mut ctx, 8), 17);
}

#[test]
fn scalar_compare_exchange_covers_success_failure_sizes_and_orderings() {
    for size in 0..4 {
        let bits = 8u32 << size;
        let mask = (1u128 << bits) - 1;
        for ordering in [0, 1 << 22, 1 << 15, (1 << 22) | (1 << 15)] {
            for equal in [false, true] {
                let mut ctx = context(0x83);
                write(&mut ctx, "x0", if equal { 0x83 } else { 0x82 });
                write(&mut ctx, "x1", 0xfedcba9876543210);
                process(&mut ctx, 0x08a07d61 | (size << 30) | ordering);
                assert_eq!(value(&mut ctx, "x0"), 0x83);
                assert_eq!(
                    memory(&mut ctx, (bits / 8) as usize),
                    if equal {
                        0xfedcba9876543210 & mask
                    } else {
                        0x83
                    }
                );
            }
        }
    }
}

#[test]
fn pair_compare_exchange_compares_both_halves_and_publishes_both_originals() {
    for wide in [false, true] {
        let bits = if wide { 64 } else { 32 };
        for ordering in [0, 1 << 22, 1 << 15, (1 << 22) | (1 << 15)] {
            for equal in [false, true] {
                let old = 0x44u128 << bits | 0x33;
                let mut ctx = context(old);
                write(&mut ctx, "x0", 0x33);
                write(&mut ctx, "x1", if equal { 0x44 } else { 0x55 });
                write(&mut ctx, "x2", 0x11);
                write(&mut ctx, "x3", 0x22);
                let instruction = process(
                    &mut ctx,
                    0x08207d62 | if wide { 1 << 30 } else { 0 } | ordering,
                );
                assert_eq!(value(&mut ctx, "x0"), 0x33);
                assert_eq!(value(&mut ctx, "x1"), 0x44);
                assert_eq!(
                    memory(&mut ctx, (bits / 4) as usize),
                    if equal { 0x22u128 << bits | 0x11 } else { old }
                );
                assert_eq!(
                    instruction.borrow().loads().entries_by_address()[0]
                        .value()
                        .bit_size(),
                    bits * 2
                );
            }
        }
    }
}

#[test]
fn a_failed_symbolic_compare_exchange_retains_the_unselected_store_branch() {
    let mut ctx = context(7);
    write(&mut ctx, "x0", 8);
    write(&mut ctx, "x1", 99);
    let expected = ctx
        .symbolize_register(&ctx.register("x0").unwrap(), "expected".into())
        .unwrap();
    let desired = ctx
        .symbolize_register(&ctx.register("x1").unwrap(), "desired".into())
        .unwrap();
    process(&mut ctx, 0xc8a07d61); // CAS X0,X1,[X11]
    assert_eq!(memory(&mut ctx, 8), 7);
    let result = ctx
        .memory_ast(&mut MemoryAccess::new(0x1000, 8).unwrap())
        .unwrap();
    assert!(result.is_symbolized());
    assert_eq!(result.evaluate(), 7u32.into());
    ctx.set_concrete_register_variable(&expected, 7u32.into())
        .unwrap();
    assert_eq!(result.evaluate(), 99u32.into());
    ctx.set_concrete_register_variable(&desired, 123u32.into())
        .unwrap();
    assert_eq!(result.evaluate(), 123u32.into());
}

#[test]
fn atomic_taint_samples_inputs_before_aliasing_result_writes() {
    let access = MemoryAccess::new(0x1000, 8).unwrap();
    let mut ctx = context(7);
    write(&mut ctx, "x1", 13);
    ctx.set_register_taint(&ctx.register("x1").unwrap(), true)
        .unwrap();
    process(&mut ctx, 0xf8218161); // SWP X1,X1,[X11]
    assert!(ctx.taint_engine().unwrap().is_memory_tainted(&access));
    assert!(
        !ctx.taint_engine()
            .unwrap()
            .is_register_tainted(&ctx.register("x1").unwrap())
    );
    ctx.set_memory_taint(&access, true).unwrap();
    process(&mut ctx, 0xf8218162); // SWP X1,X2,[X11]
    assert!(!ctx.taint_engine().unwrap().is_memory_tainted(&access));
    assert!(
        ctx.taint_engine()
            .unwrap()
            .is_register_tainted(&ctx.register("x2").unwrap())
    );
    ctx.set_register_taint(&ctx.register("x0").unwrap(), true)
        .unwrap();
    process(&mut ctx, 0xc8a07d61);
    assert!(ctx.taint_engine().unwrap().is_memory_tainted(&access));
}

#[test]
fn memory_write_failure_does_not_publish_the_old_value_register() {
    let mut ctx = context(7);
    write(&mut ctx, "x1", 13);
    write(&mut ctx, "x2", 19);
    ctx.on_memory_write(CallbackId(1), |_, _, _| Err("atomic store failed".into()));
    let instruction = instruction(0xf8210162);
    assert_eq!(
        ctx.processing(&instruction).unwrap_err(),
        "atomic store failed"
    );
    assert_eq!(value(&mut ctx, "x2"), 19);
    assert_eq!(memory(&mut ctx, 8), 7);
    assert_eq!(instruction.borrow().loads().len(), 1);
}

#[test]
fn zero_register_inputs_and_results_remain_constant_and_untainted() {
    let mut ctx = context(7);
    write(&mut ctx, "x1", 99);
    let access = MemoryAccess::new(0x1000, 8).unwrap();
    ctx.set_memory_taint(&access, true).unwrap();
    process(&mut ctx, 0xf821817f); // SWP X1,XZR,[X11]
    assert_eq!(value(&mut ctx, "xzr"), 0);
    assert!(
        !ctx.is_register_tainted(&ctx.register("xzr").unwrap())
            .unwrap()
    );
    assert!(!ctx.is_memory_tainted(&access).unwrap());
    process(&mut ctx, 0xf83f8162); // SWP XZR,X2,[X11]
    assert_eq!(value(&mut ctx, "x2"), 99);
    assert_eq!(memory(&mut ctx, 8), 0);
    assert!(!ctx.is_memory_tainted(&access).unwrap());
    process(&mut ctx, 0xc8bf7d61); // CAS XZR,X1,[X11]: compares zero then discards old memory.
    assert_eq!(memory(&mut ctx, 8), 99);
    assert_eq!(value(&mut ctx, "xzr"), 0);
    assert!(
        !ctx.is_register_tainted(&ctx.register("xzr").unwrap())
            .unwrap()
    );
}

#[test]
fn narrow_atomics_modify_only_the_encoded_bytes_and_compare_truncated_registers() {
    for (word, bytes) in [(0x08a07d61, 1usize), (0x48a07d61, 2usize)] {
        let initial = 0x8877665544332211_0000000000000083;
        let mut ctx = context(initial);
        write(&mut ctx, "x0", 0xff000083);
        write(&mut ctx, "x1", 0xaabbccdd);
        process(&mut ctx, word);
        assert_eq!(value(&mut ctx, "x0"), 0x83);
        let mask = (1u128 << (bytes * 8)) - 1;
        assert_eq!(
            memory(&mut ctx, 16),
            (initial & !mask) | (0xaabbccdd & mask)
        );
    }
}

#[test]
fn symbolic_atomic_add_retains_both_the_loaded_memory_and_source_dependencies() {
    let mut ctx = context(7);
    write(&mut ctx, "x1", 11);
    let mut access = MemoryAccess::new(0x1000, 8).unwrap();
    let loaded = ctx.symbolize_memory(&mut access, "loaded".into()).unwrap();
    let source = ctx
        .symbolize_register(&ctx.register("x1").unwrap(), "source".into())
        .unwrap();
    process(&mut ctx, 0xf8210162);
    let stored = ctx.memory_ast(&mut access.clone()).unwrap();
    let returned = ctx.register_ast(&ctx.register("x2").unwrap()).unwrap();
    assert_eq!(stored.evaluate(), 18u32.into());
    assert_eq!(returned.evaluate(), 7u32.into());
    ctx.set_concrete_memory_variable(&loaded, 13u32.into())
        .unwrap();
    assert_eq!(stored.evaluate(), 24u32.into());
    assert_eq!(returned.evaluate(), 13u32.into());
    ctx.set_concrete_register_variable(&source, 17u32.into())
        .unwrap();
    assert_eq!(stored.evaluate(), 30u32.into());
    assert_eq!(returned.evaluate(), 13u32.into());
}
