use ferriton_numeric_core::{BinaryOp, BitVector, UnaryOp};
use num_bigint::{BigInt, BigUint};

fn bv(value: BigUint, bits: u32) -> BitVector {
    BitVector::new(value, bits).unwrap()
}

#[test]
fn scalable_vectors_evaluate_high_bits_and_signed_arithmetic() {
    let one = bv(BigUint::from(1u32), 2048);
    let shift = bv(BigUint::from(1500u32), 2048);
    let high = one.binary(BinaryOp::Shl, &shift).unwrap();
    assert_eq!(high.value(), &(BigUint::from(1u32) << 1500));
    assert_eq!(high.binary(BinaryOp::Lshr, &shift).unwrap(), one);
    assert_eq!(
        high.signed_value(),
        BigInt::from(BigUint::from(1u32) << 1500)
    );
    let negative = one.unary(UnaryOp::Neg);
    assert_eq!(negative.signed_value(), BigInt::from(-1));
    assert_eq!(negative.binary(BinaryOp::Sdiv, &one).unwrap(), negative);
    assert_eq!(high.binary(BinaryOp::Ashr, &shift).unwrap(), one);
    assert!(BitVector::from_evaluated(BigUint::from(1u32) << 2048, 2048).is_err());
}

#[test]
fn maximum_accumulator_width_and_legacy_cache_limits_are_bounded() {
    let high = bv(BigUint::from(1u32) << 524287, 524288);
    assert_eq!(high.value().bits(), 524288);
    assert!(high.is_signed());
    assert!(BitVector::new(BigUint::default(), 524289).is_err());
    let legacy = BitVector::from_evaluated(BigUint::from(1u32) << 511, 8).unwrap();
    assert_eq!(legacy.value().bits(), 512);
    assert!(BitVector::from_evaluated(BigUint::from(1u32) << 512, 8).is_err());
}
