//! Public ARM32 stack, packed-DSP and table-dispatch workloads with independent models.

use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackId, ExecutionFault, InstructionHandle,
};
use ferriton_ast_foundation_core::{BasicBlock, Instruction, MemoryAccess};
use std::{cell::RefCell, rc::Rc};

fn context(thumb: bool) -> ArmContext {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Arm32);
    ctx.set_thumb(thumb);
    write(&mut ctx, "sp", 0x1020);
    write(&mut ctx, "r11", 0x1000);
    ctx
}

fn write(ctx: &mut ArmContext, name: &str, value: u32) {
    ctx.write_register(&ctx.register(name).unwrap(), &value.into(), false)
        .unwrap();
}

fn value(ctx: &mut ArmContext, name: &str) -> u32 {
    ctx.read_register(&ctx.register(name).unwrap(), false)
        .unwrap()
        .iter_u32_digits()
        .next()
        .unwrap_or(0)
}

fn block(codes: &[&str], address: u64) -> BasicBlock {
    let mut address = address;
    let instructions = codes
        .iter()
        .map(|code| {
            let bytes = (0..code.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&code[i..i + 2], 16).unwrap())
                .collect::<Vec<_>>();
            let mut instruction = Instruction::default();
            instruction.set_opcode(&bytes).unwrap();
            instruction.set_address(address);
            address += bytes.len() as u64;
            instruction
        })
        .collect::<Vec<_>>();
    BasicBlock::from_instructions(&instructions)
}

fn run(ctx: &mut ArmContext, codes: &[&str]) -> BasicBlock {
    let mut block = block(codes, 0x4000);
    assert_eq!(
        ctx.processing_block(&mut block, 0x4000).unwrap(),
        ExecutionFault::NoFault
    );
    block
}

fn single(ctx: &mut ArmContext, code: &str) -> InstructionHandle {
    let instruction = Rc::new(RefCell::new(
        block(&[code], 0x4000).instructions()[0].clone(),
    ));
    ctx.processing(&instruction).unwrap();
    instruction
}

#[test]
fn stack_dsp_program_restores_symbolic_registers_and_stores_product() {
    for thumb in [false, true] {
        let mut ctx = context(thumb);
        write(&mut ctx, "r0", 0xfffe);
        write(&mut ctx, "r1", 7);
        write(&mut ctx, "r4", 100);
        let input = ctx.register("r1").unwrap();
        ctx.symbolize_register(&input, "multiplier".into()).unwrap();
        ctx.set_register_taint(&input, true).unwrap();
        let codes = if thumb {
            ["13b5", "10fb0142", "cbf80020", "bde81340"]
        } else {
            ["13402de9", "804102e1", "00208be5", "1340bde8"]
        };
        run(&mut ctx, &codes);
        assert_eq!(value(&mut ctx, "sp"), 0x1020);
        assert_eq!(value(&mut ctx, "r0"), 0xfffe);
        assert_eq!(value(&mut ctx, "r1"), 7);
        assert_eq!(value(&mut ctx, "r4"), 100);
        assert_eq!(value(&mut ctx, "r2"), 86);
        let mut output = MemoryAccess::new(0x1000, 4).unwrap();
        assert_eq!(
            ctx.read_memory_area(0x1000, 4, false).unwrap(),
            86u32.to_le_bytes()
        );
        assert!(ctx.memory_ast(&mut output).unwrap().is_symbolized());
        assert!(ctx.taint_engine().unwrap().is_memory_tainted(&output));
        assert!(ctx.register_ast(&input).unwrap().is_symbolized());
        assert!(ctx.taint_engine().unwrap().is_register_tainted(&input));
    }
}

#[test]
fn signed_halfword_products_match_models_for_all_four_variants() {
    let seeds = [
        0,
        1,
        0x7fff,
        0x8000,
        0xffff,
        0x1234abcd,
        0x80000000,
        u32::MAX,
    ];
    for thumb in [false, true] {
        for (index, (high_a, high_b)) in
            [(false, false), (false, true), (true, false), (true, true)]
                .into_iter()
                .enumerate()
        {
            for a in seeds {
                for b in seeds {
                    let mut ctx = context(thumb);
                    write(&mut ctx, "r0", a);
                    write(&mut ctx, "r1", b);
                    write(&mut ctx, "r4", 0xfffffff1);
                    let code = if thumb {
                        ["10fb0142", "10fb1142", "10fb2142", "10fb3142"][index]
                    } else {
                        ["804102e1", "c04102e1", "a04102e1", "e04102e1"][index]
                    };
                    single(&mut ctx, code);
                    let half = |v: u32, high: bool| {
                        i32::from((v >> if high { 16 } else { 0 }) as u16 as i16)
                    };
                    let expected = half(a, high_a)
                        .wrapping_mul(half(b, high_b))
                        .wrapping_add(-15) as u32;
                    assert_eq!(
                        value(&mut ctx, "r2"),
                        expected,
                        "thumb={thumb},variant={index},a={a},b={b}"
                    );
                }
            }
        }
    }
}

