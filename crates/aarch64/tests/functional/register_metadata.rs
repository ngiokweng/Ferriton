use ferriton_aarch64_core::Aarch64Cpu;
use ferriton_architecture_values_core::{
    BitsVector, Endianness, Immediate, Register, RegisterId, RegisterSource,
};
use ferriton_arm32_core::Arm32Cpu;
use num_bigint::BigUint;
use serde_json::{json, Value};

fn snapshot(register: &Register) -> Value {
    let p = register.properties();
    json!({
        "id": register.get_id().0, "parent": register.get_parent().0,
        "name": register.get_name(), "mutable": register.is_mutable(),
        "high": register.get_high(), "low": register.get_low(),
        "bits": register.get_bit_size(), "size": register.get_size(),
        "max": register.get_max_value().to_string(), "type": register.get_type(),
        "text": register.to_string(), "pointer_text": register.to_string(),
        "properties": {
            "shift": p.get_shift_type(), "shift_immediate": p.get_shift_immediate(),
            "shift_register": p.get_shift_register(), "extend": p.get_extend_type(),
            "extend_size": p.get_extend_size(), "vas": p.get_vas_type(),
            "vas_name": p.get_vas_name(), "vas_size": p.get_vas_size(),
            "vector_index": p.get_vector_index(), "subtracted": p.is_subtracted()
        }
    })
}

#[test]
fn invalid_constructor_bypass_is_distinct_from_direct_and_foreign_lookup() {
    let a64 = Aarch64Cpu::new();
    let arm = Arm32Cpu::new();
    for id in [RegisterId::INVALID, RegisterId(1289), RegisterId(u32::MAX)] {
        assert_eq!(
            a64.get_register(id).unwrap_err(),
            "AArch64Cpu::getRegister(): Invalid register for this architecture."
        );
    }
    for id in [RegisterId::INVALID, RegisterId(288), RegisterId(u32::MAX)] {
        assert_eq!(
            arm.get_register(id).unwrap_err(),
            "Arm32Cpu::getRegister(): Invalid register for this architecture."
        );
    }
    assert_eq!(
        snapshot(&Register::from_cpu(&a64, RegisterId::INVALID).unwrap()),
        snapshot(&Register::default())
    );
    assert_eq!(
        snapshot(&Register::from_cpu(&arm, RegisterId::INVALID).unwrap()),
        snapshot(&Register::default())
    );
}

#[test]
fn metadata_copies_do_not_mutate_cpu_state_or_later_metadata() {
    let mut a64 = Aarch64Cpu::new();
    let mut arm = Arm32Cpu::new();
    let x0 = a64.register("x0").unwrap();
    let r0 = arm.register("r0").unwrap();
    a64.set_concrete_register_value(x0, &BigUint::from(0x1234_u32))
        .unwrap();
    arm.set_concrete_register_value(r0, &BigUint::from(0x5678_u32))
        .unwrap();
    arm.set_thumb(true);
    let mut copied = a64.get_register(RegisterId(x0.id())).unwrap();
    copied.set_bits(15, 8).unwrap();
    copied.properties_mut().set_vas_type(1).unwrap();
    copied.properties_mut().set_subtracted(true);
    let fresh = a64.get_register(RegisterId(x0.id())).unwrap();
    assert_eq!(fresh.get_name(), "x0");
    assert_eq!((fresh.get_high(), fresh.get_low()), (63, 0));
    assert!(!fresh.properties().is_subtracted());
    assert_eq!(copied, fresh); // Native equality compares only ID.
    assert!(copied.is_overlap_with(&fresh));
    for register in arm.all_registers() {
        arm.get_register(RegisterId(register.id())).unwrap();
    }
    assert_eq!(
        a64.get_concrete_register_value(x0),
        BigUint::from(0x1234_u32)
    );
    assert_eq!(
        arm.get_concrete_register_value(r0),
        BigUint::from(0x5678_u32)
    );
    assert!(arm.is_thumb());
}

#[test]
fn plain_value_consumer_retains_range_and_float_quirks() {
    let mut range = BitsVector::new(511, 0).unwrap();
    assert_eq!(range.get_max_value(), (BigUint::from(1_u32) << 512) - 1_u32);
    assert!(range.set_bits(0, 511).is_err());
    assert_eq!(range.get_vector_size(), u32::MAX - 509);
    assert_eq!(range.get_max_value(), BigUint::from(0_u32));
    assert_eq!(Immediate::default().get_bit_size(), 1);
    let mut immediate = Immediate::new(256, 0).unwrap();
    assert!(immediate.set_value(9, 3).is_err());
    assert_eq!((immediate.get_value(), immediate.get_size()), (256, 2));
    assert_eq!(
        Immediate::from_float(1.0009, 2, Endianness::Little)
            .unwrap()
            .get_value(),
        0x3c00
    );
    assert_eq!(
        Immediate::from_float(1.0, 2, Endianness::Big)
            .unwrap()
            .get_value(),
        0x003c
    );
}
