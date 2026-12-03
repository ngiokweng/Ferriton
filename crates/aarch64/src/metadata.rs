//! Instruction identities from the vendored Capstone AArch64 instruction catalog.

/// Identity of one Capstone instruction; aliases can share a Ferriton `id`.
///
/// Catalog membership describes recognition, not implemented execution semantics.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Aarch64Instruction {
    /// Ferriton identity, preserving existing IDs and using an extended range for new ones.
    pub id: u32,
    /// Raw instruction identity returned by the vendored Capstone decoder.
    pub capstone_id: u32,
    /// Lowercase mnemonic from Capstone's instruction name table.
    pub mnemonic: &'static str,
}

include!("instruction_catalog.rs");

/// Return every recognized instruction identity, ordered by its Capstone ID.
pub fn aarch64_instructions() -> &'static [Aarch64Instruction] {
    INSTRUCTIONS
}

/// Look up a raw Capstone instruction ID; invalid and ending sentinels return `None`.
pub fn aarch64_instruction_by_capstone_id(id: u32) -> Option<&'static Aarch64Instruction> {
    let index = id.checked_sub(1)? as usize;
    INSTRUCTIONS
        .get(index)
        .filter(|entry| entry.capstone_id == id)
}

/// Look up an ASCII mnemonic without regard to case, returning `None` for unknown names.
pub fn aarch64_instruction_by_name(name: &str) -> Option<&'static Aarch64Instruction> {
    INSTRUCTIONS
        .iter()
        .find(|entry| entry.mnemonic.eq_ignore_ascii_case(name))
}

/// Return whether `id` identifies AArch64 system state, including PSTATE flag views.
/// General-purpose, SIMD, SVE and ZA data registers return false.
pub fn is_system_register(id: ferriton_architecture_values_core::RegisterId) -> bool {
    crate::system_registers::is_raw(id.0)
        || id.0 == crate::SVCR_REGISTER_ID
        || crate::generated::REGISTER_ROWS
            .iter()
            .any(|row| row.0 == id.0 && (row.5 || matches!(row.1, "spsr" | "n" | "z" | "c" | "v")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated;

    #[test]
    fn every_catalog_entry_reaches_both_decoder_identity_lookups() {
        for entry in aarch64_instructions() {
            assert_ne!(entry.id, 0, "{}", entry.mnemonic);
            assert_eq!(generated::instruction_id(entry.capstone_id), entry.id);
            assert_eq!(generated::instruction_name_id(entry.mnemonic), entry.id);
            assert_eq!(
                generated::instruction_name_id(&entry.mnemonic.to_ascii_uppercase()),
                entry.id
            );
        }
        assert_eq!(generated::instruction_id(0), 0);
        assert_eq!(generated::instruction_id(1289), 0);
        assert_eq!(generated::instruction_id(u32::MAX), 0);
        assert_eq!(generated::instruction_name_id("not_an_instruction"), 0);
    }

    #[test]
    fn legacy_ids_and_flag_setting_aliases_remain_stable() {
        for (name, expected) in [
            ("ABS", 1),
            ("ADC", 2),
            ("ADCS", 2),
            ("ADD", 6),
            ("ADDS", 6),
            ("AND", 14),
            ("ANDS", 14),
            ("MOV", 50),
            ("MOVN", 207),
            ("MOVZ", 208),
            ("NOP", 458),
            ("CMP", 482),
            ("NEGS", 490),
            ("NGCS", 491),
        ] {
            assert_eq!(generated::instruction_name_id(name), expected, "{name}");
            assert_eq!(aarch64_instruction_by_name(name).unwrap().id, expected);
        }
        assert_eq!(generated::instruction_name_id("LAST_ITEM"), 492);
        let sve = aarch64_instruction_by_name("ptrue").unwrap();
        assert_eq!(sve.id, 0x10000 + sve.capstone_id);
        let sme = aarch64_instruction_by_name("smopa").unwrap();
        assert_eq!(sme.id, 0x10000 + sme.capstone_id);
    }
}
