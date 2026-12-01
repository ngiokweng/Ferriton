//! Block tag transfers with implementation-defined sizes and explicit size paths.

use super::*;

impl ArmContext {
    /// Execute grouped tag transfers and DC zero/tag writes in the selected architectural image.
    pub(super) fn aarch64_tag_group_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        name: &str,
    ) -> Result<(), String> {
        let bits = self.aarch64_control_bits()?;
        let dc = name == "dc";
        let name = if dc {
            match Self::operand_live(live, 0)?.immediate().get_value() {
                198 => "dc_gva",
                199 => "dc_gzva",
                206 => "dc_zva",
                _ => return Err(OPERANDS.into()),
            }
        } else {
            name
        };
        let operand = Self::operand_live(live, 1)?;
        let base = if dc {
            operand.register().clone()
        } else {
            operand.memory().base().clone()
        };
        let address = self.input_live(live, &mut OperandWrapper::from_register(&base))?;
        let base_tainted = self.state()?.taint.is_register_tainted(&base);
        let control_register = self.register("sctlr_el1")?;
        let control =
            self.input_live(live, &mut OperandWrapper::from_register(&control_register))?;
        let control_tainted = self.state()?.taint.is_register_tainted(&control_register);
        if base.get_name() == "sp" {
            let checked = AstContext::equal(
                &self.ast,
                &AstContext::extract(
                    &self.ast,
                    bits.stack_alignment,
                    bits.stack_alignment,
                    &control,
                )?,
                &self.mte_constant(1, 1)?,
            )?;
            let aligned = AstContext::equal(
                &self.ast,
                &AstContext::extract(&self.ast, 3, 0, &address)?,
                &self.mte_constant(0, 4)?,
            )?;
            let allowed =
                AstContext::lor(&self.ast, &AstContext::lnot(&self.ast, &checked)?, &aligned)?;
            let succeeds = allowed.evaluate() != BigUint::default();
            if allowed.is_symbolized() {
                let condition = if succeeds {
                    allowed
                } else {
                    AstContext::lnot(&self.ast, &allowed)?
                };
                self.push_path_constraint(&condition, "MTE SP alignment".into())?;
            }
            if !succeeds {
                self.state_mut()?.aarch64_fault = ExecutionFault::AlignmentFault;
                return Ok(());
            }
        }

        let zero = matches!(name, "stzgm" | "dc_zva" | "dc_gzva");
        let size_register = self.register(if zero || dc { "dczid_el0" } else { "gmid_el1" })?;
        let size_input =
            self.input_live(live, &mut OperandWrapper::from_register(&size_register))?;
        let size_tainted = self.state()?.taint.is_register_tainted(&size_register);
        let bs = AstContext::extract(&self.ast, 3, 0, &size_input)?;
        let exponent = bs.evaluate().iter_u32_digits().next().unwrap_or(0);
        if !(2..=if zero || dc { 9 } else { 6 }).contains(&exponent) {
            return Err(
                "Context::MTE(): Invalid implementation-defined tag-transfer block size.".into(),
            );
        }
        // The transfer count changes the executed trace, just as a branch does. Keep
        // the selected configuration explicit so another size requires re-execution.
        if bs.is_symbolized() {
            let selected =
                AstContext::equal(&self.ast, &bs, &self.mte_constant(exponent.into(), 4)?)?;
            self.push_path_constraint(&selected, "MTE transfer block size".into())?;
        }
        let size = 4u64 << exponent;
        let aligned = AstContext::binary(
            &self.ast,
            BinaryOp::And,
            &address,
            &self.mte_constant(!(size - 1), 64)?,
        )?;
        let tcr_register = self.register("tcr_el1")?;
        let tcr = self.input_live(live, &mut OperandWrapper::from_register(&tcr_register))?;
        let address_tainted =
            base_tainted | size_tainted | self.state()?.taint.is_register_tainted(&tcr_register);
        let source = if dc {
            address.clone()
        } else if name == "ldgm" {
            self.mte_constant(0, 64)?
        } else {
            self.input_at(live, 0)?
        };
        let source_tainted = if dc {
            base_tainted
        } else {
            name != "ldgm"
                && self
                    .state()?
                    .taint
                    .is_tainted(&Self::operand_live(live, 0)?)
        };
        let enabled = AstContext::equal(
            &self.ast,
            &AstContext::extract(&self.ast, bits.tag_access, bits.tag_access, &control)?,
            &self.mte_constant(1, 1)?,
        )?;
        let mut result = self.mte_constant(0, 64)?;
        let mut result_tainted = address_tainted | control_tainted;
        let arrays = if name == "ldgm" {
            Some(self.aarch64_tag_arrays()?)
        } else {
            None
        };
        let mut deferred_zeros = Vec::new();

        for granule in 0..size / 16 {
            let logical = AstContext::binary(
                &self.ast,
                BinaryOp::Add,
                &aligned,
                &self.mte_constant(granule * 16, 64)?,
            )?;
            let flat = self.mte_flat_address(&logical, &tcr)?;
            // A smaller block uses the nibbles selected by address[7:4], not
            // necessarily the least significant nibbles of the packed register.
            let nibble = AstContext::extract(&self.ast, 7, 4, &logical)?;
            let shift = AstContext::binary(
                &self.ast,
                BinaryOp::Shl,
                &AstContext::zx(&self.ast, 60, &nibble)?,
                &self.mte_constant(2, 64)?,
            )?;
            if let Some((array, taint)) = &arrays {
                let value = AstContext::select_node(&self.ast, array, &flat)?;
                let tag = AstContext::extract(&self.ast, 3, 0, &value)?;
                let tag = AstContext::ite(&self.ast, &enabled, &tag, &self.mte_constant(0, 4)?)?;
                let packed = AstContext::binary(
                    &self.ast,
                    BinaryOp::Shl,
                    &AstContext::zx(&self.ast, 60, &tag)?,
                    &shift,
                )?;
                result = AstContext::binary(&self.ast, BinaryOp::Or, &result, &packed)?;
                if enabled.evaluate() != BigUint::default() {
                    result_tainted |= AstContext::select_node(&self.ast, taint, &flat)?.evaluate()
                        != BigUint::default();
                }
            } else {
                let tag = if dc {
                    AstContext::extract(&self.ast, 59, 56, &source)?
                } else if zero {
                    AstContext::extract(&self.ast, 3, 0, &source)?
                } else {
                    let packed = AstContext::binary(&self.ast, BinaryOp::Lshr, &source, &shift)?;
                    AstContext::extract(&self.ast, 3, 0, &packed)?
                };
                if name != "dc_zva" {
                    self.mte_store_tag_live(
                        live,
                        &flat,
                        &tag,
                        &enabled,
                        address_tainted | control_tainted | source_tainted,
                    )?;
                }
                if zero {
                    if dc {
                        deferred_zeros.push(flat);
                    } else {
                        self.aarch64_zero_tag_granule_live(live, &flat, address_tainted)?;
                    }
                }
            }
        }
        // DC GZVA completes its tag block before the data-zero phase. This
        // ordering is observable to memory callbacks, including failing ones.
        for flat in deferred_zeros {
            self.aarch64_zero_tag_granule_live(live, &flat, address_tainted)?;
        }
        if name == "ldgm" {
            let dst = Self::operand_live(live, 0)?;
            let expression =
                self.expression_live(live, &result, &dst, "Load allocation-tag block")?;
            expression.set_tainted(self.state_mut()?.taint.set_taint(&dst, result_tainted));
        }
        Ok(())
    }

    fn aarch64_zero_tag_granule_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        flat: &NodeHandle,
        tainted: bool,
    ) -> Result<(), String> {
        let concrete = flat.evaluate().iter_u64_digits().next().unwrap_or(0);
        let mut access = MemoryAccess::new(concrete, 16)?;
        *access.displacement_mut() = Immediate::new(concrete, 8)?;
        access.set_lea(Some(flat));
        let data = self.mte_constant(0, 128)?;
        let expression =
            self.create_memory_expression_live(live, &data, &access, "Zero data granule".into())?;
        expression.set_tainted(
            self.state_mut()?
                .taint
                .set_taint(&OperandWrapper::from_memory(&access), tainted),
        );
        Ok(())
    }
}
