//! AFP scalar upper-element merging with symbolic FPCR.NEP and streaming controls.

use super::*;

impl ArmContext {
    /// Publish a scalar result with upper elements from its architectural merge source.
    pub(super) fn fp_publish_merging_live(
        &mut self,
        live: &mut LiveInstruction<'_>,
        dst: &OperandWrapper,
        value: &NodeHandle,
        source: &OperandWrapper,
        fpcr: &NodeHandle,
        tainted: bool,
    ) -> Result<(), String> {
        if value.bitvector_size() >= 128 {
            return self.fp_publish(live, dst, value, tainted);
        }
        let mut merge = AstContext::equal(
            &self.ast,
            &AstContext::extract(&self.ast, 2, 2, fpcr)?,
            &self.fp_constant(1, 1)?,
        )?;
        if !merge.is_symbolized() && merge.evaluate() == BigUint::default() {
            return self.fp_publish(live, dst, value, tainted);
        }
        // The current SME model has no FA64 enable state; streaming mode suppresses NEP.
        let svcr = self.register("svcr")?;
        let mode = self.input_live(live, &mut OperandWrapper::from_register(&svcr))?;
        merge = AstContext::land(
            &self.ast,
            &merge,
            &AstContext::equal(
                &self.ast,
                &AstContext::extract(&self.ast, 0, 0, &mode)?,
                &self.fp_constant(0, 1)?,
            )?,
        )?;
        if !merge.is_symbolized() && merge.evaluate() == BigUint::default() {
            return self.fp_publish(live, dst, value, tainted);
        }
        let parent = self.parent_register(source.register())?;
        let old = self.input_live(live, &mut OperandWrapper::from_register(&parent))?;
        let upper = AstContext::extract(&self.ast, 127, value.bitvector_size(), &old)?;
        let upper = AstContext::ite(
            &self.ast,
            &merge,
            &upper,
            &self.fp_constant(0, upper.bitvector_size())?,
        )?;
        let result = AstContext::concat(&self.ast, &upper, value)?;
        let tainted = tainted
            || self.state()?.taint.is_register_tainted(&parent)
            || self.state()?.taint.is_register_tainted(&svcr);
        self.fp_publish(live, dst, &result, tainted)
    }
}
