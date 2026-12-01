//! Architectural flag transforms, tagged subtraction and PSTATE register transfers.

use ferriton_arm_context_core::{Architecture, ArmContext, ExecutionFault};
use ferriton_ast_foundation_core::Instruction;
use num_bigint::BigUint;
use std::{cell::RefCell, rc::Rc};

fn context() -> ArmContext {
    let mut c = ArmContext::new();
    c.set_architecture(Architecture::Aarch64);
    c
}
fn write(c: &mut ArmContext, name: &str, value: u64) {
    c.write_register(&c.register(name).unwrap(), &value.into(), false)
        .unwrap();
}
fn read(c: &mut ArmContext, name: &str) -> u64 {
    c.read_register(&c.register(name).unwrap(), false)
        .unwrap()
        .iter_u64_digits()
        .next()
        .unwrap_or(0)
}
fn execute(c: &mut ArmContext, word: u32) {
    let i = Rc::new(RefCell::new(
        Instruction::at(0x4000, &word.to_le_bytes()).unwrap(),
    ));
    assert_eq!(
        c.processing(&i)
            .unwrap_or_else(|e| panic!("{word:08x} {}: {e}", i.borrow().disassembly())),
        ExecutionFault::NoFault
    );
}
fn flags(c: &mut ArmContext) -> u64 {
    (read(c, "n") << 3) | (read(c, "z") << 2) | (read(c, "c") << 1) | read(c, "v")
}
fn set_flags(c: &mut ArmContext, bits: u64) {
    for (name, bit) in [("n", 3), ("z", 2), ("c", 1), ("v", 0)] {
        write(c, name, (bits >> bit) & 1);
    }
}

#[test]
fn flagm2_maps_every_nzcv_combination_from_one_snapshot() {
    for bits in 0..16 {
        let mut c = context();
        let (z, carry, v) = ((bits >> 2) & 1, (bits >> 1) & 1, bits & 1);
        set_flags(&mut c, bits);
        execute(&mut c, 0xd500405f);
        assert_eq!(flags(&mut c), ((z | v) << 2) | ((carry & !v) << 1));
        set_flags(&mut c, bits);
        execute(&mut c, 0xd500403f);
        assert_eq!(
            flags(&mut c),
            (((!carry & !z) & 1) << 3) | ((z & carry) << 2) | ((carry | z) << 1) | (!carry & z)
        );
        set_flags(&mut c, bits);
        execute(&mut c, 0xd500401f);
        assert_eq!(flags(&mut c), bits ^ 2);
    }
}

#[test]
fn rmif_and_setf_preserve_unselected_flags_and_track_symbolic_bits() {
    let mut c = context();
    set_flags(&mut c, 10);
    write(&mut c, "x1", 0x500);
    let r = c.register("x1").unwrap();
    let variable = c.symbolize_register(&r, "rotated flags".into()).unwrap();
    c.set_register_taint(&r, true).unwrap();
    execute(&mut c, 0xba040425);
    assert_eq!(flags(&mut c), 15);
    let z = c.register("z").unwrap();
    let root = c.register_ast(&z).unwrap();
    c.set_concrete_variable_value(&variable, 0u32.into())
        .unwrap();
    assert_eq!(root.evaluate(), 0u32.into());
    assert!(c.taint_engine().unwrap().is_register_tainted(&z));
    for (word, bits) in [(0x3a00082d, 8), (0x3a00482d, 16)] {
        for value in [0, 1, (1 << bits) - 1, 1 << (bits - 1), 1 << bits] {
            write(&mut c, "w1", value);
            c.concretize_register(&r).unwrap();
            set_flags(&mut c, 2);
            execute(&mut c, word);
            let sign = (value >> (bits - 1)) & 1;
            let zero = u64::from(value & ((1 << bits) - 1) == 0);
            assert_eq!(
                flags(&mut c),
                (sign << 3) | (zero << 2) | 2 | (sign ^ ((value >> bits) & 1))
            );
        }
    }
}

