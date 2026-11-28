//! Synthesis borrows the active shared allocator and owns a separate ephemeral solver.

use super::*;
pub use ferriton_synthesis_core::{SynthesisResult, Synthesizer};

impl ArmContext {
    /// Synthesize `node` with explicit constant/children/opaque flags, preserving native state effects.
    pub fn synthesize(
        &mut self,
        node: &NodeHandle,
        constant: bool,
        subexpr: bool,
        opaque: bool,
    ) -> Result<SynthesisResult, String> {
        let state = self.state.as_mut().ok_or(NO_SYMBOLIC)?;
        Synthesizer::new(&mut state.symbolic).synthesize_with(node, constant, subexpr, opaque)
    }
    /// Synthesize `node` with native default flags (constant/children enabled, opaque disabled).
    pub fn synthesize_default(&mut self, node: &NodeHandle) -> Result<SynthesisResult, String> {
        self.synthesize(node, true, true, false)
    }
}

impl CallbackContext<'_> {
    /// Forward synthesis of `node` through the same active owner and shared allocator.
    pub fn synthesize(
        &mut self,
        node: &NodeHandle,
        constant: bool,
        subexpr: bool,
        opaque: bool,
    ) -> Result<SynthesisResult, String> {
        self.owner.synthesize(node, constant, subexpr, opaque)
    }
    /// Forward synthesis using the owner's native default flags.
    pub fn synthesize_default(&mut self, node: &NodeHandle) -> Result<SynthesisResult, String> {
        self.owner.synthesize_default(node)
    }
}
