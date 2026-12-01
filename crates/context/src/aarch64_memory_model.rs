//! Select the memory environment independently of concrete register observations.

use super::*;

/// Memory semantics used by AArch64 execution; this does not emulate privilege checks or translation.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Aarch64MemoryModel {
    /// Application execution using SCTLR_EL1.E0E/SA0/ATA0/TCF0 and TCR_EL1.
    #[default]
    El0,
    /// Privileged execution using SCTLR_EL1.EE/SA/ATA/TCF and TCR_EL1.
    El1,
    /// Little-endian transfers at unchanged image addresses, without architectural control reads.
    /// Alignment and allocation-tag checks are outside this model; explicit MTE operations require
    /// an architectural model. Recorded replay must validate addresses and effects independently.
    Flat,
}

pub(crate) struct ControlBits {
    pub endian: u32,
    pub stack_alignment: u32,
    pub tag_access: u32,
    pub tag_fault: u32,
}

impl Aarch64MemoryModel {
    pub(crate) fn control_bits(self) -> Option<ControlBits> {
        match self {
            Self::El0 => Some(ControlBits {
                endian: 24,
                stack_alignment: 4,
                tag_access: 42,
                tag_fault: 38,
            }),
            Self::El1 => Some(ControlBits {
                endian: 25,
                stack_alignment: 3,
                tag_access: 43,
                tag_fault: 40,
            }),
            Self::Flat => None,
        }
    }
}

pub(crate) const UNSUPPORTED: &str = "AArch64 operation requires an EL0 or EL1 memory model.";

impl ArmContext {
    /// Return this context's memory execution model (EL0 by default).
    pub fn aarch64_memory_model(&self) -> Aarch64MemoryModel {
        self.aarch64_memory_model
    }

    /// Select `model` for subsequent AArch64 execution without changing concrete or symbolic state.
    /// Architecture replacement and concrete-state transplants retain it; `reset` restores EL0.
    /// Choose the model before building expressions whose assumptions must remain fixed.
    pub fn set_aarch64_memory_model(&mut self, model: Aarch64MemoryModel) {
        self.aarch64_memory_model = model;
    }

    pub(crate) fn aarch64_control_bits(&self) -> Result<ControlBits, String> {
        self.aarch64_memory_model
            .control_bits()
            .ok_or_else(|| UNSUPPORTED.into())
    }
}
