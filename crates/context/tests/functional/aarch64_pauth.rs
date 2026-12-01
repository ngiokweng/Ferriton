//! Encoded PACGA programs checked against QEMU's independent QARMA5 implementation.

use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackId, ExecutionFault, InstructionHandle,
};
use ferriton_ast_foundation_core::{Instruction, MemoryAccess};
use ferriton_modes_core::Mode;
use std::{cell::RefCell, rc::Rc};

fn context() -> ArmContext {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Aarch64);
    ctx.set_aarch64_memory_model(ferriton_arm_context_core::Aarch64MemoryModel::El1);
    ctx
}

fn write(ctx: &mut ArmContext, name: &str, value: u64) {
    let register = ctx.register(name).unwrap();
    ctx.write_register(&register, &value.into(), false).unwrap();
}

fn read(ctx: &mut ArmContext, name: &str) -> u64 {
    let register = ctx.register(name).unwrap();
    ctx.read_register(&register, false)
        .unwrap()
        .iter_u64_digits()
        .next()
        .unwrap_or(0)
}

fn process(ctx: &mut ArmContext, word: u32) -> InstructionHandle {
    let mut instruction = Instruction::default();
    instruction.set_opcode(&word.to_le_bytes()).unwrap();
    instruction.set_address(0x1000);
    let instruction = Rc::new(RefCell::new(instruction));
    assert_eq!(
        ctx.processing(&instruction)
            .unwrap_or_else(|error| panic!("{word:08x}: {error}")),
        ExecutionFault::NoFault
    );
    instruction
}

fn load_context(key_b: bool) -> ArmContext {
    let mut ctx = context();
    write(&mut ctx, "sctlr_el1", 1 << if key_b { 13 } else { 27 });
    write(&mut ctx, "tcr_el1", 16 | (16 << 16));
    let prefix = if key_b { "apdb" } else { "apda" };
    write(&mut ctx, &format!("{prefix}keyhi_el1"), 0x84be85ce9804e94b);
    write(&mut ctx, &format!("{prefix}keylo_el1"), 0xec2802d4e0a488e9);
    ctx
}

#[test]
fn authenticated_loads_use_zero_modifier_then_offset_and_authenticated_writeback() {
    // QEMU QARMA5(pointer=0x1000, modifier=0) produces PAC 0x990ba84e807cd32a.
    // With a 48-bit address, its independently derived signed pointer is 0x990b...1000.
    for (word, key_b, base, offset, writeback) in [
        (0xf8200420, false, "x1", 0i64, false),
        (0xf8203c20, false, "x1", 24, true),
        (0xf8600420, false, "x1", -4096, false),
        (0xf8bfffe0, true, "sp", 4088, true),
    ] {
        let mut ctx = load_context(key_b);
        write(&mut ctx, base, 0x990b000000001000);
        let address = 0x1000u64.wrapping_add_signed(offset);
        ctx.write_memory_area(address, &0x123456789abcdef0u64.to_le_bytes(), false)
            .unwrap();
        let instruction = process(&mut ctx, word);
        assert_eq!(read(&mut ctx, "x0"), 0x123456789abcdef0);
        assert_eq!(
            read(&mut ctx, base),
            if writeback {
                address
            } else {
                0x990b000000001000
            }
        );
        let instruction = instruction.borrow();
        let access = instruction
            .loads()
            .groups()
            .next()
            .unwrap()
            .members()
            .next()
            .unwrap();
        assert_eq!(access.value().address(), address);
        assert_eq!(access.value().size(), 8);
        assert_eq!(access.value().lea().unwrap().evaluate(), address.into());
    }
    let mut ctx = load_context(false);
    write(&mut ctx, "x1", 0x990b000000001000);
    ctx.write_memory_area(0x1000, &0xfeedfaceu64.to_le_bytes(), false)
        .unwrap();
    let overlapping = Rc::new(RefCell::new(
        Instruction::at(0x1000, &0xf8200421u32.to_le_bytes()).unwrap(),
    ));
    ctx.disassemble(&mut overlapping.borrow_mut()).unwrap();
    // Capstone rejects the unpredictable writeback encoding; exercise Arm's
    // permitted WBSUPPRESS choice through the prepared-instruction interface.
    overlapping.borrow_mut().set_write_back(true);
    assert_eq!(
        ctx.build_semantics(&overlapping).unwrap(),
        ExecutionFault::NoFault
    );
    assert_eq!(read(&mut ctx, "x1"), 0xfeedface);
    write(&mut ctx, "sp", 0x990b000000001000);
    process(&mut ctx, 0xf82007ff);
    assert_eq!(read(&mut ctx, "xzr"), 0);
}

