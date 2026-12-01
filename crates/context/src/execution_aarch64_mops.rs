//! Option A MOPS transfers with explicit count/direction paths and symbolic bytes.

use super::*;

#[derive(Clone, Copy, Eq, PartialEq)]
enum Stage {
    Prologue,
    Main,
    Epilogue,
}

struct Spec {
    copy: bool,
    forward_only: bool,
    tags: bool,
    stage: Stage,
}

fn spec(kind: u32) -> Option<Spec> {
    let name = ferriton_aarch64_core::aarch64_instructions()
        .iter()
        .find(|i| i.id == kind)?
        .mnemonic;
    let (copy, forward_only, tags, suffix) = if let Some(s) = name.strip_prefix("cpyf") {
        (true, true, false, s)
    } else if let Some(s) = name.strip_prefix("cpy") {
        (true, false, false, s)
    } else if let Some(s) = name.strip_prefix("setg") {
        (false, true, true, s)
    } else {
        (false, true, false, name.strip_prefix("set")?)
    };
    let stage = match suffix.as_bytes().first()? {
        b'p' => Stage::Prologue,
        b'm' => Stage::Main,
        b'e' => Stage::Epilogue,
        _ => return None,
    };
    suffix[1..]
        .bytes()
        .all(|c| b"rtwn".contains(&c))
        .then_some(Spec {
            copy,
            forward_only,
            tags,
            stage,
        })
}

/// Identify CPY/CPYF and SET/SETG stage variants, excluding the SVE CPY alias.
pub(super) fn supports(kind: u32) -> bool {
    spec(kind).is_some()
}

impl ArmContext {
    /// Validate the decoder's three scalar owners before mutating execution state.
    pub(super) fn validate_aarch64_mops_operands(
        &self,
        live: &mut LiveInstruction<'_>,
    ) -> Result<(), String> {
        let valid = live.edit(|i| {
            i.operands().len() == 3
                && i.operands().iter().all(|o| {
                    o.kind() == OperandType::Register
                        && o.bit_size() == 64
                        && o.register().get_name().starts_with('x')
                        && o.register().properties().get_vas_type() == 0
                        && o.register().properties().get_vector_index() == -1
                })
        })?;
        if valid { Ok(()) } else { Err(OPERANDS.into()) }
    }

    fn mops_path(&mut self, condition: &NodeHandle, comment: &str) -> Result<bool, String> {
        let selected = condition.evaluate() != BigUint::default();
        if condition.is_symbolized() {
            let path = if selected {
                condition.clone()
            } else {
                AstContext::lnot(&self.ast, condition)?
            };
            self.push_path_constraint(&path, comment.into())?;
        }
        Ok(selected)
    }

    fn mops_publish(
        &mut self,
        live: &mut LiveInstruction<'_>,
        register: &Register,
        node: &NodeHandle,
        tainted: bool,
    ) -> Result<(), String> {
        let expression = self.create_register_expression_live(
            live,
            node,
            register,
            "MOPS parameter update".into(),
        )?;
        expression.set_tainted(self.set_register_taint(register, tainted)?);
        Ok(())
    }

