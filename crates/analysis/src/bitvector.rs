//! Independent evaluation of validated typed bitvector DAGs for SAT substitution.

use num_bigint::{BigInt, BigUint, Sign};
use num_traits::{One, ToPrimitive, Zero};
use serde_json::Value;
use std::collections::HashMap;

fn signed(value: &BigUint, width: usize) -> BigInt {
    let n = BigInt::from(value.clone());
    if width > 0 && value.bit((width - 1) as u64) {
        n - (BigInt::one() << width)
    } else {
        n
    }
}

fn normalize(value: BigInt, width: usize) -> BigUint {
    let modulus = BigInt::one() << width;
    ((value % &modulus + &modulus) % modulus)
        .to_biguint()
        .unwrap()
}

/// Parse exact unsigned decimal/hex text within `width` bits, or reject malformed/overflow values.
pub fn number(value: &Value, width: u64) -> Result<BigUint, String> {
    let text = value
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 157)
        .ok_or("bitvector values require exact text")?;
    let (digits, radix) = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .map_or((text, 10), |hex| (hex, 16));
    if digits.is_empty()
        || !digits.bytes().all(|c| {
            if radix == 16 {
                c.is_ascii_hexdigit()
            } else {
                c.is_ascii_digit()
            }
        })
    {
        return Err("invalid bitvector value".into());
    }
    let number = BigUint::parse_bytes(digits.as_bytes(), radix).ok_or("invalid bitvector value")?;
    if width > 512 || number.bits() > width {
        return Err("bitvector value exceeds width".into());
    }
    Ok(number)
}

