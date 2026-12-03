//! Stable storage identities for encoded AArch64 system registers absent from the named catalog.

const BASE: u32 = 2048;

/// Return whether `id` belongs to the reserved encoded-register storage range.
pub(super) fn is_raw(id: u32) -> bool {
    (BASE..BASE + 32768).contains(&id)
}

/// Resolve an op0=2/3 encoding to its named identity or a stable raw identity.
/// Return `None` outside the 16-bit system-register namespace.
pub(super) fn register_id(encoding: u32) -> Option<u32> {
    if !(0x8000..=0xffff).contains(&encoding) {
        return None;
    }
    let named = if encoding == 0xda12 {
        crate::SVCR_REGISTER_ID
    } else {
        crate::generated::capstone_register_id(encoding)
    };
    Some(if named == 0 {
        BASE + encoding - 0x8000
    } else {
        named
    })
}

/// Format a raw identity as `sN_N_cN_cN_N`; named and invalid IDs return `None`.
pub(super) fn raw_name(id: u32) -> Option<String> {
    if !is_raw(id) {
        return None;
    }
    let encoding = id - BASE + 0x8000;
    Some(format!(
        "s{}_{}_c{}_c{}_{}",
        encoding >> 14,
        (encoding >> 11) & 7,
        (encoding >> 7) & 15,
        (encoding >> 3) & 15,
        encoding & 7
    ))
}

/// Parse a raw spelling, normalizing known encodings to named identities.
/// Return `None` for malformed names or out-of-range encoding fields.
pub(super) fn raw_id(name: &str) -> Option<u32> {
    let mut fields = name.split('_');
    let op0: u32 = fields.next()?.strip_prefix('s')?.parse().ok()?;
    let op1: u32 = fields.next()?.parse().ok()?;
    let crn: u32 = fields.next()?.strip_prefix('c')?.parse().ok()?;
    let crm: u32 = fields.next()?.strip_prefix('c')?.parse().ok()?;
    let op2: u32 = fields.next()?.parse().ok()?;
    if !(2..=3).contains(&op0)
        || op1 > 7
        || crn > 15
        || crm > 15
        || op2 > 7
        || fields.next().is_some()
    {
        return None;
    }
    register_id((op0 << 14) | (op1 << 11) | (crn << 7) | (crm << 3) | op2)
}

/// Return the shared storage owner of PMU/AMU SET and CLR register views.
/// Non-aliases return their original ID; instruction-specific W1S/W1C applies at MSR.
pub(super) fn storage_parent(id: u32) -> u32 {
    match id {
        570 | 572 => 572, // AMCNTEN{CLR,SET}0_EL0
        571 | 573 => 573, // AMCNTEN{CLR,SET}1_EL0
        927 | 928 => 928, // PMCNTEN{CLR,SET}_EL0
        992 | 993 => 993, // PMINTEN{CLR,SET}_EL1
        994 | 995 => 995, // PMOVS{CLR,SET}_EL0
        _ => id,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encoded_system_registers_have_stable_noncolliding_canonical_identities() {
        for encoding in 0x8000..=0xffff {
            let id = register_id(encoding).unwrap();
            assert!(crate::metadata::is_system_register(crate::RegisterId(id)));
            if let Some(name) = raw_name(id) {
                assert_eq!(raw_id(&name), Some(id));
            } else {
                assert!(id < BASE);
            }
        }
        assert_eq!(
            raw_id("s3_3_c0_c0_7"),
            Some(crate::generated::capstone_register_id(0xd807))
        );
        for name in [
            "s4_0_c0_c0_0",
            "s3_8_c0_c0_0",
            "s3_0_c16_c0_0",
            "s3_0_c0_c16_0",
            "s3_0_c0_c0_8",
            "s3_0_c0_c0_0_extra",
        ] {
            assert_eq!(raw_id(name), None, "{name}");
        }
        let cpu = crate::Aarch64Cpu::new();
        for name in ["x0", "w0", "v0", "z0", "p0", "ffr", "za"] {
            assert!(!crate::metadata::is_system_register(crate::RegisterId(
                cpu.register(name).unwrap().id()
            )));
        }
    }
}