#[test]
fn authenticated_load_addresses_recompute_symbolic_pointer_key_and_memory_array_selection() {
    let mut ctx = load_context(false);
    ctx.set_mode(Mode::MemoryArray, true);
    ctx.set_mode(Mode::SymbolizeLoad, true);
    for (address, value) in [(0x1018u64, 11u64), (0x2018, 22), (0x2000000000002018, 33)] {
        ctx.write_memory_area(address, &value.to_le_bytes(), false)
            .unwrap();
    }
    write(&mut ctx, "x1", 0x990b000000001000);
    let source = ctx
        .symbolize_register(&ctx.register("x1").unwrap(), "load-pointer".into())
        .unwrap();
    let key = ctx.register("apdakeylo_el1").unwrap();
    let key_variable = ctx.symbolize_register(&key, "load-key".into()).unwrap();
    ctx.set_register_taint(&key, true).unwrap();
    process(&mut ctx, 0xf8203c20);
    let loaded = ctx.register_ast(&ctx.register("x0").unwrap()).unwrap();
    let writeback = ctx.register_ast(&ctx.register("x1").unwrap()).unwrap();
    assert_eq!(loaded.evaluate(), 11u64.into());
    ctx.set_concrete_variable_value(&source, 0xbe76000000002000u64.into())
        .unwrap();
    assert_eq!(loaded.evaluate(), 22u64.into());
    assert_eq!(writeback.evaluate(), 0x2018u64.into());
    ctx.set_concrete_variable_value(&key_variable, 0u64.into())
        .unwrap();
    assert_eq!(loaded.evaluate(), 33u64.into());
    assert_eq!(writeback.evaluate(), 0x2000000000002018u64.into());
    for name in ["x0", "x1"] {
        assert!(
            ctx.taint_engine()
                .unwrap()
                .is_register_tainted(&ctx.register(name).unwrap())
        );
    }
}

#[test]
fn authenticated_load_content_taint_does_not_flow_into_base_writeback() {
    let mut ctx = load_context(true);
    write(&mut ctx, "x1", 0x990b000000001000);
    ctx.write_memory_area(0x1000, &0xfeedfaceu64.to_le_bytes(), false)
        .unwrap();
    let mut memory = MemoryAccess::new(0x1000, 8).unwrap();
    let variable = ctx
        .symbolize_memory(&mut memory, "authenticated-load-content".into())
        .unwrap();
    ctx.set_memory_taint(&memory, true).unwrap();
    process(&mut ctx, 0xf8a00c20);
    let result = ctx.register_ast(&ctx.register("x0").unwrap()).unwrap();
    ctx.set_concrete_variable_value(&variable, 123u64.into())
        .unwrap();
    assert_eq!(result.evaluate(), 123u64.into());
    assert_eq!(read(&mut ctx, "x1"), 0x1000);
    assert!(
        ctx.taint_engine()
            .unwrap()
            .is_register_tainted(&ctx.register("x0").unwrap())
    );
    assert!(
        !ctx.taint_engine()
            .unwrap()
            .is_register_tainted(&ctx.register("x1").unwrap())
    );
}

#[test]
fn authenticated_load_disabled_key_ignores_keys_and_failure_uses_correct_poison_bits() {
    for key_b in [false, true] {
        let mut ctx = load_context(key_b);
        let word = if key_b { 0xf8a00420 } else { 0xf8200420 };
        let error = if key_b { 2u64 } else { 1 };
        write(&mut ctx, "x1", 0x990a000000001000);
        let failed = (error << 61) | 0x1000;
        ctx.write_memory_area(failed, &44u64.to_le_bytes(), false)
            .unwrap();
        let instruction = process(&mut ctx, word);
        assert_eq!(read(&mut ctx, "x0"), 44);
        assert_eq!(
            instruction
                .borrow()
                .loads()
                .groups()
                .next()
                .unwrap()
                .members()
                .next()
                .unwrap()
                .value()
                .address(),
            failed
        );
        write(&mut ctx, "sctlr_el1", 0);
        write(&mut ctx, "x1", 0x2000);
        ctx.write_memory_area(0x2000, &55u64.to_le_bytes(), false)
            .unwrap();
        let key = ctx
            .register(if key_b {
                "apdbkeylo_el1"
            } else {
                "apdakeylo_el1"
            })
            .unwrap();
        ctx.symbolize_register(&key, "disabled-data-key".into())
            .unwrap();
        ctx.set_register_taint(&key, true).unwrap();
        process(&mut ctx, word);
        let dst = ctx.register("x0").unwrap();
        assert_eq!(read(&mut ctx, "x0"), 55);
        assert!(!ctx.register_ast(&dst).unwrap().is_symbolized());
        assert!(!ctx.taint_engine().unwrap().is_register_tainted(&dst));
    }
}

