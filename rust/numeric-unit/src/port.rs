//! Numeric observations of Triton's constant bitvector evaluator, without ASTs.
#![forbid(unsafe_code)]

use num_bigint::{BigInt, BigUint, Sign};
use num_traits::{One, Zero};
#[cfg(feature = "verification")]
use pyo3::{
    prelude::*,
    types::{PyBool, PyInt, PyList},
};
#[cfg(feature = "verification")]
use serde_json::json;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnaryOp {
    Identity,
    Neg,
    Not,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    And,
    Or,
    Xor,
    Nand,
    Nor,
    Xnor,
    Shl,
    Lshr,
    Ashr,
    Udiv,
    Urem,
    Sdiv,
    Srem,
    Smod,
}

impl BinaryOp {
    fn name(self) -> &'static str {
        match self {
            Self::Add => "bvadd",
            Self::Sub => "bvsub",
            Self::Mul => "bvmul",
            Self::And => "bvand",
            Self::Or => "bvor",
            Self::Xor => "bvxor",
            Self::Nand => "bvnand",
            Self::Nor => "bvnor",
            Self::Xnor => "bvxnor",
            Self::Shl => "bvshl",
            Self::Lshr => "bvlshr",
            Self::Ashr => "bvashr",
            Self::Udiv => "bvudiv",
            Self::Urem => "bvurem",
            Self::Sdiv => "bvsdiv",
            Self::Srem => "bvsrem",
            Self::Smod => "bvsmod",
        }
    }
}

/// Width and evaluated uint512 value. Native OR can retain bits above its width.
/// This is a value contract, with no graph identity, hash or execution behavior.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BitVector {
    value: BigUint,
    width: u32,
}

fn mask(width: u32) -> BigUint {
    (BigUint::one() << width as usize) - 1u32
}

fn wrapping(value: BigInt, width: u32) -> BigUint {
    let modulus = BigInt::one() << width as usize;
    let remainder = value % &modulus;
    if remainder.sign() == Sign::Minus {
        (remainder + modulus).magnitude().clone()
    } else {
        remainder.magnitude().clone()
    }
}

// Native signed arithmetic has a fixed 512-bit intermediate, even at width 512.
fn signed_512(value: BigInt) -> BigInt {
    let unsigned = wrapping(value, 512);
    let negative = unsigned.bit(511);
    let result = BigInt::from(unsigned);
    if negative {
        result - (BigInt::one() << 512usize)
    } else {
        result
    }
}

