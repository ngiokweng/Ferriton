//! Binding-free LEA CPU-membership tests for registry and owning/scoped Context APIs.

use ferriton_architecture_values_core::{Immediate, MemoryState, Register, RegisterState};
use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, CallbackKind};
use ferriton_ast_foundation_core::{AstContext, MemoryAccess, NodeHandle, print_node};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

const ARCHES: [Architecture; 2] = [Architecture::Arm32, Architecture::Aarch64];

fn setup(arch: Architecture) -> Result<(ArmContext, MemoryAccess, [Register; 3]), String> {
    let mut owner = ArmContext::new();
    owner.set_architecture(arch);
    let mut foreign = ArmContext::new();
    foreign.set_architecture(if arch == Architecture::Arm32 {
        Architecture::Aarch64
    } else {
        Architecture::Arm32
    });
    let local = owner.register(if arch == Architecture::Arm32 {
        "r1"
    } else {
        "x1"
    })?;
    let other_base = foreign.register(if arch == Architecture::Arm32 {
        "x0"
    } else {
        "r0"
    })?;
    let other_index = foreign.register(if arch == Architecture::Arm32 {
        "x1"
    } else {
        "r1"
    })?;
    owner.write_register(&local, &3u32.into(), false)?;
    let mut memory = MemoryAccess::new(8192, 4)?;
    *memory.base_mut() = other_base.clone();
    *memory.index_mut() = local.clone();
    *memory.scale_mut() = Immediate::new(2, 1)?;
    *memory.displacement_mut() = Immediate::new(16, 1)?;
    Ok((owner, memory, [local, other_base, other_index]))
}

fn lea(memory: &MemoryAccess) -> Result<NodeHandle, String> {
    memory.lea().ok_or_else(|| "Missing LEA".into())
}

#[test]
fn foreign_and_absent_fields_skip_reads_and_preserve_force() -> Result<(), String> {
    for arch in ARCHES {
        let (mut owner, mut memory, [local, foreign_base, foreign_index]) = setup(arch)?;
        let visits = Rc::new(Cell::new(0));
        let calls = visits.clone();
        let expected = local.get_id();
        owner.on_register_read(CallbackId(0), move |_, register| {
            assert_eq!(
                register.get_id(),
                expected,
                "Foreign or absent field was read"
            );
            calls.set(calls.get() + 1);
            Ok(())
        });
        owner.init_lea_ast_engine(&mut memory, false)?;
        assert_eq!(memory.address(), 8192);
        assert_eq!(lea(&memory)?.evaluate(), 22u32.into());
        assert_eq!(visits.get(), 1);
        memory.set_address(0);
        owner.init_lea_ast_engine(&mut memory, false)?;
        assert_eq!(memory.address(), 22);
        *memory.base_mut() = local;
        *memory.index_mut() = foreign_index.clone();
        owner.init_lea_ast(&mut memory, false)?;
        assert_eq!(memory.address(), 19);
        for base in [foreign_base, Register::default()] {
            for index in [foreign_index.clone(), Register::default()] {
                *memory.base_mut() = base.clone();
                *memory.index_mut() = index;
                owner.init_lea_ast(&mut memory, false)?;
                assert_eq!(memory.address(), 16);
                assert_eq!(lea(&memory)?.bitvector_size(), 8);
            }
        }
        assert_eq!(visits.get(), 3);
    }
    Ok(())
}

#[test]
fn narrow_valid_field_controls_width_even_with_pc_relative_base() -> Result<(), String> {
    let (mut owner, mut memory, [_, _, foreign_index]) = setup(Architecture::Aarch64)?;
    let narrow = owner.register("w1")?;
    *memory.index_mut() = narrow.clone();
    memory.set_pc_relative(1024);
    owner.init_lea_ast(&mut memory, true)?;
    assert_eq!(lea(&memory)?.bitvector_size(), 32);
    assert_eq!(memory.address(), 1046);
    *memory.base_mut() = narrow;
    *memory.index_mut() = foreign_index;
    owner.on_register_read(CallbackId(0), |_, _| {
        Err("PC replacement must skip base read".into())
    });
    owner.init_lea_ast(&mut memory, true)?;
    assert_eq!(lea(&memory)?.bitvector_size(), 32);
    assert_eq!(memory.address(), 1040);
    Ok(())
}