#[test]
fn authenticated_load_callbacks_observe_resolved_snapshot_before_base_writeback() {
    let mut ctx = load_context(false);
    write(&mut ctx, "x1", 0x990b000000001000);
    ctx.write_memory_area(0x1018, &77u64.to_le_bytes(), false)
        .unwrap();
    let calls = Rc::new(RefCell::new(Vec::new()));
    let seen = calls.clone();
    ctx.on_memory_read(CallbackId(0), move |owner, memory| {
        seen.borrow_mut().push(memory.address());
        let base = owner.register("x1")?;
        owner.write_register(&base, &0x5000u64.into(), false)
    });
    let instruction = process(&mut ctx, 0xf8203c20);
    assert_eq!(*calls.borrow(), [0x1018]);
    assert_eq!(read(&mut ctx, "x0"), 77);
    assert_eq!(read(&mut ctx, "x1"), 0x1018);
    let instruction = instruction.borrow();
    let access = instruction
        .loads()
        .groups()
        .next()
        .unwrap()
        .members()
        .next()
        .unwrap();
    assert_eq!(access.value().lea().unwrap().evaluate(), 0x1018u64.into());
}

// Values produced by compiling pauth_computepac_architected from
// https://github.com/qemu/qemu/blob/master/target/arm/tcg/pauth_helper.c.
// Each row is data, modifier, key high, key low, and the PACGA result.
const REFERENCE: &[(u64, u64, u64, u64, u64)] = &[
    (
        0x0000000000000000,
        0x0000000000000000,
        0x0000000000000000,
        0x0000000000000000,
        0x76243b9500000000,
    ),
    (
        0xffffffffffffffff,
        0xffffffffffffffff,
        0xffffffffffffffff,
        0xffffffffffffffff,
        0x56b6776d00000000,
    ),
    (
        0x123456789abcdef0,
        0xfedcba9876543210,
        0x84be85ce9804e94b,
        0xec2802d4e0a488e9,
        0x052d33a800000000,
    ),
    (
        0x8dbe71b48d16dbca,
        0x65687dab9f02a464,
        0xf4576d27dbb8588f,
        0x95112c9da6371477,
        0xfa67bee000000000,
    ),
    (
        0xbeffe6db2067b357,
        0x93dac6ea37bf3d53,
        0x795ed05317ca52ab,
        0x1fe22afdc98f5ce3,
        0x20eb526d00000000,
    ),
    (
        0x478f7a11e33b9dc3,
        0x46172a61993ca3e4,
        0x5d277427569723db,
        0x05186716001a938e,
        0x1941bce300000000,
    ),
    (
        0x27fbb2d8cf882764,
        0xb148ce87b760f980,
        0x3f82537be30c7bc9,
        0x88770368362af95d,
        0x1058e3e800000000,
    ),
    (
        0x06f00c597e309dab,
        0x36a1f3fcd2af05a7,
        0xbedf5f45344e45df,
        0xa110fd9b501578a1,
        0x4e0a1a1500000000,
    ),
    (
        0xaf5a5535ab7fad14,
        0xc2d651fa93a44f4c,
        0xe77d997a0585b3a2,
        0xbcab4350c8d8045c,
        0xb7a516b200000000,
    ),
    (
        0x3ef1595565d9f4da,
        0x5c178e3384475634,
        0x386a84867b4ec793,
        0x5199d91caaf32f6f,
        0x5438d9be00000000,
    ),
    (
        0x565ab65906b04e9e,
        0xe02704c160020f8e,
        0x3c0a0ff39676c110,
        0xad17330011e3557c,
        0x7f94b38800000000,
    ),
    (
        0x469cb29a5a81688d,
        0x355336026fd37d32,
        0x5e44ddfc6f14dd09,
        0x0332789be7227bf0,
        0xe6b3a5ed00000000,
    ),
];

#[test]
fn pacga_matches_independent_qarma5_vectors() {
    let mut ctx = context();
    for &(data, modifier, high, low, expected) in REFERENCE {
        write(&mut ctx, "x1", data);
        write(&mut ctx, "x2", modifier);
        write(&mut ctx, "apgakeyhi_el1", high);
        write(&mut ctx, "apgakeylo_el1", low);
        let instruction = process(&mut ctx, 0x9ac23020);
        assert_eq!(read(&mut ctx, "x0"), expected);
        assert_eq!(read(&mut ctx, "pc"), 0x1004);
        assert_eq!(instruction.borrow().reads().len(), 4);
    }
}

#[test]
fn base_pauth_signs_authenticates_and_corrupts_failures_for_each_key() {
    for (sign, auth, enable, prefix, error) in [
        (0xdac10020, 0xdac11020, 31, "apia", 1u64),
        (0xdac10420, 0xdac11420, 30, "apib", 2),
        (0xdac10820, 0xdac11820, 27, "apda", 1),
        (0xdac10c20, 0xdac11c20, 13, "apdb", 2),
    ] {
        let mut ctx = context();
        write(&mut ctx, "sctlr_el1", 1 << enable);
        write(&mut ctx, "tcr_el1", 16 | (16 << 16));
        write(&mut ctx, "x0", 0x123456789abc);
        write(&mut ctx, "x1", 0x1234);
        write(&mut ctx, &format!("{prefix}keyhi_el1"), 0x84be85ce9804e94b);
        write(&mut ctx, &format!("{prefix}keylo_el1"), 0xec2802d4e0a488e9);
        process(&mut ctx, sign);
        assert_eq!(read(&mut ctx, "x0"), 0x2333123456789abc);
        process(&mut ctx, auth);
        assert_eq!(read(&mut ctx, "x0"), 0x123456789abc);
        write(&mut ctx, "x0", 0x2332123456789abc);
        process(&mut ctx, auth);
        assert_eq!(read(&mut ctx, "x0"), (error << 61) | 0x123456789abc);
    }
}

