//! Binding-free LEA segment coverage across the registry and owning/scoped Context.

use ferriton_architecture_values_core::{Register, RegisterId, RegisterSource};
use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId, CallbackKind};
use ferriton_ast_foundation_core::{AstContext, MemoryAccess, NodeHandle, print_node};
use num_bigint::BigUint;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

const ARCHES: [Architecture; 2] = [Architecture::Arm32, Architecture::Aarch64];

fn setup(arch: Architecture) -> Result<(ArmContext, MemoryAccess, [Register; 3]), String> {
    let mut owner = ArmContext::new();
    owner.set_architecture(arch);
    let names = if arch == Architecture::Arm32 {
        ["r0", "r1", "r2"]
    } else {
        ["x0", "x1", "x2"]
    };
    let registers = [
        owner.register(names[0])?,
        owner.register(names[1])?,
        owner.register(names[2])?,
    ];
    for (register, value) in registers.iter().zip([19u32, 3, 48]) {
        owner.write_register(register, &value.into(), false)?;
    }
    let mut memory = MemoryAccess::new(8192, 4)?;
    *memory.base_mut() = registers[0].clone();
    *memory.index_mut() = registers[1].clone();
    *memory.segment_mut() = registers[2].clone();
    memory.scale_mut().set_value(2, registers[0].get_size())?;
    memory
        .displacement_mut()
        .set_value(8, registers[0].get_size())?;
    Ok((owner, memory, registers))
}

fn lea(memory: &MemoryAccess) -> Result<NodeHandle, String> {
    memory.lea().ok_or_else(|| "Missing LEA".into())
}

#[test]
fn equal_width_segment_force_and_staged_reads() -> Result<(), String> {
    for arch in ARCHES {
        let (mut owner, mut memory, registers) = setup(arch)?;
        let visits = Rc::new(RefCell::new(Vec::new()));
        let events = visits.clone();
        owner.on_register_read(CallbackId(0), move |_, register| {
            events.borrow_mut().push(register.get_id());
            Ok(())
        });
        owner.init_lea_ast_engine(&mut memory, false)?;
        assert_eq!(memory.address(), 8192);
        assert_eq!(lea(&memory)?.evaluate(), 81u32.into());
        assert_eq!(
            &*visits.borrow(),
            &registers.iter().map(Register::get_id).collect::<Vec<_>>()
        );
        owner.init_lea_ast(&mut memory, false)?;
        assert_eq!(memory.address(), 81);
        let old = lea(&memory)?;
        memory.set_pc_relative(1024);
        visits.borrow_mut().clear();
        owner.init_lea_ast_engine(&mut memory, true)?;
        assert_eq!(memory.address(), 1086);
        assert!(!old.ptr_eq(&lea(&memory)?));
        assert_eq!(
            &*visits.borrow(),
            &[registers[1].get_id(), registers[2].get_id()]
        );
    }
    Ok(())
}

#[test]
fn signed_widening_wrapped_narrowing_and_low_address_bits() -> Result<(), String> {
    let (mut owner, mut memory, _) = setup(Architecture::Aarch64)?;
    *memory.base_mut() = owner.register("w0")?;
    *memory.index_mut() = owner.register("w1")?;
    owner.write_register(memory.base(), &BigUint::from(u32::MAX - 31), false)?;
    owner.init_lea_ast_engine(&mut memory, true)?;
    assert_eq!(lea(&memory)?.evaluate(), 30u32.into());
    assert!(print_node(&lea(&memory)?)?.contains("sign_extend 32"));

    *memory.base_mut() = owner.register("x0")?;
    *memory.index_mut() = owner.register("x1")?;
    *memory.segment_mut() = owner.register("w2")?;
    owner.write_register(memory.base(), &BigUint::from(u64::MAX - 31), false)?;
    owner.init_lea_ast_engine(&mut memory, true)?;
    assert_eq!(lea(&memory)?.bitvector_size(), 32);
    assert_eq!(lea(&memory)?.evaluate(), 30u32.into());
    assert!(print_node(&lea(&memory)?)?.contains("sign_extend 4294967264"));

    *memory.segment_mut() = owner.register("v2")?;
    owner.write_register(memory.segment(), &48u32.into(), false)?;
    owner.init_lea_ast_engine(&mut memory, true)?;
    assert_eq!(lea(&memory)?.bitvector_size(), 128);
    assert_eq!(memory.address(), 30);
    Ok(())
}