#[test]
fn default_displacement_and_invalid_index_subtraction_retain_real_nodes() -> Result<(), String> {
    for arch in ARCHES {
        let (mut owner, mut memory, [_, _, foreign_index]) = setup(arch)?;
        *memory.base_mut() = Register::default();
        *memory.index_mut() = foreign_index;
        memory.index_mut().properties_mut().set_subtracted(true);
        *memory.displacement_mut() = Immediate::default();
        owner.on_register_read(CallbackId(0), |_, _| Err("must not read".into()));
        owner.init_lea_ast(&mut memory, true)?;
        assert_eq!(memory.address(), 0);
        assert_eq!(lea(&memory)?.bitvector_size(), 1);
        assert!(print_node(&lea(&memory)?)?.contains("bvsub"));
        let segment = owner.register(if arch == Architecture::Arm32 {
            "r2"
        } else {
            "x2"
        })?;
        owner.write_register(&segment, &48u32.into(), false)?;
        owner.clear_callbacks();
        *memory.segment_mut() = segment;
        *memory.displacement_mut() = Immediate::new(240, 1)?;
        owner.init_lea_ast(&mut memory, true)?;
        assert_eq!(memory.address(), 32);
        assert!(print_node(&lea(&memory)?)?.contains("sign_extend"));
    }
    Ok(())
}

#[test]
fn valid_read_failure_commits_mutation_and_stays_suppressed_on_retry() -> Result<(), String> {
    for arch in ARCHES {
        let (mut owner, mut memory, [local, _, _]) = setup(arch)?;
        let old = AstContext::bitvector(&owner.ast_context(), 9u32.into(), 8)?;
        memory.set_lea(Some(&old));
        let visits = Rc::new(Cell::new(0));
        let calls = visits.clone();
        owner.on_register_read(CallbackId(0), move |scope, register| {
            assert_eq!(register.get_id(), local.get_id());
            calls.set(calls.get() + 1);
            scope.write_register(&local, &7u32.into(), false)?;
            Err("valid read failed".into())
        });
        assert_eq!(
            owner.init_lea_ast(&mut memory, true),
            Err("valid read failed".into())
        );
        assert!(lea(&memory)?.ptr_eq(&old));
        assert_eq!(memory.address(), 8192);
        owner.init_lea_ast(&mut memory, true)?;
        assert_eq!(memory.address(), 30);
        assert_eq!(visits.get(), 1);
    }
    Ok(())
}

#[test]
fn automatic_refresh_preserves_each_hook_and_sticky_failed_retry() -> Result<(), String> {
    for arch in ARCHES {
        let (mut owner, mut memory, [local, _, _]) = setup(arch)?;
        owner.init_lea_ast(&mut memory, true)?;
        let events = Rc::new(RefCell::new(Vec::new()));
        for (id, value) in [(1, 5u32), (2, 7)] {
            let register = local.clone();
            let trace = events.clone();
            owner.on_memory_read(CallbackId(id), move |scope, _| {
                trace.borrow_mut().push(id);
                scope.write_register(&register, &value.into(), false)
            });
        }
        let trace = events.clone();
        owner.on_register_read(CallbackId(0), move |_, _| {
            trace.borrow_mut().push(3);
            Ok(())
        });
        owner.read_memory_with_lea(&mut memory, true)?;
        assert_eq!(&*events.borrow(), &[1, 3, 2, 3]);
        assert_eq!(memory.address(), 30);
        let old = lea(&memory)?;
        owner.on_register_read(CallbackId(4), move |scope, register| {
            scope.write_register(register, &9u32.into(), false)?;
            Err("refresh read failed".into())
        });
        assert_eq!(
            owner.read_memory_with_lea(&mut memory, true),
            Err("refresh read failed".into())
        );
        let count = events.borrow().len();
        owner.read_memory_with_lea(&mut memory, true)?;
        assert_eq!(events.borrow().len(), count);
        assert!(lea(&memory)?.ptr_eq(&old));
        assert_eq!(memory.address(), 30);
        assert_eq!(owner.read_register(&local, false)?, 9u32.into());
    }
    Ok(())
}