    /// Execute Option A with zero prologue/epilogue bytes and all work in the main stage.
    pub(super) fn aarch64_mops_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        kind: u32,
    ) -> Result<(), String> {
        let spec = spec(kind).ok_or(OPERANDS)?;
        let tag_bit = if spec.tags {
            Some(self.aarch64_control_bits()?.tag_access)
        } else {
            None
        };
        let registers = (0..3)
            .map(|i| Self::operand_live(live, i).map(|o| o.register().clone()))
            .collect::<Result<Vec<_>, _>>()?;
        let count_index = if spec.copy { 2 } else { 1 };
        let source_index = if spec.copy { 1 } else { 2 };
        let (d, s, n) = (
            &registers[0],
            &registers[source_index],
            &registers[count_index],
        );
        if d.get_id() == s.get_id()
            || d.get_id() == n.get_id()
            || s.get_id() == n.get_id()
            || d.get_name() == "xzr"
            || n.get_name() == "xzr"
            || (spec.copy && s.get_name() == "xzr")
        {
            self.state_mut()?.aarch64_fault = ExecutionFault::UndefinedInstruction;
            return Ok(());
        }
        let dst = self.input_at(live, 0)?;
        let source = self.input_at(live, source_index)?;
        let raw_count = self.input_at(live, count_index)?;
        let dt = self.state()?.taint.is_register_tainted(d);
        let st = self.state()?.taint.is_register_tainted(s);
        let nt = self.state()?.taint.is_register_tainted(n);
        let zero = self.mte_constant(0, 64)?;
        let negative = AstContext::equal(
            &self.ast,
            &AstContext::extract(&self.ast, 63, 63, &raw_count)?,
            &self.mte_constant(1, 1)?,
        )?;
        let mut count = raw_count.clone();
        let max = if spec.tags {
            0x7fff_ffff_ffff_fff0
        } else if spec.forward_only {
            0x7fff_ffff_ffff_ffff
        } else {
            0x007f_ffff_ffff_ffff
        };
        let limit = self.mte_constant(max, 64)?;
        let mut backward = AstContext::equal(&self.ast, &zero, &self.mte_constant(1, 64)?)?;
        if spec.stage == Stage::Prologue {
            let oversized = AstContext::comparison(
                &self.ast,
                ferriton_ast_foundation_core::ComparisonOp::Ugt,
                &count,
                &limit,
            )?;
            count = AstContext::ite(&self.ast, &oversized, &limit, &count)?;
            if spec.copy && !spec.forward_only {
                let src_address = AstContext::zx(
                    &self.ast,
                    8,
                    &AstContext::extract(&self.ast, 55, 0, &source)?,
                )?;
                let dst_address =
                    AstContext::zx(&self.ast, 8, &AstContext::extract(&self.ast, 55, 0, &dst)?)?;
                let src_end = AstContext::binary(&self.ast, BinaryOp::Add, &src_address, &count)?;
                let below = AstContext::comparison(
                    &self.ast,
                    ferriton_ast_foundation_core::ComparisonOp::Ult,
                    &src_address,
                    &dst_address,
                )?;
                let overlap = AstContext::comparison(
                    &self.ast,
                    ferriton_ast_foundation_core::ComparisonOp::Ugt,
                    &src_end,
                    &dst_address,
                )?;
                backward = AstContext::land(&self.ast, &below, &overlap)?;
            }
        } else {
            let carry = self.input_live(
                live,
                &mut OperandWrapper::from_register(&self.register("c")?),
            )?;
            let option_a = AstContext::equal(&self.ast, &carry, &self.mte_constant(0, 1)?)?;
            let well_formed = if spec.stage == Stage::Epilogue {
                AstContext::equal(&self.ast, &raw_count, &zero)?
            } else if spec.forward_only {
                AstContext::comparison(
                    &self.ast,
                    ferriton_ast_foundation_core::ComparisonOp::Sle,
                    &raw_count,
                    &zero,
                )?
            } else {
                AstContext::equal(&self.ast, &zero, &zero)?
            };
            let negated = AstContext::unary(&self.ast, UnaryOp::Neg, &raw_count)?;
            count = AstContext::ite(&self.ast, &negative, &negated, &raw_count)?;
            let within_limit = AstContext::comparison(
                &self.ast,
                ferriton_ast_foundation_core::ComparisonOp::Ule,
                &count,
                &limit,
            )?;
            let valid = AstContext::land(
                &self.ast,
                &option_a,
                &AstContext::land(&self.ast, &well_formed, &within_limit)?,
            )?;
            if !self.mops_path(&valid, "MOPS Option A parameters")? {
                self.state_mut()?.aarch64_fault = ExecutionFault::MopsException;
                return Ok(());
            }
            if spec.copy && !spec.forward_only {
                backward = AstContext::lnot(&self.ast, &negative)?;
            }
        }
        if spec.tags {
            let count_aligned = AstContext::equal(
                &self.ast,
                &AstContext::extract(&self.ast, 3, 0, &count)?,
                &self.mte_constant(0, 4)?,
            )?;
            let dst_aligned = AstContext::equal(
                &self.ast,
                &AstContext::extract(&self.ast, 3, 0, &dst)?,
                &self.mte_constant(0, 4)?,
            )?;
            let empty = AstContext::equal(&self.ast, &count, &zero)?;
            let valid = AstContext::land(
                &self.ast,
                &count_aligned,
                &AstContext::lor(&self.ast, &empty, &dst_aligned)?,
            )?;
            if !self.mops_path(&valid, "MOPS tag alignment")? {
                self.state_mut()?.aarch64_fault = ExecutionFault::AlignmentFault;
                return Ok(());
            }
        }
        if spec.stage == Stage::Prologue {
            let forward = AstContext::lnot(&self.ast, &backward)?;
            let offset = AstContext::ite(&self.ast, &forward, &count, &zero)?;
            let next_d = AstContext::binary(&self.ast, BinaryOp::Add, &dst, &offset)?;
            let next_n = AstContext::ite(
                &self.ast,
                &forward,
                &AstContext::unary(&self.ast, UnaryOp::Neg, &count)?,
                &count,
            )?;
            let direction_tainted = spec.copy && !spec.forward_only && (dt | st);
            self.mops_publish(live, d, &next_d, dt | nt | direction_tainted)?;
            if spec.copy {
                let next_s = AstContext::binary(&self.ast, BinaryOp::Add, &source, &offset)?;
                self.mops_publish(live, s, &next_s, st | nt | direction_tainted)?;
            }
            self.mops_publish(live, n, &next_n, nt | direction_tainted)?;
            for flag in ["n", "z", "c", "v"] {
                let register = self.register(flag)?;
                self.mops_publish(live, &register, &self.mte_constant(0, 1)?, false)?;
            }
            return Ok(());
        }
        if spec.stage == Stage::Epilogue {
            return self.mops_publish(live, n, &zero, false);
        }
        let reverse = self.mops_path(&backward, "MOPS transfer direction")?;
        let length = count.evaluate().iter_u64_digits().next().unwrap_or(0);
        if count.is_symbolized() {
            let selected = AstContext::equal(&self.ast, &count, &self.mte_constant(length, 64)?)?;
            self.push_path_constraint(&selected, "MOPS transfer byte count".into())?;
        }
        let start_offset = if reverse {
            zero.clone()
        } else {
            raw_count.clone()
        };
        let start_d = AstContext::binary(&self.ast, BinaryOp::Add, &dst, &start_offset)?;
        let start_s = if spec.copy {
            Some(AstContext::binary(
                &self.ast,
                BinaryOp::Add,
                &source,
                &start_offset,
            )?)
        } else {
            None
        };
        let (tcr, tcr_tainted) = self.aarch64_memory_tcr(live)?;
        let control = if spec.tags {
            Some(self.input_live(
                live,
                &mut OperandWrapper::from_register(&self.register("sctlr_el1")?),
            )?)
        } else {
            None
        };
        let enabled = control
            .as_ref()
            .map(|c| {
                AstContext::equal(
                    &self.ast,
                    &AstContext::extract(
                        &self.ast,
                        tag_bit.ok_or(OPERANDS)?,
                        tag_bit.ok_or(OPERANDS)?,
                        c,
                    )?,
                    &self.mte_constant(1, 1)?,
                )
            })
            .transpose()?;
        let tag_control_tainted = spec.tags
            && self
                .state()?
                .taint
                .is_register_tainted(&self.register("sctlr_el1")?);
        let fill = AstContext::extract(&self.ast, 7, 0, &source)?;
        let mut completed = 0;
        let transferred = (|| -> Result<(), String> {
            for step in 0..length {
                let byte = if reverse { length - step - 1 } else { step };
                let logical_d = AstContext::binary(
                    &self.ast,
                    BinaryOp::Add,
                    &start_d,
                    &self.mte_constant(byte, 64)?,
                )?;
                let flat_d = self.mte_flat_address(&logical_d, &tcr)?;
                let mut destination =
                    MemoryAccess::new(flat_d.evaluate().iter_u64_digits().next().unwrap_or(0), 1)?;
                *destination.displacement_mut() = Immediate::new(destination.address(), 8)?;
                destination.set_lea(Some(&flat_d));
                let (value, tainted) = if let Some(start_s) = &start_s {
                    let logical_s = AstContext::binary(
                        &self.ast,
                        BinaryOp::Add,
                        start_s,
                        &self.mte_constant(byte, 64)?,
                    )?;
                    let flat_s = self.mte_flat_address(&logical_s, &tcr)?;
                    let mut access = MemoryAccess::new(
                        flat_s.evaluate().iter_u64_digits().next().unwrap_or(0),
                        1,
                    )?;
                    *access.displacement_mut() = Immediate::new(access.address(), 8)?;
                    access.set_lea(Some(&flat_s));
                    let tainted = st | tcr_tainted | nt | self.is_memory_tainted(&access)?;
                    let value = self.input_live(live, &mut OperandWrapper::from_memory(&access))?;
                    (value, tainted)
                } else {
                    (fill.clone(), st)
                };
                let tainted = tainted | dt | nt | tcr_tainted;
                let expression = self.create_memory_expression_live(
                    live,
                    &value,
                    &destination,
                    "MOPS byte transfer".into(),
                )?;
                expression.set_tainted(self.set_memory_taint(&destination, tainted)?);
                if spec.tags && byte % 16 == 15 {
                    let logical_tag = AstContext::binary(
                        &self.ast,
                        BinaryOp::Sub,
                        &logical_d,
                        &self.mte_constant(15, 64)?,
                    )?;
                    let tag_address = self.mte_flat_address(&logical_tag, &tcr)?;
                    let tag = AstContext::extract(&self.ast, 59, 56, &logical_tag)?;
                    self.mte_store_tag_live(
                        live,
                        &tag_address,
                        &tag,
                        enabled.as_ref().ok_or(OPERANDS)?,
                        dt | nt | tcr_tainted | tag_control_tainted,
                    )?;
                }
                if !spec.tags || byte % 16 == 15 {
                    completed = step + 1;
                }
            }
            Ok(())
        })();
        if let Err(error) = transferred {
            if error == crate::aarch64_memory_faults::DATA_ABORT_UNWIND {
                if spec.tags {
                    // SETG attempts the allocation tag even when its data phase
                    // aborts. A partially written granule does not advance Xn.
                    let logical = AstContext::binary(
                        &self.ast,
                        BinaryOp::Add,
                        &start_d,
                        &self.mte_constant(completed, 64)?,
                    )?;
                    let address = self.mte_flat_address(&logical, &tcr)?;
                    let tag = AstContext::extract(&self.ast, 59, 56, &logical)?;
                    self.mte_store_tag_live(
                        live,
                        &address,
                        &tag,
                        enabled.as_ref().ok_or(OPERANDS)?,
                        dt | nt | tcr_tainted | tag_control_tainted,
                    )?;
                }
                let remaining = AstContext::binary(
                    &self.ast,
                    if reverse {
                        BinaryOp::Sub
                    } else {
                        BinaryOp::Add
                    },
                    &raw_count,
                    &self.mte_constant(completed, 64)?,
                )?;
                self.mops_publish(
                    live,
                    n,
                    &remaining,
                    nt | dt | (spec.copy && st) | tcr_tainted,
                )?;
            }
            return Err(error);
        }
        self.mops_publish(live, n, &zero, false)
    }
}