#[test]
fn accumulator_symbolism_is_preserved_while_native_taint_omits_it() {
    let mut ctx = context(false);
    write(&mut ctx, "r0", 2);
    write(&mut ctx, "r1", 3);
    write(&mut ctx, "r4", 4);
    let accumulator = ctx.register("r4").unwrap();
    ctx.symbolize_register(&accumulator, "acc".into()).unwrap();
    ctx.set_register_taint(&accumulator, true).unwrap();
    single(&mut ctx, "804102e1");
    let dst = ctx.register("r2").unwrap();
    assert_eq!(value(&mut ctx, "r2"), 10);
    assert!(ctx.register_ast(&dst).unwrap().is_symbolized());
    assert!(!ctx.taint_engine().unwrap().is_register_tainted(&dst));
}

#[test]
fn umaal_adds_both_destination_words_independently() {
    for thumb in [false, true] {
        for a in [0, 1, 0x80000000, u32::MAX] {
            for b in [0, 1, 0x80000000, u32::MAX] {
                let mut ctx = context(thumb);
                for (name, val) in [("r0", a), ("r1", b), ("r2", 0x80000001), ("r3", 0xffffffff)] {
                    write(&mut ctx, name, val);
                }
                single(&mut ctx, if thumb { "e0fb6123" } else { "902143e0" });
                let expected = u64::from(a)
                    .wrapping_mul(u64::from(b))
                    .wrapping_add(0x80000001)
                    .wrapping_add(0xffffffff);
                assert_eq!(value(&mut ctx, "r2"), expected as u32);
                assert_eq!(value(&mut ctx, "r3"), (expected >> 32) as u32);
            }
        }
    }
}

#[test]
fn packing_uses_shifted_register_halves() {
    for thumb in [false, true] {
        for a in [0, 0x12345678, 0x80000001, u32::MAX] {
            for b in [1, 0x1234abcd, 0x80000000, u32::MAX] {
                for (code, expected) in if thumb {
                    [
                        ("c0ea0142", (b << 16) | (a & 0xffff)),
                        (
                            "c0ea2142",
                            (a & 0xffff0000) | (((b as i32) >> 16) as u32 & 0xffff),
                        ),
                    ]
                } else {
                    [
                        ("112880e6", (b << 16) | (a & 0xffff)),
                        (
                            "512880e6",
                            (a & 0xffff0000) | (((b as i32) >> 16) as u32 & 0xffff),
                        ),
                    ]
                } {
                    let mut ctx = context(thumb);
                    write(&mut ctx, "r0", a);
                    write(&mut ctx, "r1", b);
                    single(&mut ctx, code);
                    assert_eq!(value(&mut ctx, "r2"), expected);
                }
            }
        }
    }
}

#[test]
fn multiple_register_program_copies_symbolic_memory_and_advances_base() {
    for thumb in [false, true] {
        let mut ctx = context(thumb);
        let bytes = (0..16).map(|i| (i * 17 + 1) as u8).collect::<Vec<_>>();
        ctx.write_memory_area(0x1000, &bytes, false).unwrap();
        let mut memory = MemoryAccess::new(0x1000, 4).unwrap();
        ctx.symbolize_memory(&mut memory, "word".into()).unwrap();
        ctx.set_memory_taint(&memory, true).unwrap();
        run(
            &mut ctx,
            &if thumb {
                ["bbe80f00", "abe80f00"]
            } else {
                ["0f00bbe8", "0f00abe8"]
            },
        );
        assert_eq!(ctx.read_memory_area(0x1010, 16, false).unwrap(), bytes);
        assert_eq!(value(&mut ctx, "r11"), 0x1020);
        let mut output = MemoryAccess::new(0x1010, 4).unwrap();
        assert!(ctx.memory_ast(&mut output).unwrap().is_symbolized());
        assert!(ctx.taint_engine().unwrap().is_memory_tainted(&output));
    }
}

