//! Fixed-width shift boundaries and signed modulo arithmetic.

use ferriton_numeric_core::{BinaryOp, BitVector};
use num_bigint::BigUint;

#[test]
fn shifts_use_every_bit_of_the_shift_operand() -> Result<(), String> {
    for width in [64, 128, 512] {
        let one = BigUint::from(1u8);
        let sign = &one << (width - 1) as usize;
        let positive = BitVector::new(one.clone(), width)?;
        let negative = BitVector::new(&sign | &one, width)?;
        let maximum = (&one << width as usize) - 1u8;
        for count in [&one << 32usize, (&one << 32usize) + 1u8, &sign + 1u8] {
            let count = BitVector::new(count, width)?;
            for input in [&positive, &negative] {
                for operation in [BinaryOp::Shl, BinaryOp::Lshr] {
                    assert_eq!(input.binary(operation, &count)?.value(), &0u8.into());
                }
            }
            assert_eq!(
                positive.binary(BinaryOp::Ashr, &count)?.value(),
                &0u8.into()
            );
            assert_eq!(negative.binary(BinaryOp::Ashr, &count)?.value(), &maximum);
        }
    }
    Ok(())
}

#[test]
fn shifts_preserve_zero_and_width_boundaries() -> Result<(), String> {
    let value = BitVector::new(0x81u8.into(), 8)?;
    for (count, left, logical_right, signed_right) in [
        (0u8, 0x81u8, 0x81u8, 0x81u8),
        (1, 0x02, 0x40, 0xc0),
        (7, 0x80, 0x01, 0xff),
        (8, 0x00, 0x00, 0xff),
        (255, 0x00, 0x00, 0xff),
    ] {
        let count = BitVector::new(count.into(), 8)?;
        for (operation, expected) in [
            (BinaryOp::Shl, left),
            (BinaryOp::Lshr, logical_right),
            (BinaryOp::Ashr, signed_right),
        ] {
            assert_eq!(value.binary(operation, &count)?.value(), &expected.into());
        }
    }
    Ok(())
}

#[test]
fn signed_modulo_does_not_overflow_its_intermediate_sum() -> Result<(), String> {
    for width in [8, 64, 511, 512] {
        let one = BigUint::from(1u8);
        let modulus = &one << width as usize;
        let magnitude = &one << (width - 2) as usize;
        let divisor = (&one << (width - 1) as usize) - 1u8;
        for (a, b, expected) in [
            (magnitude.clone(), divisor.clone(), magnitude.clone()),
            (
                &modulus - &magnitude,
                divisor.clone(),
                &divisor - &magnitude,
            ),
            (
                magnitude.clone(),
                &modulus - &divisor,
                &modulus + &magnitude - &divisor,
            ),
            (
                &modulus - &magnitude,
                &modulus - &divisor,
                &modulus - &magnitude,
            ),
            (divisor.clone(), divisor.clone(), 0u8.into()),
            (magnitude.clone(), 0u8.into(), magnitude),
            (&modulus >> 1usize, &modulus - 1u8, 0u8.into()),
        ] {
            let a = BitVector::new(a, width)?;
            let b = BitVector::new(b, width)?;
            assert_eq!(a.binary(BinaryOp::Smod, &b)?.value(), &expected);
        }
    }
    Ok(())
}