#[test]
fn base_pauth_layouts_match_qemu_across_address_widths_and_tags() {
    let mut ctx = context();
    write(&mut ctx, "sctlr_el1", (1 << 31) | (1 << 30));
    for &(pointer, modifier, high, low, txsz, tagged, signed, authenticated, failed) in
        LAYOUT_REFERENCE
    {
        write(
            &mut ctx,
            "tcr_el1",
            u64::from(txsz) | (u64::from(txsz) << 16) | if tagged { 3 << 37 } else { 0 },
        );
        write(&mut ctx, "apiakeyhi_el1", high);
        write(&mut ctx, "apiakeylo_el1", low);
        write(&mut ctx, "x0", pointer);
        write(&mut ctx, "x1", modifier);
        process(&mut ctx, 0xdac10020);
        assert_eq!(
            read(&mut ctx, "x0"),
            signed,
            "sign {pointer:016x}/{txsz}/{tagged}"
        );
        process(&mut ctx, 0xdac11020);
        assert_eq!(read(&mut ctx, "x0"), authenticated);
        write(&mut ctx, "x0", signed ^ (1 << (64 - txsz)));
        process(&mut ctx, 0xdac11020);
        assert_eq!(read(&mut ctx, "x0"), failed);
    }
}

#[test]
fn zero_and_implicit_modifier_forms_use_the_architectural_registers() {
    for (sign, auth, dst, modifier, zero) in [
        (0xdac123e0, 0xdac133e0, "x0", "xzr", true),
        (0xdac127e0, 0xdac137e0, "x0", "xzr", true),
        (0xdac12be0, 0xdac13be0, "x0", "xzr", true),
        (0xdac12fe0, 0xdac13fe0, "x0", "xzr", true),
        (0xd503211f, 0xd503219f, "x17", "x16", false),
        (0xd503215f, 0xd50321df, "x17", "x16", false),
        (0xd503233f, 0xd50323bf, "x30", "sp", false),
        (0xd503237f, 0xd50323ff, "x30", "sp", false),
        (0xd503231f, 0xd503239f, "x30", "xzr", true),
        (0xd503235f, 0xd50323df, "x30", "xzr", true),
    ] {
        let mut ctx = context();
        write(&mut ctx, "sctlr_el1", 0xc8002000);
        write(&mut ctx, "tcr_el1", 16 | (16 << 16));
        for prefix in ["apia", "apib", "apda", "apdb"] {
            write(&mut ctx, &format!("{prefix}keyhi_el1"), 0x84be85ce9804e94b);
            write(&mut ctx, &format!("{prefix}keylo_el1"), 0xec2802d4e0a488e9);
        }
        write(&mut ctx, dst, 0x123456789abc);
        if !zero {
            write(&mut ctx, modifier, 0x1234);
        }
        process(&mut ctx, sign);
        let expected = if zero {
            ZERO_MODIFIER_SIGNED
        } else {
            0x2333123456789abc
        };
        assert_eq!(read(&mut ctx, dst), expected, "{sign:08x}");
        process(&mut ctx, auth);
        assert_eq!(read(&mut ctx, dst), 0x123456789abc);
    }
}

#[test]
fn xpaci_xpacd_and_xpaclri_distinguish_instruction_and_data_tag_controls() {
    let mut ctx = context();
    write(&mut ctx, "tcr_el1", 16 | (16 << 16) | (1 << 37) | (1 << 51));
    for (word, dst, expected) in [
        (0xdac143e0, "x0", 0x123456789abc),
        (0xdac147e0, "x0", 0xab00123456789abc),
        (0xd50320ff, "x30", 0x123456789abc),
    ] {
        write(&mut ctx, dst, 0xab33123456789abc);
        let pointer = ctx.register(dst).unwrap();
        ctx.symbolize_register(&pointer, "signed-pointer".into())
            .unwrap();
        ctx.set_register_taint(&pointer, true).unwrap();
        process(&mut ctx, word);
        assert_eq!(read(&mut ctx, dst), expected);
        assert!(ctx.register_ast(&pointer).unwrap().is_symbolized());
        assert!(ctx.taint_engine().unwrap().is_register_tainted(&pointer));
    }
}