impl BitVector {
    pub fn new(value: BigUint, width: u32) -> Result<Self, String> {
        if width == 0 {
            return Err("TypeError: BvNode::init(): Size cannot be equal to zero.".into());
        }
        if width > 512 {
            return Err("TypeError: BvNode::init(): Size cannot be greater than triton::bitsize::max_supported.".into());
        }
        Ok(Self {
            value: value & mask(width),
            width,
        })
    }
    pub fn value(&self) -> &BigUint {
        &self.value
    }
    /// Preserve an AST's evaluated uint512 cache, including bits above its width.
    /// Constant construction must continue to use `new`, which masks those bits.
    pub fn from_evaluated(value: BigUint, width: u32) -> Result<Self, String> {
        let mut result = Self::new(BigUint::zero(), width)?;
        if value.bits() > 512 {
            return Err("ValueError: evaluated value exceeds uint512.".into());
        }
        result.value = value;
        Ok(result)
    }
    pub fn width(&self) -> u32 {
        self.width
    }
    pub fn is_signed(&self) -> bool {
        self.value.bit(u64::from(self.width - 1))
    }
    pub fn signed_value(&self) -> BigInt {
        // The sign extension is equivalent to interpreting the declared low bits.
        if self.is_signed() {
            BigInt::from(&self.value & mask(self.width)) - (BigInt::one() << self.width as usize)
        } else {
            signed_512(BigInt::from(self.value.clone()))
        }
    }
    pub fn unary(&self, operation: UnaryOp) -> Self {
        let value = match operation {
            UnaryOp::Identity => self.value.clone(),
            UnaryOp::Not => (&self.value & mask(self.width)) ^ mask(self.width),
            UnaryOp::Neg => wrapping(-BigInt::from(self.value.clone()), self.width),
        };
        Self {
            value,
            width: self.width,
        }
    }
    pub fn binary(&self, operation: BinaryOp, other: &Self) -> Result<Self, String> {
        if self.width != other.width && operation != BinaryOp::Or {
            let name = operation.name();
            return Err(format!(
                "TypeError: B{}Node::init(): Must take two nodes of same size.",
                &name[1..]
            ));
        }
        let (a, b) = (&self.value, &other.value);
        let width_mask = mask(self.width);
        let invert = |value: BigUint| (value & &width_mask) ^ &width_mask;
        let shift = b.iter_u32_digits().next().unwrap_or(0) as usize;
        let value = match operation {
            BinaryOp::Add => (a + b) & &width_mask,
            BinaryOp::Sub => wrapping(
                BigInt::from(a.clone()) - BigInt::from(b.clone()),
                self.width,
            ),
            BinaryOp::Mul => (a * b) & &width_mask,
            BinaryOp::And => a & b,
            // Preserve BvorNode's self-comparison typo and unmasked evaluation.
            BinaryOp::Or => a | b,
            BinaryOp::Xor => a ^ b,
            BinaryOp::Nand => invert(a & b),
            BinaryOp::Nor => invert(a | b),
            BinaryOp::Xnor => invert(a ^ b),
            BinaryOp::Shl if shift >= 512 => BigUint::zero(),
            BinaryOp::Shl => (a << shift) & &width_mask,
            BinaryOp::Lshr if shift >= 512 => BigUint::zero(),
            BinaryOp::Lshr => a >> shift,
            BinaryOp::Ashr if shift >= self.width as usize => {
                if self.is_signed() {
                    width_mask
                } else {
                    BigUint::zero()
                }
            }
            BinaryOp::Ashr if shift == 0 => a.clone(),
            BinaryOp::Ashr => {
                let result = (a & &width_mask) >> shift;
                if self.is_signed() {
                    result | (&width_mask ^ (&width_mask >> shift))
                } else {
                    result
                }
            }
            BinaryOp::Udiv if b.is_zero() => width_mask,
            BinaryOp::Udiv => a / b,
            BinaryOp::Urem if b.is_zero() => a.clone(),
            BinaryOp::Urem => a % b,
            BinaryOp::Sdiv if b.is_zero() => {
                if self.signed_value().sign() == Sign::Minus {
                    BigUint::one()
                } else {
                    width_mask
                }
            }
            BinaryOp::Srem | BinaryOp::Smod if b.is_zero() => a.clone(),
            BinaryOp::Sdiv => wrapping(self.signed_value() / other.signed_value(), self.width),
            BinaryOp::Srem => wrapping(self.signed_value() % other.signed_value(), self.width),
            BinaryOp::Smod => {
                let divisor = other.signed_value();
                let remainder = self.signed_value() % &divisor;
                wrapping(signed_512(remainder + &divisor) % divisor, self.width)
            }
        };
        Ok(Self {
            value,
            width: self.width,
        })
    }
}

#[cfg(feature = "verification")]
enum Operation {
    Unary(UnaryOp),
    Binary(BinaryOp),
}
#[cfg(feature = "verification")]
struct Input {
    operation: Operation,
    width: u32,
    right_width: u32,
    a: BigUint,
    b: BigUint,
}