#[test]
fn tagged_pointer_operations_ignore_tag_for_signed_address_subtraction() {
    let mut c = context();
    write(&mut c, "x1", 0xabff_ffff_ffff_fff0);
    write(&mut c, "x2", 0xcd00_0000_0000_0010);
    let r = c.register("x1").unwrap();
    let variable = c.symbolize_register(&r, "tagged pointer".into()).unwrap();
    c.set_register_taint(&r, true).unwrap();
    execute(&mut c, 0xbac20020);
    assert_eq!(read(&mut c, "x0"), (-32i64) as u64);
    assert_eq!(flags(&mut c), 10);
    let out = c.register("x0").unwrap();
    let root = c.register_ast(&out).unwrap();
    c.set_concrete_variable_value(&variable, BigUint::from(0xff00_0000_0000_0030u64))
        .unwrap();
    assert_eq!(root.evaluate(), 32u32.into());
    assert!(c.taint_engine().unwrap().is_register_tainted(&out));
    c.concretize_register(&r).unwrap();
    write(&mut c, "x1", 0x0b00_0000_0000_0000);
    write(&mut c, "x2", 3);
    execute(&mut c, 0x9ac21420);
    assert_eq!(read(&mut c, "x0"), (1 << 11) | 3);
    execute(&mut c, 0x9ac20020);
    assert_eq!(read(&mut c, "x0"), (-3i64) as u64);
}

#[test]
fn pstate_immediates_mask_fields_and_preserve_symbolic_daif_bits() {
    let mut c = context();
    for (word, name, value) in [
        (0xd50041bf, "spsel", 1),
        (0xd500419f, "pan", 1 << 22),
        (0xd500417f, "uao", 1 << 23),
        (0xd503415f, "dit", 1 << 24),
    ] {
        execute(&mut c, word);
        assert_eq!(read(&mut c, name), value);
    }
    write(&mut c, "daif", 0x280);
    let r = c.register("daif").unwrap();
    let variable = c.symbolize_register(&r, "interrupt masks".into()).unwrap();
    c.set_register_taint(&r, true).unwrap();
    execute(&mut c, 0xd50345df);
    assert_eq!(read(&mut c, "daif"), 0x3c0);
    execute(&mut c, 0xd5034aff);
    assert_eq!(read(&mut c, "daif"), 0x140);
    let root = c.register_ast(&r).unwrap();
    c.set_concrete_variable_value(&variable, 0u32.into())
        .unwrap();
    assert_eq!(root.evaluate(), 0x140u32.into());
    assert!(c.taint_engine().unwrap().is_register_tainted(&r));
}

#[test]
fn nzcv_transfers_feed_arithmetic_and_read_back_current_symbolic_flags() {
    let mut c = context();
    write(&mut c, "x1", 0xffff_ffff_a123_4567);
    let r = c.register("x1").unwrap();
    let variable = c.symbolize_register(&r, "nzcv input".into()).unwrap();
    c.set_register_taint(&r, true).unwrap();
    execute(&mut c, 0xd51b4201);
    assert_eq!(flags(&mut c), 10);
    assert_eq!(read(&mut c, "nzcv"), 0xa000_0000);
    execute(&mut c, 0xd500401f);
    execute(&mut c, 0xd53b4202);
    assert_eq!(read(&mut c, "x2"), 0x8000_0000);
    let out = c.register("x2").unwrap();
    let root = c.register_ast(&out).unwrap();
    c.set_concrete_variable_value(&variable, 0x5000_0000u32.into())
        .unwrap();
    assert_eq!(root.evaluate(), 0x7000_0000u32.into());
    assert!(c.taint_engine().unwrap().is_register_tainted(&out));
    let nzcv = c.register("nzcv").unwrap();
    assert_eq!(
        c.register_ast(&nzcv).unwrap().evaluate(),
        0x7000_0000u32.into()
    );
    assert!(c.is_register_tainted(&nzcv).unwrap());
    let variable = c.symbolize_register(&nzcv, "public flags".into()).unwrap();
    let n = c.register("n").unwrap();
    let root = c.register_ast(&n).unwrap();
    c.set_concrete_variable_value(&variable, 0x8000_0000u32.into())
        .unwrap();
    assert_eq!(root.evaluate(), 1u32.into());
}
