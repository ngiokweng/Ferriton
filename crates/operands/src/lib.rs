//! ARM shift, extension and vector operand properties.

#![forbid(unsafe_code)]

/// Triton IDs, including zero (INVALID), are preserved by the setters.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ArmOperandProperties {
    shift_type: u32,
    shift_immediate: u32,
    shift_register: u32,
    extend_type: u32,
    extend_size: u32,
    vas_type: u32,
    vector_index: i32,
    subtracted: bool,
}

impl Default for ArmOperandProperties {
    fn default() -> Self {
        Self::new()
    }
}

impl ArmOperandProperties {
    pub const SHIFT_LAST_ITEM: u32 = 11;
    pub const EXTEND_LAST_ITEM: u32 = 9;
    pub const VAS_LAST_ITEM: u32 = 15;

    pub const fn new() -> Self {
        Self {
            shift_type: 0,
            shift_immediate: 0,
            shift_register: 0,
            extend_type: 0,
            extend_size: 0,
            vas_type: 0,
            vector_index: -1,
            subtracted: false,
        }
    }

    pub fn get_shift_type(&self) -> u32 {
        self.shift_type
    }

    pub fn get_shift_immediate(&self) -> u32 {
        self.shift_immediate
    }

    pub fn get_shift_register(&self) -> u32 {
        self.shift_register
    }

    pub fn get_extend_type(&self) -> u32 {
        self.extend_type
    }

    pub fn get_extend_size(&self) -> u32 {
        self.extend_size
    }

    pub fn get_vas_type(&self) -> u32 {
        self.vas_type
    }

    pub fn get_vas_name(&self) -> &'static str {
        const NAMES: [&str; 15] = [
            "invalid", "16B", "8B", "4B", "1B", "8H", "4H", "2H", "1H", "4S", "2S", "1S", "2D",
            "1D", "1Q",
        ];
        NAMES
            .get(self.vas_type as usize)
            .copied()
            .unwrap_or("invalid")
    }

    /// Size in bytes; the original returns 8 for 1Q, which is preserved here.
    pub fn get_vas_size(&self) -> u32 {
        match self.vas_type {
            1 | 5 | 9 | 12 => 16,
            2 | 6 | 10 | 13 | 14 => 8,
            3 | 7 | 11 => 4,
            8 => 2,
            4 => 1,
            _ => 0,
        }
    }

    pub fn get_vector_index(&self) -> i32 {
        self.vector_index
    }

    pub fn is_subtracted(&self) -> bool {
        self.subtracted
    }

    pub fn set_shift_type(&mut self, kind: u32) -> Result<(), String> {
        if kind >= Self::SHIFT_LAST_ITEM {
            return Err("ArmOperandProperties::setShiftType(): invalid type of shift.".into());
        }
        self.shift_type = kind;
        Ok(())
    }

    /// The original uint32 overload; register storage is unchanged.
    pub fn set_shift_immediate(&mut self, value: u32) {
        self.shift_immediate = value;
    }

    /// The original register_e overload; immediate storage is unchanged.
    pub fn set_shift_register(&mut self, register_id: u32) {
        self.shift_register = register_id;
    }

    pub fn set_extend_type(&mut self, kind: u32) -> Result<(), String> {
        if kind >= Self::EXTEND_LAST_ITEM {
            return Err("ArmOperandProperties::setExtendType(): invalid type of extend.".into());
        }
        self.extend_type = kind;
        Ok(())
    }

    /// Mutates extend_size before checking overflow and destination width, as in C++.
    /// Callers must inspect the retained state even when this returns an error.
    pub fn set_extended_size(&mut self, destination_bits: u32) -> Result<(), String> {
        let source_bits = match self.extend_type {
            1 | 5 => 8,
            2 | 6 => 16,
            3 | 7 => 32,
            4 | 8 => 64,
            _ => {
                return Err(
                    "ArmOperandProperties::setExtendedSize(): invalid type of extend".into(),
                );
            }
        };
        self.extend_size = destination_bits.wrapping_sub(source_bits);
        if self.extend_size > 64 {
            return Err("ArmOperandProperties::setExtendedSize(): invalid size of extension (integer overflow).".into());
        }
        if !matches!(destination_bits, 8 | 16 | 32 | 64) {
            return Err(
                "ArmOperandProperties::setExtendedSize(): size must be 8, 16, 32 or 64.".into(),
            );
        }
        Ok(())
    }

    pub fn set_vas_type(&mut self, kind: u32) -> Result<(), String> {
        if kind >= Self::VAS_LAST_ITEM {
            return Err("ArmOperandProperties::setVASType(): invalid type of VAS.".into());
        }
        self.vas_type = kind;
        Ok(())
    }

    pub fn set_vector_index(&mut self, index: i32) {
        self.vector_index = index;
    }

    pub fn set_subtracted(&mut self, value: bool) {
        self.subtracted = value;
    }
}