#[test]
fn invalid_and_foreign_segments_skip_reads() -> Result<(), String> {
    for arch in ARCHES {
        let (mut owner, mut memory, _) = setup(arch)?;
        let mut foreign = ArmContext::new();
        foreign.set_architecture(if arch == Architecture::Arm32 {
            Architecture::Aarch64
        } else {
            Architecture::Arm32
        });
        let other = foreign.register(if arch == Architecture::Arm32 {
            "x2"
        } else {
            "r2"
        })?;
        for segment in [Register::default(), other] {
            *memory.segment_mut() = segment;
            owner.init_lea_ast(&mut memory, true)?;
            assert_eq!(lea(&memory)?.evaluate(), 33u32.into());
        }
    }
    Ok(())
}

#[test]
fn segment_callback_commit_and_sticky_retry() -> Result<(), String> {
    for arch in ARCHES {
        let (mut owner, mut memory, registers) = setup(arch)?;
        let sentinel = AstContext::bitvector(&owner.ast_context(), 9u32.into(), 8)?;
        memory.set_lea(Some(&sentinel));
        let segment = registers[2].clone();
        let visits = Rc::new(Cell::new(0));
        let calls = visits.clone();
        owner.on_register_read(CallbackId(0), move |scope, register| {
            calls.set(calls.get() + 1);
            if register.get_id() == segment.get_id() {
                scope.write_register(&segment, &80u32.into(), false)?;
                return Err("segment failure".into());
            }
            Ok(())
        });
        assert_eq!(
            owner.init_lea_ast(&mut memory, true),
            Err("segment failure".into())
        );
        assert!(lea(&memory)?.ptr_eq(&sentinel));
        assert_eq!(memory.address(), 8192);
        assert_eq!(owner.read_register(&registers[2], false)?, 80u32.into());
        owner.init_lea_ast(&mut memory, true)?;
        assert_eq!(memory.address(), 113);
        assert_eq!(visits.get(), 3);
    }
    Ok(())
}

#[test]
fn automatic_refresh_reads_each_segment_and_keeps_failed_retry() -> Result<(), String> {
    for arch in ARCHES {
        let (mut owner, mut memory, registers) = setup(arch)?;
        owner.init_lea_ast(&mut memory, true)?;
        let segment = registers[2].clone();
        owner.on_memory_read(CallbackId(1), move |scope, _| {
            scope.write_register(&segment, &80u32.into(), false)
        });
        let segment = registers[2].clone();
        owner.on_memory_read(CallbackId(2), move |scope, _| {
            scope.write_register(&segment, &96u32.into(), false)
        });
        owner.read_memory_with_lea(&mut memory, true)?;
        assert_eq!(memory.address(), 129);

        let calls = Rc::new(Cell::new(0));
        let visits = calls.clone();
        let segment = registers[2].clone();
        owner.on_register_read(CallbackId(3), move |_, register| {
            visits.set(visits.get() + 1);
            if register.get_id() == segment.get_id() {
                return Err("refresh failure".into());
            }
            Ok(())
        });
        let old = lea(&memory)?;
        assert_eq!(
            owner.read_memory_with_lea(&mut memory, true),
            Err("refresh failure".into())
        );
        assert!(lea(&memory)?.ptr_eq(&old));
        owner.read_memory_with_lea(&mut memory, true)?;
        assert!(lea(&memory)?.ptr_eq(&old));
        assert_eq!(calls.get(), 3);
    }
    Ok(())
}