#[test]
fn authenticated_branches_and_returns_check_their_target_and_snapshot_link_modifiers() {
    for (word, call, key_b, zero) in [
        (0xd71f0801, false, false, false),
        (0xd71f0c01, false, true, false),
        (0xd61f081f, false, false, true),
        (0xd61f0c1f, false, true, true),
        (0xd73f0801, true, false, false),
        (0xd73f0c01, true, true, false),
        (0xd63f081f, true, false, true),
        (0xd63f0c1f, true, true, true),
        (0xd73f081e, true, false, false),
        (0xd73f0c1e, true, true, false),
    ] {
        let mut ctx = context();
        write(&mut ctx, "sctlr_el1", (1 << 31) | (1 << 30));
        write(&mut ctx, "tcr_el1", 16 | (16 << 16));
        let prefix = if key_b { "apib" } else { "apia" };
        write(&mut ctx, &format!("{prefix}keyhi_el1"), 0x84be85ce9804e94b);
        write(&mut ctx, &format!("{prefix}keylo_el1"), 0xec2802d4e0a488e9);
        write(
            &mut ctx,
            "x0",
            if zero {
                ZERO_MODIFIER_SIGNED
            } else {
                0x2333123456789abc
            },
        );
        write(&mut ctx, "x1", 0x1234);
        write(&mut ctx, "x30", 0x1234);
        let key = ctx.register(&format!("{prefix}keylo_el1")).unwrap();
        ctx.set_register_taint(&key, true).unwrap();
        process(&mut ctx, word);
        assert_eq!(read(&mut ctx, "pc"), 0x123456789abc, "{word:08x}");
        assert_eq!(read(&mut ctx, "x30"), if call { 0x1004 } else { 0x1234 });
        assert!(
            ctx.taint_engine()
                .unwrap()
                .is_register_tainted(&ctx.register("pc").unwrap())
        );
        assert!(
            !ctx.taint_engine()
                .unwrap()
                .is_register_tainted(&ctx.register("x30").unwrap())
        );
    }
    for (sign, ret, prefix) in [
        (0xd503233f, 0xd65f0bff, "apia"),
        (0xd503237f, 0xd65f0fff, "apib"),
    ] {
        let mut ctx = context();
        write(&mut ctx, "sctlr_el1", (1 << 31) | (1 << 30));
        write(&mut ctx, "tcr_el1", 16 | (16 << 16));
        write(&mut ctx, "x30", 0x123456789abc);
        write(&mut ctx, "sp", 0x1234);
        write(&mut ctx, &format!("{prefix}keyhi_el1"), 0x84be85ce9804e94b);
        write(&mut ctx, &format!("{prefix}keylo_el1"), 0xec2802d4e0a488e9);
        process(&mut ctx, sign);
        process(&mut ctx, ret);
        assert_eq!(read(&mut ctx, "pc"), 0x123456789abc);
        assert_eq!(read(&mut ctx, "x30"), 0x2333123456789abc);
    }
}

#[test]
fn pac_and_aut_recompute_symbolic_keys_addresses_and_control_registers() {
    let mut ctx = context();
    let names = [
        "x0",
        "x1",
        "apiakeyhi_el1",
        "apiakeylo_el1",
        "tcr_el1",
        "sctlr_el1",
    ];
    let values = [
        0x123456789abc,
        0x1234,
        0x84be85ce9804e94b,
        0xec2802d4e0a488e9,
        16 | (16 << 16),
        1 << 31,
    ];
    let mut variables = Vec::new();
    for (&name, &value) in names.iter().zip(&values) {
        write(&mut ctx, name, value);
        let register = ctx.register(name).unwrap();
        variables.push(ctx.symbolize_register(&register, name.into()).unwrap());
        ctx.set_register_taint(&register, true).unwrap();
    }
    process(&mut ctx, 0xdac10020);
    let dst = ctx.register("x0").unwrap();
    let result = ctx.register_ast(&dst).unwrap();
    assert!(result.is_symbolized());
    assert_eq!(result.evaluate(), 0x2333123456789abcu64.into());
    let replacements: [u64; 6] = [0, 0, 0, 0, 20 | (20 << 16) | (3 << 37), 0];
    let expected: [u64; 6] = [
        0xa82b000000000000,
        0x8465123456789abc,
        0xe03e123456789abc,
        0x1929123456789abc,
        0x006a323456789abc,
        0x0000123456789abc,
    ];
    for index in 0..names.len() {
        ctx.set_concrete_variable_value(&variables[index], replacements[index].into())
            .unwrap();
        assert_eq!(
            result.evaluate(),
            expected[index].into(),
            "sign {}",
            names[index]
        );
        ctx.set_concrete_variable_value(&variables[index], values[index].into())
            .unwrap();
    }
    // A separate signed-pointer input prevents the signing expression from
    // changing alongside the verification keys and masking a broken AUT check.
    write(&mut ctx, "x0", 0x2333123456789abc);
    let signed = ctx.symbolize_register(&dst, "signed".into()).unwrap();
    process(&mut ctx, 0xdac11020);
    let authenticated = ctx.register_ast(&dst).unwrap();
    assert_eq!(authenticated.evaluate(), values[0].into());
    for index in 1..4 {
        ctx.set_concrete_variable_value(&variables[index], 0u32.into())
            .unwrap();
        assert_eq!(authenticated.evaluate(), 0x2000123456789abcu64.into());
        ctx.set_concrete_variable_value(&variables[index], values[index].into())
            .unwrap();
    }
    ctx.set_concrete_variable_value(&signed, 0x2332123456789abcu64.into())
        .unwrap();
    assert_eq!(authenticated.evaluate(), 0x2000123456789abcu64.into());
    ctx.set_concrete_variable_value(&variables[5], 0u32.into())
        .unwrap();
    assert_eq!(authenticated.evaluate(), 0x2332123456789abcu64.into());
}

