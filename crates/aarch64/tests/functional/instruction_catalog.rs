//! Check public instruction identities against the decoder's own name table.

use capstone::{prelude::*, InsnId};
use ferriton_aarch64_core::{
    aarch64_instruction_by_capstone_id, aarch64_instruction_by_name, aarch64_instructions,
};
use std::collections::HashSet;

#[test]
fn catalog_covers_every_vendored_capstone_instruction() {
    let decoder = Capstone::new()
        .arm64()
        .mode(arch::arm64::ArchMode::Arm)
        .build()
        .unwrap();
    let instructions = aarch64_instructions();
    assert_eq!(instructions.len(), 1288);
    let mut names = HashSet::new();
    let mut extended_ids = HashSet::new();
    for (index, entry) in instructions.iter().enumerate() {
        assert_eq!(entry.capstone_id, index as u32 + 1);
        assert_eq!(
            decoder.insn_name(InsnId(entry.capstone_id)).as_deref(),
            Some(entry.mnemonic)
        );
        assert!(names.insert(entry.mnemonic));
        assert_eq!(
            aarch64_instruction_by_capstone_id(entry.capstone_id),
            Some(entry)
        );
        assert_eq!(aarch64_instruction_by_name(entry.mnemonic), Some(entry));
        if entry.id >= 0x10000 {
            assert_eq!(entry.id, 0x10000 + entry.capstone_id);
            assert!(extended_ids.insert(entry.id));
        } else {
            assert!((1..492).contains(&entry.id));
        }
    }
    for invalid in [0, 1289, u32::MAX] {
        assert!(aarch64_instruction_by_capstone_id(invalid).is_none());
    }
    assert!(aarch64_instruction_by_name("INVALID").is_none());
    assert!(aarch64_instruction_by_name("LAST_ITEM").is_none());
    assert!(aarch64_instruction_by_name("not_an_instruction").is_none());
}
