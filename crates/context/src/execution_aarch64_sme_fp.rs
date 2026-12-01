//! SME outer products retain each instruction's pair grouping and ZA FP rules.

use super::*;
use crate::execution::fp_arithmetic::FpFormat;

impl ArmContext {
    /// Apply masked floating outer products without publishing FPSR exception events.
    pub(super) fn sme_fp_outer_product(
        &mut self,
        live: &mut LiveInstruction<'_>,
        spec: &Sme,
        inputs: &mut Inputs,
    ) -> Result<(), String> {
        let svl = self.sme_vector_length()?;
        let bits = element_bits(spec.arg(0)?).ok_or(OPERANDS)?;
        let tile: u32 = spec
            .reg(0)?
            .strip_prefix("za")
            .ok_or(OPERANDS)?
            .parse()
            .map_err(|_| OPERANDS)?;
        let input_bits = element_bits(spec.arg(3)?).ok_or(OPERANDS)?;
        if !((input_bits == bits && matches!(bits, 32 | 64)) || (bits == 32 && input_bits == 16)) {
            return Err(OPERANDS.into());
        }
        let a = inputs.read(self, live, spec.reg(3)?)?;
        let b = inputs.read(self, live, spec.reg(4)?)?;
        let p = inputs.read(self, live, spec.reg(1)?)?;
        let q = inputs.read(self, live, spec.reg(2)?)?;
        let fpcr = inputs.read(self, live, "fpcr")?;
        let control = self.sme_binary(
            BinaryOp::Or,
            &fpcr,
            &self.sme_constant(1 << 25, fpcr.bitvector_size())?,
        )?;
        let subtract = spec.name.ends_with('s');
        let bfloat = spec.name.starts_with("bf");
        let mut outputs = Vec::new();
        for row in 0..svl / bits {
            let name = format!("za_row{}", tile + row * (bits / 8));
            let old = inputs.read(self, live, &name)?;
            let mut lanes = Vec::new();
            for col in 0..svl / bits {
                let acc = self.sme_lane(&old, col, bits)?;
                let (active, next) = if input_bits == bits {
                    let active = AstContext::land(
                        &self.ast,
                        &self.sme_active(&p, row, bits)?,
                        &self.sme_active(&q, col, bits)?,
                    )?;
                    let left = self.sme_lane(&a, row, bits)?;
                    let left = if subtract {
                        self.fp_sign_controlled(&left, false, &fpcr)?
                    } else {
                        left
                    };
                    let right = self.sme_lane(&b, col, bits)?;
                    let format = if bits == 64 {
                        FpFormat::Double
                    } else {
                        FpFormat::Single
                    };
                    let next = self.fp_fma(&left, &right, &acc, format, &control)?.value;
                    (active, next)
                } else {
                    let mut left_pair = Vec::new();
                    let mut right_pair = Vec::new();
                    let mut pair_active = Vec::new();
                    for k in 0..2 {
                        let row_active = self.sme_active(&p, 2 * row + k, 16)?;
                        let col_active = self.sme_active(&q, 2 * col + k, 16)?;
                        let left = self.sme_lane(&a, 2 * row + k, 16)?;
                        let left = if subtract {
                            if bfloat {
                                self.sme_binary(
                                    BinaryOp::Xor,
                                    &left,
                                    &self.sme_constant(0x8000, 16)?,
                                )?
                            } else {
                                self.fp_sign_controlled(&left, false, &fpcr)?
                            }
                        } else {
                            left
                        };
                        // Mask each input independently: a disabled partner becomes +0.
                        // If the other pair is active, zero-times-infinity still produces NaN.
                        left_pair.push(AstContext::ite(
                            &self.ast,
                            &row_active,
                            &left,
                            &self.sme_constant(0, 16)?,
                        )?);
                        right_pair.push(AstContext::ite(
                            &self.ast,
                            &col_active,
                            &self.sme_lane(&b, 2 * col + k, 16)?,
                            &self.sme_constant(0, 16)?,
                        )?);
                        pair_active.push(AstContext::land(&self.ast, &row_active, &col_active)?);
                    }
                    let active = AstContext::lor(&self.ast, &pair_active[0], &pair_active[1])?;
                    let left = self.sme_pack(&left_pair)?;
                    let right = self.sme_pack(&right_pair)?;
                    let next = if bfloat {
                        self.fp_bfloat_dot(&acc, &left, &right, &fpcr)?.value
                    } else {
                        self.fp_half_dot_add(&acc, &left, &right, &fpcr)?
                    };
                    (active, next)
                };
                lanes.push(AstContext::ite(&self.ast, &active, &next, &acc)?);
            }
            outputs.push((name, self.sme_pack(&lanes)?));
        }
        for (name, value) in outputs {
            self.sme_publish(live, &name, &value, inputs.tainted)?;
        }
        Ok(())
    }
}