#[test]
fn signing_uses_bit55_if_either_range_allows_tags() {
    let mut ctx = context();
    write(&mut ctx, "sctlr_el1", 1 << 31);
    write(&mut ctx, "tcr_el1", 16 | (24 << 16) | (1 << 38));
    write(&mut ctx, "apiakeyhi_el1", 0x84be85ce9804e94b);
    write(&mut ctx, "apiakeylo_el1", 0xec2802d4e0a488e9);
    write(&mut ctx, "x0", 0x8000123456789abc);
    write(&mut ctx, "x1", 0x1234);
    process(&mut ctx, 0xdac10020);
    // InsertPAC selects T0SZ by bit 55 even though EffectiveTBI for this
    // particular pointer is false; its noncanonical extension corrupts bit 62.
    assert_eq!(read(&mut ctx, "x0"), 0x6333123456789abc);
    process(&mut ctx, 0xdac11020);
    assert_eq!(read(&mut ctx, "x0"), 0x2000123456789abc);
}

#[test]
fn disabled_keys_skip_key_dependencies_and_strip_ignores_key_enable() {
    let mut ctx = context();
    write(&mut ctx, "x0", 0x123456789abc);
    for name in ["x1", "apiakeyhi_el1", "apiakeylo_el1"] {
        let register = ctx.register(name).unwrap();
        ctx.symbolize_register(&register, name.into()).unwrap();
        ctx.set_register_taint(&register, true).unwrap();
    }
    let instruction = process(&mut ctx, 0xdac10020);
    assert_eq!(read(&mut ctx, "x0"), 0x123456789abc);
    let dst = ctx.register("x0").unwrap();
    assert!(!ctx.register_ast(&dst).unwrap().is_symbolized());
    assert!(!ctx.taint_engine().unwrap().is_register_tainted(&dst));
    assert_eq!(instruction.borrow().reads().len(), 3);
    write(&mut ctx, "x0", 0x2333123456789abc);
    write(&mut ctx, "tcr_el1", 16);
    let instruction = process(&mut ctx, 0xdac143e0);
    assert_eq!(read(&mut ctx, "x0"), 0x123456789abc);
    assert_eq!(instruction.borrow().reads().len(), 2);
}

