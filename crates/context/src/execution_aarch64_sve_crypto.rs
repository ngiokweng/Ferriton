//! SVE2 crypto transformations operate independently on each architectural block.

use super::*;

pub(super) fn supports(name: &str) -> bool {
    matches!(
        name,
        "aese"
            | "aesd"
            | "aesmc"
            | "aesimc"
            | "sm4e"
            | "sm4ekey"
            | "rax1"
            | "xar"
            | "pmullb"
            | "pmullt"
    )
}

impl ArmContext {
    pub(super) fn sve_crypto_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        spec: &Sve,
        vl: u32,
        inputs: &mut Inputs,
    ) -> Result<(), String> {
        let dst = spec.reg(0)?;
        let name = spec.name.as_str();
        let a = inputs.read(self, live, spec.reg(1)?)?;
        let b = if spec.args.len() > 2 {
            Some(inputs.read(self, live, spec.reg(2)?)?)
        } else {
            None
        };
        let mut parts = Vec::new();
        if name.starts_with("aes") || name.starts_with("sm4") {
            for block in 0..vl / 128 {
                let a = self.sve_lane(&a, block, 128)?;
                let b = if let Some(b) = &b {
                    Some(self.sve_lane(b, block, 128)?)
                } else {
                    None
                };
                parts.push(match name {
                    "aese" | "aesd" => self.crypto_aes_round(
                        if name == "aese" { 11 } else { 10 },
                        &a,
                        b.as_ref().ok_or(OPERANDS)?,
                    )?,
                    "aesmc" | "aesimc" => {
                        self.crypto_aes_mix(if name == "aesmc" { 13 } else { 12 }, &a)?
                    }
                    _ => self.crypto_sm4_rounds(&a, b.as_ref().ok_or(OPERANDS)?, name == "sm4e")?,
                });
            }
        } else if name.starts_with("pmull") {
            let bits = element_bits(spec.arg(1)?).ok_or(OPERANDS)?;
            let width = bits * 2;
            let upper = u32::from(name == "pmullt");
            for lane in 0..vl / width {
                let left =
                    self.sve_resize(&self.sve_lane(&a, lane * 2 + upper, bits)?, width, false)?;
                let right = self.sve_lane(b.as_ref().ok_or(OPERANDS)?, lane * 2 + upper, bits)?;
                let mut product = self.sve_constant(0, width)?;
                for bit in 0..bits {
                    let selected = self.sve_lane(&right, bit, 1)?;
                    let mask = AstContext::unary(
                        &self.ast,
                        UnaryOp::Neg,
                        &self.sve_resize(&selected, width, false)?,
                    )?;
                    let shifted = AstContext::binary(
                        &self.ast,
                        BinaryOp::Shl,
                        &left,
                        &self.sve_constant(bit.into(), width)?,
                    )?;
                    let term = AstContext::binary(&self.ast, BinaryOp::And, &mask, &shifted)?;
                    product = AstContext::binary(&self.ast, BinaryOp::Xor, &product, &term)?;
                }
                parts.push(product);
            }
        } else {
            let bits = spec.bits;
            let shift = if name == "xar" {
                immediate(spec.arg(3)?).ok_or(OPERANDS)?
            } else {
                1
            };
            if shift < 0 || shift > bits.into() {
                return Err(OPERANDS.into());
            }
            for lane in 0..vl / bits {
                let a = self.sve_lane(&a, lane, bits)?;
                let b = self.sve_lane(b.as_ref().ok_or(OPERANDS)?, lane, bits)?;
                parts.push(if name == "rax1" {
                    AstContext::binary(
                        &self.ast,
                        BinaryOp::Xor,
                        &a,
                        &AstContext::bvrol(&self.ast, &b, 1)?,
                    )?
                } else {
                    AstContext::bvror(
                        &self.ast,
                        &AstContext::binary(&self.ast, BinaryOp::Xor, &a, &b)?,
                        shift as u32,
                    )?
                });
            }
        }
        parts.reverse();
        self.sve_publish(
            live,
            dst,
            &AstContext::concat_many(&self.ast, &parts)?,
            inputs.tainted,
        )
    }
}
