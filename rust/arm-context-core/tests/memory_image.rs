//! Sparse range consumers, retained analysis state and executable image replacement.

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, ExecutionFault};
use ferriton_ast_foundation_core::MemoryAccess;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

fn contexts() -> impl Iterator<Item = ArmContext> {
    [
        (Architecture::Aarch64, false),
        (Architecture::Arm32, false),
        (Architecture::Arm32, true),
    ]
    .into_iter()
    .map(|(arch, thumb)| {
        let mut owner = ArmContext::new();
        owner.set_architecture(arch);
        owner.set_thumb(thumb);
        owner
    })
}

#[test]
fn unconfigured_empty_ranges_still_require_an_architecture() {
    let mut owner = ArmContext::new();
    let error = "Context::checkArchitecture(): You must define an architecture.";
    assert_eq!(owner.is_memory_area_defined(0, 0), Err(error.into()));
    assert_eq!(owner.clear_memory_area(u64::MAX, 0), Err(error.into()));
}

#[test]
fn zero_bytes_holes_and_long_wrapping_ranges_keep_native_membership() {
    for mut owner in contexts() {
        for base in [0, 0x4000, u64::MAX - 2] {
            let image = vec![0; 129];
            owner.write_memory_area(base, &image, false).unwrap();
            assert!(owner.is_memory_area_defined(base, 129).unwrap());
            assert!(owner.is_memory_area_defined(base, 0).unwrap());
            assert!(!owner.is_memory_area_defined(base, 130).unwrap());
            owner.clear_memory_area(base.wrapping_add(1), 127).unwrap();
            assert_eq!(owner.read_byte(base, false), Ok(0));
            assert!(owner.is_memory_area_defined(base, 1).unwrap());
            assert!(
                !owner
                    .is_memory_area_defined(base.wrapping_add(1), 1)
                    .unwrap()
            );
            assert!(
                owner
                    .is_memory_area_defined(base.wrapping_add(128), 1)
                    .unwrap()
            );
            assert!(!owner.is_memory_area_defined(base, 129).unwrap());
            owner.clear_memory_area(base, 129).unwrap();
            assert!(owner.concrete_memory().unwrap().is_empty());
        }
    }
}

#[test]
fn invalidating_physical_bytes_preserves_symbolic_taint_and_exclusive_state() {
    for mut owner in contexts() {
        let mut memory = MemoryAccess::new(0x4000, 1).unwrap();
        owner.write_byte(0x4000, 37, false).unwrap();
        let variable = owner.symbolize_memory(&mut memory, "image".into()).unwrap();
        let expression = owner.symbolic_memory_byte(0x4000).unwrap().unwrap();
        owner.set_memory_taint(&memory, true).unwrap();
        owner.set_memory_exclusive_tag(&memory, true).unwrap();
        owner.clear_memory_area(0x4000, 129).unwrap();
        assert!(!owner.is_memory_area_defined(0x4000, 1).unwrap());
        assert!(expression.ptr_eq(&owner.symbolic_memory_byte(0x4000).unwrap().unwrap()));
        assert_eq!(
            owner.symbolic_memory_value(&mut memory).unwrap(),
            37u32.into()
        );
        assert_eq!(
            owner.concrete_variable_value(&variable).unwrap(),
            37u32.into()
        );
        assert!(owner.is_memory_tainted(&memory).unwrap());
        assert!(owner.is_memory_exclusive(&memory).unwrap());
    }
}

#[test]
fn scoped_range_management_does_not_invoke_memory_callbacks() {
    for mut owner in contexts() {
        owner.write_memory_area(0x4000, &[0; 96], false).unwrap();
        let called = Rc::new(Cell::new(0));
        let count = called.clone();
        owner.on_memory_write(CallbackId(1), move |_, _, _| {
            count.set(count.get() + 1);
            Ok(())
        });
        let count = called.clone();
        owner.on_memory_read(CallbackId(2), move |_, _| {
            count.set(count.get() + 1);
            Ok(())
        });
        owner.on_register_read(CallbackId(3), |scope, _| {
            assert!(scope.is_memory_area_defined(0x4000, 96)?);
            scope.clear_memory_area(0x4001, 95)?;
            assert!(!scope.is_memory_area_defined(0x4000, 96)?);
            assert!(scope.is_memory_area_defined(0x4000, 1)?);
            Ok(())
        });
        let reg = owner
            .register(if owner.architecture() == Some(Architecture::Aarch64) {
                "x7"
            } else {
                "r7"
            })
            .unwrap();
        owner.read_register(&reg, true).unwrap();
        assert_eq!(called.get(), 0);
    }
}

#[test]
fn detached_cpu_can_invalidate_images_without_symbolic_engines() {
    for mut owner in contexts() {
        owner.write_memory_area(0x4000, &[0; 96], false).unwrap();
        owner.remove_engines();
        assert!(owner.is_memory_area_defined(0x4000, 96).unwrap());
        owner.clear_memory_area(0x4000, 96).unwrap();
        assert!(owner.concrete_memory().unwrap().is_empty());
        assert!(owner.is_memory_area_defined(0x4000, 0).unwrap());
    }
}

#[test]
fn reloading_a_patched_image_changes_executable_output_on_every_target() {
    for (mut owner, code1, code2) in contexts()
        .zip([
            (
                0x91001401u32.to_le_bytes().to_vec(),
                0x91001801u32.to_le_bytes().to_vec(),
            ),
            (
                0xe2801005u32.to_le_bytes().to_vec(),
                0xe2801006u32.to_le_bytes().to_vec(),
            ),
            (
                0x1d41u16.to_le_bytes().to_vec(),
                0x1d81u16.to_le_bytes().to_vec(),
            ),
        ])
        .map(|(owner, (a, b))| (owner, a, b))
    {
        let aarch64 = owner.architecture() == Some(Architecture::Aarch64);
        let source = owner.register(if aarch64 { "x0" } else { "r0" }).unwrap();
        let result = owner.register(if aarch64 { "x1" } else { "r1" }).unwrap();
        owner.write_register(&source, &37u32.into(), false).unwrap();
        for (pass, code) in [code1, code2].into_iter().enumerate() {
            let mut image = [0; 96];
            image[..code.len()].copy_from_slice(&code);
            owner.write_memory_area(0x4000, &image, false).unwrap();
            let decoded = owner.disassemble_memory(0x4000, 1).unwrap();
            assert_eq!(decoded.len(), 1);
            let instruction = Rc::new(RefCell::new(decoded.into_iter().next().unwrap()));
            assert_eq!(owner.processing(&instruction), Ok(ExecutionFault::NoFault));
            assert_eq!(
                owner.read_register(&result, false).unwrap(),
                (42u32 + pass as u32).into()
            );
            owner.clear_memory_area(0x4000, image.len()).unwrap();
            assert!(owner.disassemble_memory(0x4000, 1).unwrap().is_empty());
        }
    }
}