const ZERO_MODIFIER_SIGNED: u64 = 0x8465123456789abc;
type LayoutReference = (u64, u64, u64, u64, u32, bool, u64, u64, u64);
const LAYOUT_REFERENCE: &[LayoutReference] = &[
    (
        0x0002d7f613cddccf,
        0xe7f04e9864cff971,
        0xbeb81ae5ce194647,
        0x704b756d25835f31,
        16,
        false,
        0xdc55d7f613cddccf,
        0x2000d7f613cddccf,
        0x2000d7f613cddccf,
    ),
    (
        0xa10004d7bf34ed8d,
        0x9902fa9b797157f9,
        0xa64ba8dfe9dddcef,
        0xee445a8f14f6649e,
        17,
        true,
        0xa16b84d7bf34ed8d,
        0xa10004d7bf34ed8d,
        0xa12004d7bf34ed8d,
    ),
    (
        0xffffcc2c3a20ee7b,
        0xe09e60a9aacc19b7,
        0xd992d9797da5fc96,
        0x4b974d97ba77a306,
        18,
        false,
        0x5f860c2c3a20ee7b,
        0xffffcc2c3a20ee7b,
        0xbfffcc2c3a20ee7b,
    ),
    (
        0x57fff395f7d63ec9,
        0x7c28bdfdc7e3f2a4,
        0x21d9bd89a0299e54,
        0xf1bf2c7ea5318da0,
        19,
        true,
        0x57eb9395f7d63ec9,
        0x57fff395f7d63ec9,
        0x57bff395f7d63ec9,
    ),
    (
        0x0000051e22d314aa,
        0x152d9af5b37c0754,
        0x8ffc4205d74cc649,
        0xf9b2a0a433ad024e,
        20,
        false,
        0xd832451e22d314aa,
        0x0000051e22d314aa,
        0x2000051e22d314aa,
    ),
    (
        0x420016c5dbcec8ad,
        0x78dd67fbe9bcade3,
        0x29cdc63a234fc629,
        0xce7a15ed21a73358,
        21,
        true,
        0x421876c5dbcec8ad,
        0x422006c5dbcec8ad,
        0x422006c5dbcec8ad,
    ),
    (
        0xfffffc9f224f314d,
        0x92cb8fb0455bf123,
        0xb53fa66e342df9a1,
        0x16462fc7845e0bff,
        22,
        false,
        0x55b1589f224f314d,
        0xfffffc9f224f314d,
        0xbffffc9f224f314d,
    ),
    (
        0x5effff9909755b14,
        0x45a98a851b1fb613,
        0x362ba9489daa5da6,
        0xb6b8bca5408a5dd4,
        23,
        true,
        0x5e86b99909755b14,
        0x5effff9909755b14,
        0x5ebfff9909755b14,
    ),
    (
        0x0000008a9f41dd37,
        0xed97b7d55a32768a,
        0xa8683ff38bfced4e,
        0xfc5808ef14562a71,
        24,
        false,
        0xad22428a9f41dd37,
        0x0000008a9f41dd37,
        0x2000008a9f41dd37,
    ),
    (
        0xe0000028eb31127f,
        0xd029995da0ebcfc3,
        0x2d190cd8cd095b41,
        0xe46f6465abe9fc97,
        25,
        true,
        0xe076bb28eb31127f,
        0xe0000028eb31127f,
        0xe0200028eb31127f,
    ),
    (
        0xffffff5956b691fc,
        0xbce6e4d1e499094a,
        0x9119495b8dc2a66b,
        0x75bf2067cba65a8e,
        26,
        false,
        0x88c68ed956b691fc,
        0xbfffffd956b691fc,
        0xbfffffd956b691fc,
    ),
    (
        0x8cfffffe6e8f0e29,
        0x5141057eb9861c9d,
        0x165f6b6541a4d607,
        0xac7b0b2d1f87b389,
        27,
        true,
        0x8cf0ef1e6e8f0e29,
        0x8cfffffe6e8f0e29,
        0x8cbffffe6e8f0e29,
    ),
    (
        0x00000005833032b0,
        0x3e3f68676c84eace,
        0x60afbf4e3c5f4842,
        0x212eed98c839d1a2,
        28,
        false,
        0x2b00cc65833032b0,
        0x00000005833032b0,
        0x20000005833032b0,
    ),
    (
        0xa00000039dd9b1e4,
        0x10b5a0c5f83e5f1e,
        0x5f79f7677a215f10,
        0x515d93d740b9c618,
        29,
        true,
        0xa0534be39dd9b1e4,
        0xa00000039dd9b1e4,
        0xa02000039dd9b1e4,
    ),
    (
        0xfffffffc9a584563,
        0x017242babe08c88e,
        0xedbcb155c5cf6c81,
        0x7e73e9e9a1e72563,
        30,
        false,
        0xd7c605689a584563,
        0xfffffffc9a584563,
        0xbffffffc9a584563,
    ),
    (
        0xa8fffffb91672d3d,
        0xb8d0f26f28e076e5,
        0xa2645647a4c450fe,
        0xc72d08a9ad0ced9c,
        31,
        true,
        0xa8a6a36191672d3d,
        0xa8bfffff91672d3d,
        0xa8bfffff91672d3d,
    ),
    (
        0x00000000197f4864,
        0xfe651431ee70db15,
        0x403db3a7414d0a3d,
        0xa818b86f786946ad,
        32,
        false,
        0xbd3b35f8197f4864,
        0x00000000197f4864,
        0x20000000197f4864,
    ),
    (
        0x680000002a08e64d,
        0x05b07b42db35459b,
        0x7f963a59c4108f87,
        0x53bb33f602469a8b,
        33,
        true,
        0x682e6a75aa08e64d,
        0x680000002a08e64d,
        0x682000002a08e64d,
    ),
    (
        0xffffffffcdd444de,
        0x5802dd7bf1614571,
        0xcc102c1a1a23da84,
        0xc9ed755f9ed89fca,
        34,
        false,
        0x3ef9ed1ecdd444de,
        0xffffffffcdd444de,
        0xbfffffffcdd444de,
    ),
    (
        0x93fffffff30d7e72,
        0xb49eb9c42c37439a,
        0xcc0082efbadb6706,
        0x0d783b4fd50c6038,
        35,
        true,
        0x93f2fabb730d7e72,
        0x93fffffff30d7e72,
        0x93bffffff30d7e72,
    ),
    (
        0x000000002f909322,
        0x2c75bc6f497e221e,
        0x5a27130154020b40,
        0x9f5989d5f60343f8,
        36,
        false,
        0x9e5c3758ff909322,
        0x200000000f909322,
        0x200000000f909322,
    ),
    (
        0x0c000000033df227,
        0xc654a8e34e4f2156,
        0x31d82ff71c78be10,
        0xf7d483880d6bece4,
        37,
        true,
        0x0c665c0cc33df227,
        0x0c000000033df227,
        0x0c200000033df227,
    ),
    (
        0xffffffffff3653bf,
        0xd9caebc5dbc2121a,
        0xc7932c13922123ce,
        0xb6ffccb6096c41bf,
        38,
        false,
        0x4bf9ed21ff3653bf,
        0xffffffffff3653bf,
        0xbfffffffff3653bf,
    ),
    (
        0x7dffffffff091875,
        0x60d8057dd8c44384,
        0xb5d145dc230c7b19,
        0x25f4880d8501a428,
        39,
        true,
        0x7da266dd57091875,
        0x7dffffffff091875,
        0x7dbfffffff091875,
    ),
];