// Temporary test transport shares Python JSON behavior with the oracle adapter.
// Numeric methods above use only Rust and never invoke Python or original code.
#[cfg(feature = "verification")]
fn parse(request: &str) -> Option<Vec<Input>> {
    Python::initialize();
    Python::attach(|py| -> PyResult<Vec<Input>> {
        let root = py.import("json")?.call_method1("loads", (request,))?;
        let mut inputs = Vec::new();
        for item in root.get_item("ops")?.cast::<PyList>()?.iter() {
            let invalid = || pyo3::exceptions::PyValueError::new_err("invalid request");
            let name = item.get_item("op")?.extract::<String>()?;
            let operation = match name.as_str() {
                "bv" => Operation::Unary(UnaryOp::Identity),
                "bvneg" => Operation::Unary(UnaryOp::Neg),
                "bvnot" => Operation::Unary(UnaryOp::Not),
                _ => Operation::Binary(
                    [
                        BinaryOp::Add,
                        BinaryOp::Sub,
                        BinaryOp::Mul,
                        BinaryOp::And,
                        BinaryOp::Or,
                        BinaryOp::Xor,
                        BinaryOp::Nand,
                        BinaryOp::Nor,
                        BinaryOp::Xnor,
                        BinaryOp::Shl,
                        BinaryOp::Lshr,
                        BinaryOp::Ashr,
                        BinaryOp::Udiv,
                        BinaryOp::Urem,
                        BinaryOp::Sdiv,
                        BinaryOp::Srem,
                        BinaryOp::Smod,
                    ]
                    .into_iter()
                    .find(|op| op.name() == name)
                    .ok_or_else(invalid)?,
                ),
            };
            let integer = |value: Bound<'_, PyAny>| -> PyResult<u32> {
                if value.is_instance_of::<PyBool>() {
                    return Err(invalid());
                }
                value.cast::<PyInt>()?.extract::<u32>()
            };
            let width = integer(item.get_item("width")?)?;
            let right_width = integer(item.call_method1("get", ("right_width", width))?)?;
            let number = |field| -> PyResult<BigUint> {
                let value = item.get_item(field)?.extract::<String>()?;
                if value.is_empty()
                    || value.len() > 155
                    || !value.bytes().all(|c| c.is_ascii_digit())
                {
                    return Err(invalid());
                }
                let number = BigUint::parse_bytes(value.as_bytes(), 10).ok_or_else(invalid)?;
                if number.bits() > 512 {
                    return Err(invalid());
                }
                Ok(number)
            };
            let a = number("a")?;
            let b = if matches!(operation, Operation::Binary(_)) {
                number("b")?
            } else {
                BigUint::zero()
            };
            inputs.push(Input {
                operation,
                width,
                right_width,
                a,
                b,
            });
        }
        Ok(inputs)
    })
    .ok()
}

/// JSON verification seam: independent operations, exact numeric values/errors.
#[cfg(feature = "verification")]
pub fn scenario(request: String) -> Result<String, String> {
    let Some(inputs) = parse(&request) else {
        return Ok("\"invalid request\"".into());
    };
    let mut rows = Vec::with_capacity(inputs.len());
    for input in inputs {
        let result = BitVector::new(input.a, input.width).and_then(|a| match input.operation {
            Operation::Unary(op) => Ok(a.unary(op)),
            Operation::Binary(op) => a.binary(op, &BitVector::new(input.b, input.right_width)?),
        });
        rows.push(match result {
            Ok(value) => json!({"value": value.value().to_string(), "width": value.width()}),
            Err(error) => json!({"error": error}),
        });
    }
    serde_json::to_string(&rows).map_err(|error| error.to_string())
}

#[cfg(all(test, feature = "verification"))]
mod tests {
    use super::*;
    use serde_json::Value;

    fn bv(value: u64, width: u32) -> BitVector {
        BitVector::new(value.into(), width).unwrap()
    }

    #[test]
    fn wrapping_and_defined_zero_division() {
        assert_eq!(
            bv(255, 8).binary(BinaryOp::Add, &bv(1, 8)).unwrap(),
            bv(0, 8)
        );
        assert_eq!(
            bv(0, 8).binary(BinaryOp::Sub, &bv(1, 8)).unwrap(),
            bv(255, 8)
        );
        assert_eq!(
            bv(128, 8).binary(BinaryOp::Sdiv, &bv(0, 8)).unwrap(),
            bv(1, 8)
        );
        assert_eq!(
            bv(127, 8).binary(BinaryOp::Sdiv, &bv(0, 8)).unwrap(),
            bv(255, 8)
        );
        assert_eq!(
            bv(128, 8).binary(BinaryOp::Udiv, &bv(0, 8)).unwrap(),
            bv(255, 8)
        );
        assert_eq!(
            bv(128, 8).binary(BinaryOp::Srem, &bv(255, 8)).unwrap(),
            bv(0, 8)
        );
    }

