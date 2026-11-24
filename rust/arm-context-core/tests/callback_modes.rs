//! Shared mode controls preserve Context state and committed callback failure prefixes.

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, CallbackKind};
use ferriton_ast_foundation_core::{AstContext, MemoryAccess};
use ferriton_modes_core::Mode;
use std::{cell::Cell, rc::Rc};

const ARCHES: [Architecture; 2] = [Architecture::Arm32, Architecture::Aarch64];

#[test]
fn unconfigured_controls_share_existing_ast_modes_and_clear_the_default() {
    let mut owner = ArmContext::new();
    let retained = owner.ast_context();
    assert!(owner.is_mode_enabled(Mode::PcTrackingSymbolic));
    owner.clear_modes();
    owner.clear_modes();
    for mode in Mode::ALL {
        assert!(!owner.is_mode_enabled(mode));
        owner.set_mode(mode, true);
        owner.set_mode(mode, true);
        assert!(retained.borrow().mode_enabled(mode));
        owner.set_mode(mode, false);
        assert!(!retained.borrow().mode_enabled(mode));
    }
    assert_eq!(owner.architecture(), None);
    assert!(Rc::ptr_eq(&retained, &owner.ast_context()));
}

#[test]
fn clear_preserves_seed_owners_ids_taint_physical_state_and_ast_context() -> Result<(), String> {
    for arch in ARCHES {
        let mut owner = ArmContext::new();
        owner.set_architecture(arch);
        let register = owner.register(if arch == Architecture::Arm32 {
            "r0"
        } else {
            "x0"
        })?;
        let mut memory = MemoryAccess::new(4096, 1)?;
        owner.write_register(&register, &19u32.into(), false)?;
        owner.write_byte(4096, 48, false)?;
        drop(owner.symbolize_register(&register, "register".into())?);
        drop(owner.symbolize_memory(&mut memory, "memory".into())?);
        owner.set_register_taint(&register, true)?;
        owner.set_memory_taint(&memory, true)?;
        let retained = owner.ast_context();
        let register_owner = owner
            .symbolic_register(&register)?
            .ok_or("Missing seed register")?;
        let memory_owner = owner
            .symbolic_registry()?
            .symbolic_memory()
            .get(&4096)
            .cloned()
            .ok_or("Missing seed byte")?;
        let before = owner.symbolic_registry()?.next_expression_id();
        let variables = owner
            .symbolic_registry_mut()?
            .variables()
            .into_keys()
            .collect::<Vec<_>>();
        owner.on_register_read(CallbackId(0), |_, _| Err("unexpected register read".into()));
        owner.on_memory_read(CallbackId(0), |_, _| Err("unexpected memory read".into()));
        owner.on_register_write(CallbackId(0), |_, _, _| {
            Err("unexpected register write".into())
        });
        owner.on_memory_write(CallbackId(0), |_, _, _| {
            Err("unexpected memory write".into())
        });
        owner.on_symbolic_simplification(CallbackId(0), |_, _| Err("unexpected allocation".into()));
        for mode in Mode::ALL {
            owner.set_mode(mode, true);
        }
        owner.clear_modes();
        owner.clear_modes();
        assert!(Mode::ALL.iter().all(|mode| !owner.is_mode_enabled(*mode)));
        assert!(Rc::ptr_eq(&retained, &owner.ast_context()));
        assert_eq!(owner.symbolic_registry()?.next_expression_id(), before);
        assert_eq!(
            owner
                .symbolic_registry_mut()?
                .variables()
                .into_keys()
                .collect::<Vec<_>>(),
            variables
        );
        assert!(
            owner
                .symbolic_register(&register)?
                .ok_or("Missing register")?
                .root()?
                .ptr_eq(&register_owner.root()?)
        );
        assert!(
            owner
                .symbolic_registry()?
                .symbolic_memory()
                .get(&4096)
                .ok_or("Missing byte")?
                .root()?
                .ptr_eq(&memory_owner.root()?)
        );
        assert_eq!(owner.read_register(&register, false)?, 19u32.into());
        assert_eq!(owner.read_byte(4096, false)?, 48);
        assert!(owner.taint_engine()?.is_register_tainted(&register));
        assert!(owner.taint_engine()?.is_memory_range_tainted(4096, 1));
    }
    Ok(())
}