#[test]
fn pacga_preserves_symbolic_data_modifier_and_each_key_half() {
    let mut ctx = context();
    let (data, modifier, high, low, expected) = REFERENCE[2];
    let names = ["x1", "x2", "apgakeyhi_el1", "apgakeylo_el1"];
    let values = [data, modifier, high, low];
    let mut variables = Vec::new();
    for (&name, &value) in names.iter().zip(&values) {
        write(&mut ctx, name, value);
        let register = ctx.register(name).unwrap();
        variables.push(ctx.symbolize_register(&register, name.into()).unwrap());
        ctx.set_register_taint(&register, true).unwrap();
    }
    process(&mut ctx, 0x9ac23020);
    let dst = ctx.register("x0").unwrap();
    let result = ctx.register_ast(&dst).unwrap();
    assert!(result.is_symbolized());
    assert!(ctx.taint_engine().unwrap().is_register_tainted(&dst));
    assert_eq!(result.evaluate(), expected.into());
    let mutations: [u64; 4] = [
        0x56f84ef100000000,
        0x57849ce600000000,
        0xc7fed5b000000000,
        0xab4e8d4800000000,
    ];
    for index in 0..4 {
        ctx.set_concrete_variable_value(&variables[index], 0u32.into())
            .unwrap();
        assert_eq!(
            result.evaluate(),
            mutations[index].into(),
            "{}",
            names[index]
        );
        ctx.set_concrete_variable_value(&variables[index], values[index].into())
            .unwrap();
    }
    assert_eq!(result.evaluate(), expected.into());
}

#[test]
fn pacga_snapshots_aliases_and_uses_sp_and_zero_register_encodings() {
    for (word, dst) in [(0x9ac23021, "x1"), (0x9ac23022, "x2")] {
        let mut ctx = context();
        let (data, modifier, high, low, expected) = REFERENCE[2];
        for (name, value) in [
            ("x1", data),
            ("x2", modifier),
            ("apgakeyhi_el1", high),
            ("apgakeylo_el1", low),
        ] {
            write(&mut ctx, name, value);
        }
        process(&mut ctx, word);
        assert_eq!(read(&mut ctx, dst), expected);
    }
    let mut ctx = context();
    process(&mut ctx, 0x9adf33e3);
    assert_eq!(read(&mut ctx, "x3"), REFERENCE[0].4);
    assert_eq!(read(&mut ctx, "sp"), 0);
    process(&mut ctx, 0x9ac2303f);
    assert_eq!(read(&mut ctx, "xzr"), 0);
}

#[test]
fn pacga_reads_keys_written_by_msr_and_propagates_each_inputs_taint() {
    for name in ["x1", "x2", "apgakeyhi_el1", "apgakeylo_el1"] {
        let mut ctx = context();
        let (data, modifier, high, low, expected) = REFERENCE[2];
        write(&mut ctx, "x1", data);
        write(&mut ctx, "x2", modifier);
        write(&mut ctx, "x4", high);
        write(&mut ctx, "x5", low);
        process(&mut ctx, 0xd5182324);
        process(&mut ctx, 0xd5182305);
        let register = ctx.register(name).unwrap();
        ctx.set_register_taint(&register, true).unwrap();
        process(&mut ctx, 0x9ac23020);
        assert_eq!(read(&mut ctx, "x0"), expected);
        let dst = ctx.register("x0").unwrap();
        assert!(ctx.taint_engine().unwrap().is_register_tainted(&dst));
        ctx.set_register_taint(&register, false).unwrap();
        process(&mut ctx, 0x9ac23020);
        assert!(!ctx.taint_engine().unwrap().is_register_tainted(&dst));
        process(&mut ctx, 0xd5382324);
        process(&mut ctx, 0xd5382305);
        assert_eq!(read(&mut ctx, "x4"), high);
        assert_eq!(read(&mut ctx, "x5"), low);
    }
}
