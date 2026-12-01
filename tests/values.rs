use ferriton::{
    modes::{Mode, Modes},
    numeric::{BinaryOp, BitVector, UnaryOp},
    operands::ArmOperandProperties,
    variables::{SymbolicVariable, VariableKind},
};

#[test]
fn bitvectors_wrap_at_their_declared_width() {
    let maximum = BitVector::new(255u32.into(), 8).unwrap();
    let one = BitVector::new(1u32.into(), 8).unwrap();
    assert_eq!(
        maximum.binary(BinaryOp::Add, &one).unwrap().value(),
        &0u32.into()
    );
    assert_eq!(maximum.unary(UnaryOp::Not).value(), &0u32.into());
    assert!(maximum.is_signed());
    assert_eq!(maximum.signed_value(), (-1).into());
}

#[test]
fn bitvectors_reject_invalid_widths() {
    assert!(BitVector::new(0u32.into(), 0).is_err());
    assert!(BitVector::new(0u32.into(), 524_289).is_err());
    assert!(BitVector::new(0u32.into(), 512).is_ok());
    assert!(BitVector::new(0u32.into(), 2048).is_ok());
    assert!(BitVector::new(0u32.into(), 524_288).is_ok());
}

#[test]
fn execution_modes_are_independent_after_cloning() {
    let mut first = Modes::new();
    first.set_mode(Mode::OnlyOnTainted, true);
    let mut second = first.clone();
    second.clear_modes();
    assert!(first.is_mode_enabled(Mode::OnlyOnTainted));
    assert!(!second.is_mode_enabled(Mode::OnlyOnTainted));
}

#[test]
fn symbolic_variables_preserve_metadata_bytes_and_copy_independence() {
    let mut original =
        SymbolicVariable::new(VariableKind::Register, 7, 3, 32, "input".into()).unwrap();
    original.set_alias_bytes(vec![0xff, 0, b'x']);
    original.set_comment("source".into());
    let mut copy = original.clone();
    copy.set_comment("copy".into());
    assert_eq!(copy.alias_bytes(), &[0xff, 0, b'x']);
    assert_eq!(original.get_comment(), "source");
    assert_eq!(copy.get_comment(), "copy");
    assert_eq!(original.get_id(), 3);
    assert_eq!(original.get_size(), 32);
}

#[test]
fn symbolic_variables_reject_invalid_widths() {
    for width in [0, 524_289] {
        assert!(
            SymbolicVariable::new(VariableKind::Undefined, 0, 0, width, String::new(),).is_err()
        );
    }
}

#[test]
fn operand_properties_keep_independent_shift_and_vector_state() {
    let mut properties = ArmOperandProperties::default();
    properties.set_shift_immediate(4);
    properties.set_vector_index(3);
    properties.set_subtracted(true);
    assert_eq!(properties.get_shift_immediate(), 4);
    assert_eq!(properties.get_vector_index(), 3);
    assert!(properties.is_subtracted());
    assert!(properties.set_shift_type(u32::MAX).is_err());
}
