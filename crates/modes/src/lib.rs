//! Execution and symbolic engine modes.
#![forbid(unsafe_code)]

/// Declared Triton mode_e IDs. Undeclared native enum casts are outside this API.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Mode {
    AlignedMemory = 0,
    AstOptimizations = 1,
    ConcretizeUndefinedRegisters = 2,
    ConstantFolding = 3,
    MemoryArray = 4,
    OnlyOnSymbolized = 5,
    OnlyOnTainted = 6,
    PcTrackingSymbolic = 7,
    SymbolizeIndexRotation = 8,
    SymbolizeLoad = 9,
    SymbolizeStore = 10,
    TaintThroughPointers = 11,
}

impl Mode {
    pub const ALL: [Self; 12] = [
        Self::AlignedMemory,
        Self::AstOptimizations,
        Self::ConcretizeUndefinedRegisters,
        Self::ConstantFolding,
        Self::MemoryArray,
        Self::OnlyOnSymbolized,
        Self::OnlyOnTainted,
        Self::PcTrackingSymbolic,
        Self::SymbolizeIndexRotation,
        Self::SymbolizeLoad,
        Self::SymbolizeStore,
        Self::TaintThroughPointers,
    ];
}

/// Independent value semantics for the finite set of declared modes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Modes {
    enabled: u16,
}

impl Default for Modes {
    fn default() -> Self {
        Self {
            enabled: 1 << Mode::PcTrackingSymbolic as u8,
        }
    }
}

impl Modes {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn is_mode_enabled(&self, mode: Mode) -> bool {
        self.enabled & (1 << mode as u8) != 0
    }
    pub fn set_mode(&mut self, mode: Mode, flag: bool) {
        if flag {
            self.enabled |= 1 << mode as u8;
        } else {
            self.enabled &= !(1 << mode as u8);
        }
    }
    /// Clearing removes the constructor's PC tracking default as well.
    pub fn clear_modes(&mut self) {
        self.enabled = 0;
    }
}