#[test]
fn symbolic_valid_index_retains_old_root_across_concretization() -> Result<(), String> {
    for arch in ARCHES {
        let (mut owner, mut memory, [local, _, _]) = setup(arch)?;
        let variable = owner.symbolize_register(&local, "index".into())?;
        let _anchor = AstContext::variable(&owner.ast_context(), variable.clone())?;
        owner.init_lea_ast(&mut memory, true)?;
        let old = lea(&memory)?;
        owner.set_concrete_register_variable(&variable, 5u32.into())?;
        assert_eq!(memory.address(), 22);
        assert_eq!(old.evaluate(), 26u32.into());
        assert!(old.is_symbolized());
        owner.write_register(&local, &7u32.into(), false)?;
        owner.init_lea_ast(&mut memory, true)?;
        assert_eq!(memory.address(), 30);
        assert!(!lea(&memory)?.is_symbolized());
        assert_eq!(old.evaluate(), 26u32.into());
    }
    Ok(())
}

#[test]
fn scoped_entry_and_subbyte_noops_use_the_same_validity_rules() -> Result<(), String> {
    for arch in ARCHES {
        let (mut owner, memory, _) = setup(arch)?;
        let target = Rc::new(RefCell::new(memory));
        let observed = target.clone();
        owner.on_symbolic_simplification(CallbackId(0), move |scope, node| {
            scope.init_lea_ast(&mut observed.borrow_mut(), false)?;
            Ok(node.cloned())
        });
        let root = AstContext::bitvector(&owner.ast_context(), 7u32.into(), 8)?;
        owner.process_ast_callbacks(CallbackKind::SymbolicSimplification, Some(&root))?;
        assert_eq!(target.borrow().address(), 22);
        let old = lea(&target.borrow())?;
        owner.on_register_read(CallbackId(1), |_, _| Err("subbyte read".into()));
        for bits in 1..8 {
            target.borrow_mut().range_mut().set_bits(bits - 1, 0)?;
            owner.process_ast_callbacks(CallbackKind::SymbolicSimplification, Some(&root))?;
            assert!(lea(&target.borrow())?.ptr_eq(&old));
            assert_eq!(target.borrow().address(), 22);
        }
    }
    Ok(())
}

fn check_registry(
    cpu: &mut (impl MemoryState + RegisterState),
    arch: Architecture,
) -> Result<(), String> {
    let (mut owner, mut memory, [local, _, foreign_index]) = setup(arch)?;
    cpu.write_concrete_register_value(local.get_id(), &3u32.into())?;
    owner
        .symbolic_registry_mut()?
        .init_lea_ast_with_force(cpu, &mut memory, false)?;
    assert_eq!(memory.address(), 8192);
    assert_eq!(lea(&memory)?.evaluate(), 22u32.into());
    *memory.base_mut() = local;
    *memory.index_mut() = foreign_index;
    owner
        .symbolic_registry_mut()?
        .init_lea_ast(cpu, &mut memory)?;
    assert_eq!(memory.address(), 19);
    Ok(())
}

#[test]
fn plain_registry_checks_both_cpu_targets_without_binding_dependencies() -> Result<(), String> {
    check_registry(
        &mut ferriton_arm32_core::Arm32Cpu::new(),
        Architecture::Arm32,
    )?;
    check_registry(
        &mut ferriton_aarch64_core::Aarch64Cpu::new(),
        Architecture::Aarch64,
    )
}

#[test]
fn valid_width_mismatch_keeps_previous_lea_after_foreign_field_skips() -> Result<(), String> {
    let (mut owner, mut memory, _) = setup(Architecture::Aarch64)?;
    owner.init_lea_ast(&mut memory, true)?;
    let old = lea(&memory)?;
    *memory.base_mut() = owner.register("w0")?;
    let original_address = memory.address();
    assert_eq!(
        owner.init_lea_ast(&mut memory, true),
        Err("BvmulNode::init(): Must take two nodes of same size.".into())
    );
    assert!(lea(&memory)?.ptr_eq(&old));
    assert_eq!(memory.address(), original_address);
    Ok(())
}
