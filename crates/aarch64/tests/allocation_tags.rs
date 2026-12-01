//! Allocation-tag granules remain independent across CPU snapshots and data writes.

use ferriton_aarch64_core::Aarch64Cpu;

#[test]
fn allocation_tags_share_granules_and_survive_snapshots_without_aliasing_data() {
    let mut cpu = Aarch64Cpu::new();
    assert_eq!(cpu.allocation_tag(0x1000), 0);
    cpu.set_allocation_tag(0x100f, 7).unwrap();
    cpu.set_concrete_memory_area_value(0x1000, &[0xaa; 32]);
    assert_eq!(cpu.allocation_tag(0x1000), 7);
    assert_eq!(cpu.allocation_tag(0x1010), 0);
    assert!(cpu.set_allocation_tag(0x1000, 16).is_err());
    assert_eq!(cpu.allocation_tag(0x1000), 7);
    let snapshot = cpu.concrete_snapshot();
    let cloned = cpu.clone();
    cpu.set_allocation_tag(0x1000, 12).unwrap();
    assert_eq!(snapshot.allocation_tag(0x100f), 7);
    assert_eq!(cloned.allocation_tag(0x100f), 7);
    cpu.assign_concrete_state(&snapshot);
    assert_eq!(cpu.allocation_tag(0x1000), 7);
    cpu.clear();
    assert!(cpu.allocation_tags().is_empty());
}
