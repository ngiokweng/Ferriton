//! Fixed-width bitvector arithmetic.
#![forbid(unsafe_code)]

use num_bigint::{BigInt, BigUint, Sign};
use num_traits::{One, ToPrimitive, Zero};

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

/// Width and evaluated integer, preserving native uint512 behavior for legacy widths.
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
        if width > 524288 {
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
    /// Preserve an AST's evaluated cache, including legacy bits above its width.
    /// Constant construction must continue to use `new`, which masks those bits.
    pub fn from_evaluated(value: BigUint, width: u32) -> Result<Self, String> {
        let mut result = Self::new(BigUint::zero(), width)?;
        if value.bits() > u64::from(width.max(512)) {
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
        } else if self.width <= 512 {
            signed_512(BigInt::from(self.value.clone()))
        } else {
            BigInt::from(self.value.clone())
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
        // Oversized shifts saturate; narrowing their low bits could turn them into zero.
        let shift = b.to_usize().unwrap_or(usize::MAX);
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
            BinaryOp::Shl if shift >= self.width.max(512) as usize => BigUint::zero(),
            BinaryOp::Shl => (a << shift) & &width_mask,
            BinaryOp::Lshr if shift >= self.width.max(512) as usize => BigUint::zero(),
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
                // The intermediate sum can exceed the signed 512-bit domain.
                wrapping((remainder + &divisor) % divisor, self.width)
            }
        };
        Ok(Self {
            value,
            width: self.width,
        })
    }
}

// Temporary test transport shares Python JSON behavior with the oracle adapter.
// Numeric methods above use only Rust and never invoke Python or original code.