    #[test]
    fn signed_remainder_and_modulo_differ() {
        assert_eq!(
            bv(251, 8).binary(BinaryOp::Srem, &bv(3, 8)).unwrap(),
            bv(254, 8)
        );
        assert_eq!(
            bv(251, 8).binary(BinaryOp::Smod, &bv(3, 8)).unwrap(),
            bv(1, 8)
        );
        // The native 512-bit intermediate overflows in (remainder + divisor).
        let largest = BitVector::new(mask(511), 512).unwrap();
        assert_eq!(
            bv(2, 512).binary(BinaryOp::Smod, &largest).unwrap(),
            bv(0, 512)
        );
    }

    #[test]
    fn shifts_narrow_counts_and_saturate() {
        let shift = bv((1 << 32) + 1, 64);
        assert_eq!(
            bv(128, 64).binary(BinaryOp::Lshr, &shift).unwrap(),
            bv(64, 64)
        );
        assert_eq!(
            bv(128, 8).binary(BinaryOp::Ashr, &bv(255, 8)).unwrap(),
            bv(255, 8)
        );
        assert_eq!(
            bv(128, 8).binary(BinaryOp::Lshr, &bv(255, 8)).unwrap(),
            bv(0, 8)
        );
    }

    #[test]
    fn native_or_accepts_mismatched_width_without_masking() {
        let result = bv(1, 1).binary(BinaryOp::Or, &bv(128, 8)).unwrap();
        assert_eq!(result.width(), 1);
        assert_eq!(result.value(), &BigUint::from(129u32));
        assert!(bv(1, 1).binary(BinaryOp::And, &bv(128, 8)).is_err());
        assert!(BitVector::new(0u32.into(), 0).is_err());
        assert!(BitVector::new(0u32.into(), 513).is_err());
    }

    #[test]
    fn evaluated_cache_keeps_high_bits_and_checks_the_uint512_domain() {
        let raw = BitVector::from_evaluated(257u32.into(), 8).unwrap();
        assert_eq!(raw.value(), &BigUint::from(257u32));
        assert_eq!(BitVector::new(257u32.into(), 8).unwrap(), bv(1, 8));
        assert_eq!(
            raw.binary(BinaryOp::Lshr, &bv(1, 8)).unwrap().value(),
            &BigUint::from(128u32)
        );
        assert_eq!(raw.binary(BinaryOp::Urem, &bv(0, 8)).unwrap(), raw);
        assert!(BitVector::from_evaluated(BigUint::one() << 512usize, 8).is_err());
        assert!(BitVector::from_evaluated(0u32.into(), 0).is_err());
        assert!(BitVector::from_evaluated(0u32.into(), 513).is_err());
    }

    #[test]
    fn signed_cache_sign_extends_by_or_without_discarding_high_bits() {
        let raw = BitVector::from_evaluated(0x180u32.into(), 8).unwrap();
        assert_eq!(raw.signed_value(), -BigInt::from(128u32));
        let ordinary = BitVector::new(0x80u32.into(), 8).unwrap();
        assert_eq!(ordinary.signed_value(), -BigInt::from(128u32));
        assert_eq!(
            raw.binary(BinaryOp::Sdiv, &BitVector::new(2u32.into(), 8).unwrap())
                .unwrap()
                .value(),
            &BigUint::from(192u32),
        );
        let wide_quotient = BitVector::from_evaluated(0x1ffu32.into(), 8)
            .unwrap()
            .binary(BinaryOp::Udiv, &BitVector::new(1u32.into(), 8).unwrap())
            .unwrap();
        assert_eq!(wide_quotient.value(), &BigUint::from(0x1ffu32));
    }

    #[test]
    fn complete_native_recording_matches_exactly() {
        for (index, line) in include_str!("../cases.jsonl").lines().enumerate() {
            let case: Value = serde_json::from_str(line).unwrap();
            assert_eq!(
                scenario(case["args"][0].as_str().unwrap().into()).unwrap(),
                case["ok"].as_str().unwrap(),
                "recorded case {index}"
            );
        }
    }
}
