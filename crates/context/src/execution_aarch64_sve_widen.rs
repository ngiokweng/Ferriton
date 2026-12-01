//! SVE2 widening arithmetic and interleaved narrowing operations.

use super::*;

pub(super) fn supports(name: &str) -> bool {
    matches!(
        name,
        "saddlb"
            | "saddlt"
            | "uaddlb"
            | "uaddlt"
            | "ssublb"
            | "ssublt"
            | "usublb"
            | "usublt"
            | "saddlbt"
            | "ssublbt"
            | "ssubltb"
            | "saddwb"
            | "saddwt"
            | "uaddwb"
            | "uaddwt"
            | "ssubwb"
            | "ssubwt"
            | "usubwb"
            | "usubwt"
            | "smullb"
            | "smullt"
            | "umullb"
            | "umullt"
            | "smlalb"
            | "smlalt"
            | "umlalb"
            | "umlalt"
            | "smlslb"
            | "smlslt"
            | "umlslb"
            | "umlslt"
            | "sshllb"
            | "sshllt"
            | "ushllb"
            | "ushllt"
            | "shrnb"
            | "shrnt"
            | "rshrnb"
            | "rshrnt"
            | "sqxtnb"
            | "sqxtnt"
            | "uqxtnb"
            | "uqxtnt"
            | "sqxtunb"
            | "sqxtunt"
            | "sabdlb"
            | "sabdlt"
            | "uabdlb"
            | "uabdlt"
            | "sabalb"
            | "sabalt"
            | "uabalb"
            | "uabalt"
            | "sqdmullb"
            | "sqdmullt"
            | "sqdmlalb"
            | "sqdmlalt"
            | "sqdmlslb"
            | "sqdmlslt"
            | "sqdmlalbt"
            | "sqdmlslbt"
            | "sqshrnb"
            | "sqshrnt"
            | "uqshrnb"
            | "uqshrnt"
            | "sqrshrnb"
            | "sqrshrnt"
            | "uqrshrnb"
            | "uqrshrnt"
            | "sqshrunb"
            | "sqshrunt"
            | "sqrshrunb"
            | "sqrshrunt"
            | "addhnb"
            | "addhnt"
            | "subhnb"
            | "subhnt"
            | "raddhnb"
            | "raddhnt"
            | "rsubhnb"
            | "rsubhnt"
    )
}