#[test]
fn decorated_width_error_retains_previous_operand() -> Result<(), String> {
    let (mut owner, mut memory, _) = setup(Architecture::Aarch64)?;
    owner.init_lea_ast(&mut memory, true)?;
    let old = lea(&memory)?;
    *memory.segment_mut() = owner.register("w2")?;
    memory.segment_mut().properties_mut().set_extend_type(3)?;
    memory
        .segment_mut()
        .properties_mut()
        .set_extended_size(64)?;
    assert_eq!(
        owner.init_lea_ast(&mut memory, true),
        Err("BvaddNode::init(): Must take two nodes of same size.".into())
    );
    assert!(lea(&memory)?.ptr_eq(&old));
    assert_eq!(memory.address(), 81);
    Ok(())
}

#[test]
fn all_subbyte_widths_skip_reads_and_publication() -> Result<(), String> {
    for arch in ARCHES {
        let (mut owner, mut memory, _) = setup(arch)?;
        let old = AstContext::bitvector(&owner.ast_context(), 9u32.into(), 8)?;
        memory.set_lea(Some(&old));
        owner.on_register_read(CallbackId(0), |_, _| Err("must not read".into()));
        for bits in 1..8 {
            memory.range_mut().set_bits(bits - 1, 0)?;
            owner.init_lea_ast(&mut memory, true)?;
            assert_eq!(memory.address(), 8192);
            assert!(lea(&memory)?.ptr_eq(&old));
        }
    }
    Ok(())
}

#[test]
fn retained_symbolic_segment_changes_value_without_address_refresh() -> Result<(), String> {
    for arch in ARCHES {
        let (mut owner, mut memory, registers) = setup(arch)?;
        let variable = owner.symbolize_register(&registers[2], "segment".into())?;
        let _anchor = AstContext::variable(&owner.ast_context(), variable.clone())?;
        owner.init_lea_ast(&mut memory, true)?;
        let old = lea(&memory)?;
        owner.set_concrete_register_variable(&variable, 97u32.into())?;
        assert_eq!(memory.address(), 81);
        assert_eq!(old.evaluate(), 130u32.into());
        assert!(old.is_symbolized());
        owner.write_register(&registers[2], &80u32.into(), false)?;
        owner.init_lea_ast(&mut memory, true)?;
        assert_eq!(memory.address(), 113);
        assert!(!lea(&memory)?.is_symbolized());
        assert_eq!(old.evaluate(), 130u32.into());
    }
    Ok(())
}

#[test]
fn scoped_initialization_uses_actual_segment_and_ignored_force() -> Result<(), String> {
    for arch in ARCHES {
        let (mut owner, memory, _) = setup(arch)?;
        let observed = Rc::new(RefCell::new(memory));
        let target = observed.clone();
        owner.on_symbolic_simplification(CallbackId(0), move |scope, node| {
            scope.init_lea_ast(&mut target.borrow_mut(), false)?;
            Ok(node.cloned())
        });
        let root = AstContext::bitvector(&owner.ast_context(), 7u32.into(), 8)?;
        owner.process_ast_callbacks(CallbackKind::SymbolicSimplification, Some(&root))?;
        assert_eq!(observed.borrow().address(), 81);
    }
    Ok(())
}

#[test]
fn callback_free_registry_uses_the_same_builder_and_cpu_validity() -> Result<(), String> {
    let (mut owner, mut memory, _) = setup(Architecture::Aarch64)?;
    let mut cpu = ferriton_aarch64_core::Aarch64Cpu::new();
    for (name, value) in [("x0", 19u32), ("x1", 3), ("x2", 48)] {
        let reg = cpu.register(name)?;
        ferriton_architecture_values_core::RegisterState::write_concrete_register_value(
            &mut cpu,
            RegisterId(reg.id()),
            &value.into(),
        )?;
    }
    owner
        .symbolic_registry_mut()?
        .init_lea_ast_with_force(&mut cpu, &mut memory, false)?;
    assert_eq!(memory.address(), 8192);
    assert_eq!(lea(&memory)?.evaluate(), 81u32.into());
    let foreign = ferriton_arm32_core::Arm32Cpu::new();
    *memory.segment_mut() = foreign.get_register(RegisterId(foreign.register("r2")?.id()))?;
    owner
        .symbolic_registry_mut()?
        .init_lea_ast(&mut cpu, &mut memory)?;
    assert_eq!(memory.address(), 33);
    Ok(())
}