#[test]
fn stmib_uses_increment_before_addresses_with_normal_total_writeback() {
    let mut ctx = context(false);
    for (name, val) in [("r0", 1), ("r1", 2), ("r2", 3), ("r3", 4)] {
        write(&mut ctx, name, val);
    }
    single(&mut ctx, "0f00abe9");
    assert_eq!(value(&mut ctx, "r11"), 0x1010);
    assert_eq!(
        ctx.read_memory_area(0x1004, 16, false).unwrap(),
        [1u32, 2, 3, 4]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect::<Vec<_>>()
    );
}

#[test]
fn false_push_preserves_stack_memory_and_symbolic_dependencies() {
    let mut ctx = context(false);
    write(&mut ctx, "z", 0);
    ctx.write_memory_area(0x1020, &[0xaa; 4], false).unwrap();
    let mut memory = MemoryAccess::new(0x1020, 4).unwrap();
    ctx.symbolize_memory(&mut memory, "untouched stack".into())
        .unwrap();
    ctx.set_memory_taint(&memory, true).unwrap();
    let instruction = single(&mut ctx, "03402d09");
    assert_eq!(value(&mut ctx, "sp"), 0x1020);
    assert_eq!(ctx.read_memory_area(0x1020, 4, false).unwrap(), [0xaa; 4]);
    assert!(ctx.memory_ast(&mut memory).unwrap().is_symbolized());
    assert!(ctx.taint_engine().unwrap().is_memory_tainted(&memory));
    assert!(!instruction.borrow().is_condition_taken());
}

#[test]
fn pop_pc_returns_to_arm_and_preserves_loaded_pc_taint() {
    for thumb in [false, true] {
        let mut ctx = context(thumb);
        ctx.write_memory_area(0x1020, &[1, 0, 0, 0, 2, 0, 0, 0, 0, 0x50, 0, 0], false)
            .unwrap();
        let memory = MemoryAccess::new(0x1028, 4).unwrap();
        ctx.set_memory_taint(&memory, true).unwrap();
        let instruction = single(&mut ctx, if thumb { "03bd" } else { "0380bde8" });
        assert_eq!(value(&mut ctx, "pc"), 0x5000);
        assert_eq!(value(&mut ctx, "sp"), 0x102c);
        assert!(!ctx.is_thumb());
        assert!(instruction.borrow().is_control_flow());
        assert!(
            ctx.taint_engine()
                .unwrap()
                .is_register_tainted(&ctx.register("pc").unwrap())
        );
        assert_eq!(
            instruction.borrow().expressions().last().unwrap().comment(),
            "Stack alignment"
        );
    }
}

#[test]
fn table_dispatch_executes_target_block_and_records_symbolic_path() {
    for (code, width) in [("dbe803f0", 1), ("dbe813f0", 2)] {
        let mut ctx = context(true);
        write(&mut ctx, "r3", 0);
        ctx.write_memory_area(0x1000, &[2, 0], false).unwrap();
        let mut memory = MemoryAccess::new(0x1000, width).unwrap();
        ctx.symbolize_memory(&mut memory, "table".into()).unwrap();
        ctx.set_memory_taint(&memory, true).unwrap();
        single(&mut ctx, code);
        assert_eq!(value(&mut ctx, "pc"), 0x4008);
        assert!(ctx.is_thumb());
        assert_eq!(
            ctx.symbolic_registry()
                .unwrap()
                .path_manager()
                .paths()
                .len(),
            1
        );
        let mut target = block(&["02f10102", "cbf80420"], 0x4008);
        write(&mut ctx, "r2", 41);
        ctx.processing_block(&mut target, 0x4008).unwrap();
        assert_eq!(value(&mut ctx, "r2"), 42);
        assert_eq!(
            ctx.read_memory_area(0x1004, 4, false).unwrap(),
            42u32.to_le_bytes()
        );
    }
}

#[test]
fn thumb_adr_keeps_native_unaligned_pipeline_pc() {
    let mut ctx = context(true);
    run(&mut ctx, &["00bf", "02a2"]);
    assert_eq!(value(&mut ctx, "r2"), 0x400e);
}

#[test]
fn push_write_failure_retains_already_published_stack_decrement() {
    let mut ctx = context(false);
    write(&mut ctx, "r1", 99);
    ctx.on_memory_write(CallbackId(1), |_, _, _| Err("push-stop".into()));
    let instruction = Rc::new(RefCell::new(
        block(&["03002de9"], 0x4000).instructions()[0].clone(),
    ));
    assert_eq!(ctx.processing(&instruction).unwrap_err(), "push-stop");
    assert_eq!(value(&mut ctx, "sp"), 0x101c);
    assert!(
        instruction
            .borrow()
            .expressions()
            .iter()
            .any(|e| e.comment() == "Stack alignment")
    );
    assert_eq!(value(&mut ctx, "pc"), 0);
}