impl ArmContext {
    pub(super) fn sve_widen_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        spec: &Sve,
        vl: u32,
        inputs: &mut Inputs,
    ) -> Result<(), String> {
        let name = spec.name.as_str();
        let bits = spec.bits;
        let high_narrow = name.contains("addhn") || name.contains("subhn");
        let narrow =
            name.contains("xt") || name.contains("shrn") || name.contains("shrun") || high_narrow;
        if (narrow && bits > 32) || (!narrow && bits < 16) {
            return Err(OPERANDS.into());
        }
        let dst = spec.reg(0)?;
        let a = inputs.read(self, live, spec.reg(1)?)?;
        let upper = u32::from(name.ends_with('t'));
        let mut parts = Vec::new();
        if narrow {
            let old = if upper == 1 {
                Some(inputs.read(self, live, dst)?)
            } else {
                None
            };
            let shift = if high_narrow {
                bits.into()
            } else if name.contains("shrn") || name.contains("shrun") {
                immediate(spec.arg(2)?).ok_or(OPERANDS)?
            } else {
                0
            };
            if shift < 0 || shift > bits.into() {
                return Err(OPERANDS.into());
            }
            for lane in 0..vl / (bits * 2) {
                let input = self.sve_lane(&a, lane, bits * 2)?;
                let value = if name.contains("shrn") || name.contains("shrun") || high_narrow {
                    let signed = name.starts_with('s');
                    let mut widened = self.sve_resize(&input, bits * 2 + 2, signed)?;
                    if high_narrow {
                        let b = inputs.read(self, live, spec.reg(2)?)?;
                        let right = self.sve_resize(
                            &self.sve_lane(&b, lane, bits * 2)?,
                            bits * 2 + 2,
                            false,
                        )?;
                        widened = AstContext::binary(
                            &self.ast,
                            if name.contains("subhn") {
                                BinaryOp::Sub
                            } else {
                                BinaryOp::Add
                            },
                            &widened,
                            &right,
                        )?;
                    }
                    if (name.starts_with('r') || name.contains("rshrn") || name.contains("rshrun"))
                        && shift > 0
                    {
                        widened = AstContext::binary(
                            &self.ast,
                            BinaryOp::Add,
                            &widened,
                            &self.sve_constant(1i128 << (shift - 1), bits * 2 + 2)?,
                        )?;
                    }
                    let shifted = AstContext::binary(
                        &self.ast,
                        BinaryOp::Ashr,
                        &widened,
                        &self.sve_constant(shift, bits * 2 + 2)?,
                    )?;
                    if name.contains('q') {
                        self.saturate_node(&shifted, bits, signed && !name.contains("shrun"))?
                            .0
                    } else {
                        self.sve_resize(&shifted, bits, false)?
                    }
                } else if name.starts_with("sqxtun") {
                    let signed = self.sve_resize(&input, bits * 2 + 1, true)?;
                    self.saturate_node(&signed, bits, false)?.0
                } else {
                    let signed = name.starts_with('s');
                    let exact = self.sve_resize(&input, bits * 2 + 1, signed)?;
                    self.saturate_node(&exact, bits, signed)?.0
                };
                if let Some(old) = &old {
                    parts.push(self.sve_lane(old, lane * 2, bits)?);
                    parts.push(value);
                } else {
                    parts.push(value);
                    parts.push(self.sve_constant(0, bits)?);
                }
            }
        } else {
            let signed = name.starts_with('s');
            let shift = name.contains("shll");
            let b = if !shift {
                Some(inputs.read(self, live, spec.reg(2)?)?)
            } else {
                None
            };
            let accumulate =
                name.contains("mlal") || name.contains("mlsl") || name.contains("abal");
            let doubling = name.starts_with("sqd");
            let absolute = name.contains("abdl") || name.contains("abal");
            let old = if accumulate {
                Some(inputs.read(self, live, dst)?)
            } else {
                None
            };
            let wide_first = name.contains("addw") || name.contains("subw");
            let cross = name.ends_with("bt") || name.ends_with("tb");
            let sel_a = if cross {
                u32::from(name.ends_with("tb"))
            } else {
                upper
            };
            let sel_b = if cross { 1 - sel_a } else { upper };
            let immediate_shift = if shift {
                immediate(spec.arg(2)?).ok_or(OPERANDS)?
            } else {
                0
            };
            if immediate_shift < 0 || immediate_shift >= i128::from(bits / 2) {
                return Err(OPERANDS.into());
            }
            for lane in 0..vl / bits {
                let width = if doubling || absolute { bits + 2 } else { bits };
                let left = if wide_first {
                    self.sve_lane(&a, lane, bits)?
                } else {
                    self.sve_resize(
                        &self.sve_lane(&a, lane * 2 + sel_a, bits / 2)?,
                        width,
                        signed,
                    )?
                };
                let right = if let Some(b) = &b {
                    let text = spec.arg(2)?;
                    let index = if let Some((_, suffix)) = text.split_once('[') {
                        let indexed: u32 =
                            suffix.trim_end_matches(']').parse().map_err(|_| OPERANDS)?;
                        (lane * bits / 128) * (256 / bits) + indexed
                    } else {
                        lane * 2 + sel_b
                    };
                    self.sve_resize(&self.sve_lane(b, index, bits / 2)?, width, signed)?
                } else {
                    self.sve_constant(immediate_shift, bits)?
                };
                let op = if absolute {
                    BinaryOp::Sub
                } else if shift {
                    BinaryOp::Shl
                } else if name.contains("mull") || accumulate {
                    BinaryOp::Mul
                } else if name.contains("sub") {
                    BinaryOp::Sub
                } else {
                    BinaryOp::Add
                };
                let mut value = AstContext::binary(&self.ast, op, &left, &right)?;
                if absolute {
                    value = self.sve_resize(&self.sve_unary("abs", &value)?, bits, false)?;
                } else if doubling {
                    value = AstContext::binary(
                        &self.ast,
                        BinaryOp::Shl,
                        &value,
                        &self.sve_constant(1, width)?,
                    )?;
                    value = self.saturate_node(&value, bits, true)?.0;
                }
                if let Some(old) = &old {
                    let previous = self.sve_lane(old, lane, bits)?;
                    let previous = if doubling {
                        self.sve_resize(&previous, width, true)?
                    } else {
                        previous
                    };
                    let value_extended = if doubling {
                        self.sve_resize(&value, width, true)?
                    } else {
                        value
                    };
                    value = AstContext::binary(
                        &self.ast,
                        if name.contains("mlsl") {
                            BinaryOp::Sub
                        } else {
                            BinaryOp::Add
                        },
                        &previous,
                        &value_extended,
                    )?;
                    if doubling {
                        value = self.saturate_node(&value, bits, true)?.0;
                    }
                }
                parts.push(value);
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