#[test]
fn later_callbacks_observe_scoped_mode_changes_through_the_retained_ast() -> Result<(), String> {
    for arch in ARCHES {
        let mut owner = ArmContext::new();
        owner.set_architecture(arch);
        owner.write_byte(4096, 48, false)?;
        let retained = owner.ast_context();
        owner.on_memory_read(CallbackId(0), move |scoped, _| {
            scoped.clear_modes();
            scoped.set_mode(Mode::AstOptimizations, true);
            assert!(Rc::ptr_eq(&retained, &scoped.ast_context()));
            assert!(retained.borrow().mode_enabled(Mode::AstOptimizations));
            Ok(())
        });
        let visits = Rc::new(Cell::new(0));
        let observed = visits.clone();
        owner.on_memory_read(CallbackId(1), move |scoped, _| {
            assert!(scoped.is_mode_enabled(Mode::AstOptimizations));
            assert!(!scoped.is_mode_enabled(Mode::PcTrackingSymbolic));
            observed.set(observed.get() + 1);
            Ok(())
        });
        assert_eq!(owner.read_byte(4096, true)?, 48);
        assert_eq!(visits.get(), 1);
    }
    Ok(())
}

#[test]
fn concrete_failure_keeps_mode_edits_and_suppression_on_retry() -> Result<(), String> {
    for arch in ARCHES {
        let mut owner = ArmContext::new();
        owner.set_architecture(arch);
        let register = owner.register(if arch == Architecture::Arm32 {
            "r0"
        } else {
            "x0"
        })?;
        owner.write_register(&register, &19u32.into(), false)?;
        let calls = Rc::new(Cell::new(0));
        let visits = calls.clone();
        owner.on_register_read(CallbackId(0), move |scoped, _| {
            visits.set(visits.get() + 1);
            scoped.clear_modes();
            scoped.set_mode(Mode::AlignedMemory, true);
            Err("after mode change".into())
        });
        owner.on_register_read(CallbackId(1), |_, _| Err("must remain suppressed".into()));
        assert_eq!(
            owner.read_register(&register, true),
            Err("after mode change".into())
        );
        assert_eq!(owner.read_register(&register, true)?, 19u32.into());
        assert_eq!(calls.get(), 1);
        for mode in Mode::ALL {
            assert_eq!(owner.is_mode_enabled(mode), mode == Mode::AlignedMemory);
        }
    }
    Ok(())
}

#[test]
fn unconfigured_symbolic_failure_commits_modes_and_retries_callbacks() -> Result<(), String> {
    let mut owner = ArmContext::new();
    let retained = owner.ast_context();
    let root = AstContext::bitvector(&retained, 7u32.into(), 8)?;
    let calls = Rc::new(Cell::new(0));
    let visits = calls.clone();
    owner.on_symbolic_simplification(CallbackId(0), move |scoped, node| {
        visits.set(visits.get() + 1);
        if visits.get() == 1 {
            scoped.clear_modes();
            scoped.set_mode(Mode::ConstantFolding, true);
            return Err("after symbolic mode change".into());
        }
        assert!(scoped.is_mode_enabled(Mode::ConstantFolding));
        scoped.clear_modes();
        Ok(node.cloned())
    });
    assert!(
        matches!(owner.process_ast_callbacks(CallbackKind::SymbolicSimplification, Some(&root)), Err(error) if error == "after symbolic mode change")
    );
    assert!(owner.is_mode_enabled(Mode::ConstantFolding));
    let returned = owner
        .process_ast_callbacks(CallbackKind::SymbolicSimplification, Some(&root))?
        .ok_or("Missing returned node")?;
    assert!(returned.ptr_eq(&root));
    assert_eq!(root.evaluate(), 7u32.into());
    assert_eq!(calls.get(), 2);
    assert!(Mode::ALL.iter().all(|mode| !owner.is_mode_enabled(*mode)));
    assert_eq!(owner.architecture(), None);
    assert!(Rc::ptr_eq(&retained, &owner.ast_context()));
    Ok(())
}