/// Evaluate topologically validated nodes using assignments, never observed producer values.
pub fn evaluate(
    nodes: &[Value],
    assignments: &serde_json::Map<String, Value>,
) -> Result<HashMap<String, BigUint>, String> {
    let mut values: HashMap<String, BigUint> = HashMap::new();
    let mut widths = HashMap::new();
    for node in nodes {
        let id = node["id"].as_str().ok_or("missing evaluation node id")?;
        let width = node["bitWidth"]
            .as_u64()
            .ok_or("missing evaluation width")? as usize;
        let inputs = node["inputs"]
            .as_array()
            .ok_or("missing evaluation inputs")?;
        let args = inputs
            .iter()
            .map(|key| {
                values
                    .get(key.as_str().unwrap())
                    .cloned()
                    .ok_or("evaluation input is not selected".to_string())
            })
            .collect::<Result<Vec<_>, _>>()?;
        let child_width = |i: usize| widths[inputs[i].as_str().unwrap()];
        let mask = (BigUint::one() << width) - BigUint::one();
        let boolean = |value: bool| BigUint::from(u8::from(value));
        let value = match node["kind"].as_str() {
            Some("constant") => {
                BigUint::parse_bytes(node["value"].as_str().unwrap().as_bytes(), 10)
                    .ok_or("invalid evaluation literal")?
            }
            Some("entryRegister" | "entryMemory" | "unknownSource")
                if node["kind"] != "unknownSource"
                    || node["provenance"]["kind"] == "OpaqueCall"
                        && node["policy"] == "frozen"
                        && node["value"].is_string() =>
            {
                let text = assignments
                    .get(node["sourceId"].as_str().unwrap())
                    .and_then(Value::as_str)
                    .ok_or("missing evaluation source")?;
                number(&Value::String(text.into()), width as u64)?
            }
            Some("entryDefinition" | "producer" | "memoryRead" | "modeledDefinition") => {
                args[0].clone()
            }
            Some("operation") => {
                let a = &args[0];
                let b = args.get(1);
                let bools = || args.iter().map(|v| !v.is_zero());
                match node["op"].as_str().unwrap_or("") {
                    "BVADD" => a + b.unwrap(),
                    "BVSUB" => normalize(
                        BigInt::from(a.clone()) - BigInt::from(b.unwrap().clone()),
                        width,
                    ),
                    "BVMUL" => a * b.unwrap(),
                    "BVAND" => a & b.unwrap(),
                    "BVOR" => a | b.unwrap(),
                    "BVXOR" => a ^ b.unwrap(),
                    "BVNAND" => &mask ^ (a & b.unwrap()),
                    "BVNOR" => &mask ^ (a | b.unwrap()),
                    "BVXNOR" => &mask ^ (a ^ b.unwrap()),
                    "BVNOT" => &mask ^ a,
                    "BVNEG" => normalize(-BigInt::from(a.clone()), width),
                    "BVUDIV" => {
                        if b.unwrap().is_zero() {
                            mask.clone()
                        } else {
                            a / b.unwrap()
                        }
                    }
                    "BVUREM" => {
                        if b.unwrap().is_zero() {
                            a.clone()
                        } else {
                            a % b.unwrap()
                        }
                    }
                    "BVSDIV" | "BVSREM" | "BVSMOD" => {
                        let left = signed(a, width);
                        let right = signed(b.unwrap(), width);
                        let op = node["op"].as_str().unwrap();
                        let result = if right.is_zero() {
                            if op == "BVSDIV" {
                                if left.sign() == Sign::Minus {
                                    BigInt::one()
                                } else {
                                    -BigInt::one()
                                }
                            } else {
                                left
                            }
                        } else if op == "BVSDIV" {
                            left / right
                        } else {
                            let rem = &left % &right;
                            if op == "BVSMOD" && !rem.is_zero() && rem.sign() != right.sign() {
                                rem + right
                            } else {
                                rem
                            }
                        };
                        normalize(result, width)
                    }
                    "BVSHL" | "BVLSHR" | "BVASHR" => {
                        let shift = b.unwrap().to_usize().unwrap_or(usize::MAX);
                        match node["op"].as_str().unwrap() {
                            "BVSHL" => {
                                if shift >= width {
                                    BigUint::zero()
                                } else {
                                    a << shift
                                }
                            }
                            "BVLSHR" => {
                                if shift >= width {
                                    BigUint::zero()
                                } else {
                                    a >> shift
                                }
                            }
                            _ => normalize(signed(a, width) >> shift.min(width), width),
                        }
                    }
                    "BVROL" | "BVROR" => {
                        let (value, rotation) = if child_width(0) == 0 {
                            (b.unwrap(), a)
                        } else {
                            (a, b.unwrap())
                        };
                        let shift = (rotation % BigUint::from(width)).to_usize().unwrap();
                        if shift == 0 {
                            value.clone()
                        } else if node["op"] == "BVROL" {
                            (value << shift) | (value >> (width - shift))
                        } else {
                            (value >> shift) | (value << (width - shift))
                        }
                    }
                    "EXTRACT" => &args[2] >> args[1].to_usize().ok_or("invalid extraction")?,
                    "ZX" => b.unwrap().clone(),
                    "SX" => normalize(signed(b.unwrap(), child_width(1)), width),
                    "CONCAT" => args
                        .iter()
                        .enumerate()
                        .fold(BigUint::zero(), |value, (i, part)| {
                            (value << child_width(i)) | part
                        }),
                    "ITE" => {
                        if !a.is_zero() {
                            args[1].clone()
                        } else {
                            args[2].clone()
                        }
                    }
                    "EQUAL" => boolean(a == b.unwrap()),
                    "DISTINCT" => {
                        boolean(args.iter().enumerate().all(|(i, v)| !args[..i].contains(v)))
                    }
                    "BVULT" => boolean(a < b.unwrap()),
                    "BVULE" => boolean(a <= b.unwrap()),
                    "BVUGT" => boolean(a > b.unwrap()),
                    "BVUGE" => boolean(a >= b.unwrap()),
                    "BVSLT" => {
                        boolean(signed(a, child_width(0)) < signed(b.unwrap(), child_width(1)))
                    }
                    "BVSLE" => {
                        boolean(signed(a, child_width(0)) <= signed(b.unwrap(), child_width(1)))
                    }
                    "BVSGT" => {
                        boolean(signed(a, child_width(0)) > signed(b.unwrap(), child_width(1)))
                    }
                    "BVSGE" => {
                        boolean(signed(a, child_width(0)) >= signed(b.unwrap(), child_width(1)))
                    }
                    "LAND" => boolean(bools().all(|v| v)),
                    "LOR" => boolean(bools().any(|v| v)),
                    "LXOR" => boolean(bools().fold(false, |left, right| left ^ right)),
                    "IFF" => boolean(args.iter().all(|v| v == a)),
                    "LNOT" => boolean(a.is_zero()),
                    "BSWAP" => {
                        let bytes = a.to_bytes_le();
                        let mut padded = vec![0; width.div_ceil(8)];
                        padded[..bytes.len()].copy_from_slice(&bytes);
                        BigUint::from_bytes_be(&padded)
                    }
                    _ => return Err("unsupported typed evaluation operation".into()),
                }
            }
            _ => return Err("unknown dependency cannot validate a model".into()),
        };
        values.insert(id.to_owned(), if width == 0 { value } else { value & mask });
        widths.insert(id.to_owned(), width);
    }
    Ok(values)
}
