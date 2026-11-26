//! External read events, local callback ownership and lazy ARM input hydration.

use ferriton_architecture_values_core::Register;
use ferriton_arm_context_core::{
    Architecture, ArmContext, CallbackId, CallbackKind, ExecutionFault,
};
use ferriton_ast_foundation_core::{AstContext, Instruction, MemoryAccess};
use num_bigint::BigUint;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

const POLYMORPHISM: &str =
    "Callbacks::processCallbacks(): Invalid kind of callback for this C++ polymorphism.";

fn targets() -> impl Iterator<Item = (ArmContext, bool, bool)> {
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
        (owner, arch == Architecture::Aarch64, thumb)
    })
}

#[test]
fn global_callback_guard_precedes_kind_checks_without_an_architecture() -> Result<(), String> {
    let mut owner = ArmContext::new();
    let mut memory = MemoryAccess::default();
    let register = Register::default();
    let kinds = [
        CallbackKind::MemoryRead,
        CallbackKind::RegisterRead,
        CallbackKind::MemoryWrite,
        CallbackKind::RegisterWrite,
        CallbackKind::SymbolicSimplification,
    ];
    for kind in kinds {
        owner.process_memory_callbacks(kind, &mut memory)?;
        owner.process_register_callbacks(kind, &register)?;
    }
    owner.on_memory_write(CallbackId(1), |_, _, _| Ok(()));
    for kind in kinds {
        let memory_result = owner.process_memory_callbacks(kind, &mut memory);
        let register_result = owner.process_register_callbacks(kind, &register);
        assert_eq!(
            memory_result,
            if kind == CallbackKind::MemoryRead {
                Ok(())
            } else {
                Err(POLYMORPHISM.into())
            }
        );
        assert_eq!(
            register_result,
            if kind == CallbackKind::RegisterRead {
                Ok(())
            } else {
                Err(POLYMORPHISM.into())
            }
        );
    }
    owner.clear_callbacks();
    owner.process_memory_callbacks(CallbackKind::RegisterWrite, &mut memory)?;
    owner.process_register_callbacks(CallbackKind::MemoryWrite, &register)?;
    Ok(())
}

#[test]
fn unconfigured_invalid_operands_dispatch_and_scoped_reentry_obeys_kind_suppression()
-> Result<(), String> {
    let mut owner = ArmContext::new();
    let events = Rc::new(RefCell::new(Vec::new()));
    let seen = events.clone();
    owner.on_memory_read_mut(CallbackId(1), move |scope, memory| {
        seen.borrow_mut().push("memory");
        scope.process_memory_callbacks(CallbackKind::MemoryRead, memory)?;
        assert_eq!(
            scope.process_memory_callbacks(CallbackKind::MemoryWrite, memory),
            Err(POLYMORPHISM.into())
        );
        scope.process_register_callbacks(CallbackKind::RegisterRead, &Register::default())
    });
    let seen = events.clone();
    owner.on_register_read(CallbackId(2), move |scope, register| {
        seen.borrow_mut().push("register");
        scope.process_register_callbacks(CallbackKind::RegisterRead, register)?;
        scope.process_memory_callbacks(CallbackKind::MemoryRead, &mut MemoryAccess::default())
    });
    owner.process_memory_callbacks(CallbackKind::MemoryRead, &mut MemoryAccess::default())?;
    assert_eq!(*events.borrow(), ["memory", "register"]);
    events.borrow_mut().clear();
    owner.process_register_callbacks(CallbackKind::RegisterRead, &Register::default())?;
    assert_eq!(*events.borrow(), ["register", "memory"]);
    Ok(())
}

#[test]
fn dispatch_performs_no_physical_access_or_symbolic_concretization() -> Result<(), String> {
    for (mut owner, aarch64, _) in targets() {
        let register = owner.register(if aarch64 { "x0" } else { "r0" })?;
        let mut memory = MemoryAccess::new(0x1000, 1)?;
        owner.write_register(&register, &37u32.into(), false)?;
        owner.write_byte(0x1000, 5, false)?;
        let _register_variable = owner.symbolize_register(&register, "register".into())?;
        let _memory_variable = owner.symbolize_memory(&mut memory, "memory".into())?;
        let register_expression = owner
            .symbolic_register(&register)?
            .ok_or("register expression")?;
        let memory_expression = owner
            .symbolic_memory_byte(0x1000)?
            .ok_or("memory expression")?;
        let called = Rc::new(Cell::new(0));
        let seen = called.clone();
        owner.on_register_read(CallbackId(1), move |_, _| {
            seen.set(seen.get() + 1);
            Ok(())
        });
        let seen = called.clone();
        owner.on_memory_read(CallbackId(2), move |_, _| {
            seen.set(seen.get() + 1);
            Ok(())
        });
        owner.process_register_callbacks(CallbackKind::RegisterRead, &register)?;
        owner.process_memory_callbacks(CallbackKind::MemoryRead, &mut memory)?;
        // Invalid physical operands still carry valid external callback events.
        owner.process_register_callbacks(CallbackKind::RegisterRead, &Register::default())?;
        owner.process_memory_callbacks(CallbackKind::MemoryRead, &mut MemoryAccess::default())?;
        assert_eq!(called.get(), 4);
        assert_eq!(owner.read_register(&register, false)?, 37u32.into());
        assert_eq!(owner.read_byte(0x1000, false)?, 5);
        assert!(
            register_expression.ptr_eq(
                &owner
                    .symbolic_register(&register)?
                    .ok_or("register expression")?
            )
        );
        assert!(
            memory_expression.ptr_eq(
                &owner
                    .symbolic_memory_byte(0x1000)?
                    .ok_or("memory expression")?
            )
        );
        assert_eq!(owner.concrete_memory()?.len(), 1);
    }
    Ok(())
}

#[test]
fn memory_events_refresh_lea_between_hooks_without_reading_memory() -> Result<(), String> {
    for (mut owner, aarch64, _) in targets() {
        let base = owner.register(if aarch64 { "x0" } else { "r0" })?;
        owner.write_register(&base, &256u32.into(), false)?;
        let mut memory = MemoryAccess::new(0, 1)?;
        *memory.base_mut() = base.clone();
        owner.init_lea_ast(&mut memory, true)?;
        let retained = memory.lea().ok_or("initial LEA")?;
        let addresses = Rc::new(RefCell::new(Vec::new()));
        for hook in 0..2u32 {
            let seen = addresses.clone();
            let base = base.clone();
            owner.on_memory_read_mut(CallbackId(u64::from(hook)), move |scope, memory| {
                seen.borrow_mut().push(memory.address());
                scope.process_memory_callbacks(CallbackKind::MemoryRead, memory)?;
                scope.write_register(&base, &(512 + hook * 256).into(), false)
            });
        }
        owner.process_memory_callbacks(CallbackKind::MemoryRead, &mut memory)?;
        assert_eq!(*addresses.borrow(), [256, 512]);
        assert_eq!(memory.address(), 768);
        assert_eq!(
            memory.lea().ok_or("refreshed LEA")?.evaluate(),
            768u32.into()
        );
        assert_eq!(retained.evaluate(), 256u32.into());
        assert!(owner.concrete_memory()?.is_empty());
    }
    Ok(())
}

#[test]
fn callback_failures_remain_suppressed_after_clear_and_re_registration() -> Result<(), String> {
    let mut owner = ArmContext::new();
    let called = Rc::new(Cell::new(0));
    let seen = called.clone();
    owner.on_memory_read(CallbackId(1), move |_, _| {
        seen.set(seen.get() + 1);
        Err("memory event failed".into())
    });
    let seen = called.clone();
    owner.on_register_read(CallbackId(2), move |_, _| {
        seen.set(seen.get() + 1);
        Err("register event failed".into())
    });
    let mut memory = MemoryAccess::default();
    let register = Register::default();
    assert_eq!(
        owner.process_memory_callbacks(CallbackKind::MemoryRead, &mut memory),
        Err("memory event failed".into())
    );
    assert_eq!(
        owner.process_register_callbacks(CallbackKind::RegisterRead, &register),
        Err("register event failed".into())
    );
    owner.process_memory_callbacks(CallbackKind::MemoryRead, &mut memory)?;
    owner.process_register_callbacks(CallbackKind::RegisterRead, &register)?;
    owner.clear_callbacks();
    let seen = called.clone();
    owner.on_memory_read(CallbackId(3), move |_, _| {
        seen.set(seen.get() + 100);
        Ok(())
    });
    let seen = called.clone();
    owner.on_register_read(CallbackId(4), move |_, _| {
        seen.set(seen.get() + 100);
        Ok(())
    });
    owner.process_memory_callbacks(CallbackKind::MemoryRead, &mut memory)?;
    owner.process_register_callbacks(CallbackKind::RegisterRead, &register)?;
    assert_eq!(called.get(), 2);
    assert_eq!(
        owner.process_register_callbacks(CallbackKind::MemoryRead, &register),
        Err(POLYMORPHISM.into())
    );
    Ok(())
}

#[test]
fn post_callback_lea_failure_commits_edits_then_suppresses_future_memory_events()
-> Result<(), String> {
    let mut owner = ArmContext::new();
    let sentinel = AstContext::bitvector(&owner.ast_context(), 9u32.into(), 8)?;
    let mut memory = MemoryAccess::new(0x1000, 1)?;
    memory.set_lea(Some(&sentinel));
    let calls = Rc::new(Cell::new(0));
    let seen = calls.clone();
    owner.on_memory_read_mut(CallbackId(1), move |_, memory| {
        seen.set(seen.get() + 1);
        memory.set_address(0x2000);
        Ok(())
    });
    assert_eq!(
        owner.process_memory_callbacks(CallbackKind::MemoryRead, &mut memory),
        Err("Context::checkSymbolic(): Symbolic engine is undefined, you should define an architecture first.".into())
    );
    assert_eq!(memory.address(), 0x2000);
    assert!(sentinel.ptr_eq(&memory.lea().ok_or("retained LEA")?));
    owner.process_memory_callbacks(CallbackKind::MemoryRead, &mut memory)?;
    assert_eq!(calls.get(), 1);
    Ok(())
}

#[test]
fn absent_memory_hooks_skip_lea_refresh_and_live_registration_edits_affect_traversal()
-> Result<(), String> {
    let mut owner = ArmContext::new();
    let sentinel = AstContext::bitvector(&owner.ast_context(), 9u32.into(), 8)?;
    let mut memory = MemoryAccess::new(0x1000, 1)?;
    memory.set_lea(Some(&sentinel));
    owner.process_memory_callbacks(CallbackKind::MemoryRead, &mut memory)?;
    owner.on_register_read(CallbackId(20), |_, _| Ok(()));
    owner.process_memory_callbacks(CallbackKind::MemoryRead, &mut memory)?;
    assert!(sentinel.ptr_eq(&memory.lea().ok_or("unrefreshed LEA")?));
    assert_eq!(memory.address(), 0x1000);
    memory.set_lea(None);

    let events = Rc::new(RefCell::new(Vec::new()));
    let changed = Cell::new(false);
    let seen = events.clone();
    owner.on_memory_read(CallbackId(1), move |scope, _| {
        seen.borrow_mut().push("first");
        if !changed.replace(true) {
            scope.remove_callback(CallbackKind::MemoryRead, CallbackId(2))?;
            let appended = seen.clone();
            scope.on_memory_read(CallbackId(3), move |_, _| {
                appended.borrow_mut().push("appended");
                Ok(())
            });
        }
        Ok(())
    });
    let seen = events.clone();
    owner.on_memory_read(CallbackId(2), move |_, _| {
        seen.borrow_mut().push("removed");
        Ok(())
    });
    owner.process_memory_callbacks(CallbackKind::MemoryRead, &mut memory)?;
    owner.process_memory_callbacks(CallbackKind::MemoryRead, &mut memory)?;
    assert_eq!(*events.borrow(), ["first", "appended", "first", "appended"]);
    Ok(())
}

#[test]
fn copied_cpu_uses_donor_hooks_while_explicit_and_scoped_events_stay_local() -> Result<(), String> {
    for (mut owner, aarch64, _) in targets() {
        let arch = owner.architecture().ok_or("architecture")?;
        let mut donor = ArmContext::new();
        donor.set_architecture(arch);
        let register = owner.register(if aarch64 { "x0" } else { "r0" })?;
        let events = Rc::new(RefCell::new(Vec::new()));
        let seen = events.clone();
        donor.on_register_read(CallbackId(1), move |_, _| {
            seen.borrow_mut().push("donor-register");
            Ok(())
        });
        let seen = events.clone();
        donor.on_memory_read(CallbackId(2), move |_, _| {
            seen.borrow_mut().push("donor-memory");
            Ok(())
        });
        let seen = events.clone();
        owner.on_register_read(CallbackId(1), move |_, _| {
            seen.borrow_mut().push("local-register");
            Ok(())
        });
        let seen = events.clone();
        let nested_register = register.clone();
        owner.on_memory_read(CallbackId(2), move |scope, _| {
            seen.borrow_mut().push("local-memory");
            scope.process_register_callbacks(CallbackKind::RegisterRead, &nested_register)
        });
        let donor = Rc::new(RefCell::new(donor));
        owner.set_concrete_state(&donor)?;
        owner.process_register_callbacks(CallbackKind::RegisterRead, &register)?;
        owner.process_memory_callbacks(CallbackKind::MemoryRead, &mut MemoryAccess::new(0, 1)?)?;
        owner.read_register(&register, true)?;
        owner.read_byte(0, true)?;
        assert_eq!(
            *events.borrow(),
            [
                "local-register",
                "local-memory",
                "local-register",
                "donor-register",
                "donor-memory"
            ]
        );
    }
    Ok(())
}

#[test]
fn local_memory_refresh_still_reads_registers_through_the_copied_cpu_owner() -> Result<(), String> {
    for (mut owner, aarch64, _) in targets() {
        let arch = owner.architecture().ok_or("architecture")?;
        let base = owner.register(if aarch64 { "x3" } else { "r3" })?;
        let mut donor = ArmContext::new();
        donor.set_architecture(arch);
        donor.write_register(&base, &0x2000u32.into(), false)?;
        let donor = Rc::new(RefCell::new(donor));
        owner.set_concrete_state(&donor)?;
        let mut memory = MemoryAccess::new(0, 1)?;
        *memory.base_mut() = base.clone();
        owner.init_lea_ast(&mut memory, true)?;

        let events = Rc::new(RefCell::new(Vec::new()));
        let seen = events.clone();
        donor
            .borrow_mut()
            .on_register_read(CallbackId(1), move |_, _| {
                seen.borrow_mut().push("donor-register");
                Ok(())
            });
        let seen = events.clone();
        owner.on_register_read(CallbackId(1), move |_, _| {
            seen.borrow_mut().push("local-register");
            Ok(())
        });
        let seen = events.clone();
        let updated_base = base.clone();
        owner.on_memory_read(CallbackId(2), move |scope, _| {
            seen.borrow_mut().push("local-memory");
            scope.write_register(&updated_base, &0x3000u32.into(), false)
        });
        owner.process_memory_callbacks(CallbackKind::MemoryRead, &mut memory)?;
        assert_eq!(*events.borrow(), ["local-memory", "donor-register"]);
        assert_eq!(memory.address(), 0x3000);
        assert_eq!(
            donor.borrow_mut().read_register(&base, false)?,
            0x2000u32.into()
        );
    }
    Ok(())
}

#[test]
fn external_events_hydrate_complete_arm_callers_against_integer_models() -> Result<(), String> {
    for (mut owner, aarch64, thumb) in targets() {
        let input = owner.register(if aarch64 { "x0" } else { "r0" })?;
        let result = owner.register(if aarch64 { "x2" } else { "r2" })?;
        let base = owner.register(if aarch64 { "x3" } else { "r3" })?;
        let size = if aarch64 { 8 } else { 4 };
        owner.write_register(&base, &0x1000u32.into(), false)?;
        let mut memory = MemoryAccess::new(0x1000, size)?;
        let register_loaded = Rc::new(Cell::new(false));
        let loaded = register_loaded.clone();
        let input_id = input.get_id();
        owner.on_register_read(CallbackId(1), move |scope, register| {
            if register.get_id() == input_id && !loaded.replace(true) {
                scope.write_register(register, &37u32.into(), false)?;
            }
            Ok(())
        });
        let memory_loaded = Rc::new(Cell::new(false));
        let loaded = memory_loaded.clone();
        owner.on_memory_read(CallbackId(2), move |scope, memory| {
            if memory.address() == 0x1000 && !loaded.replace(true) {
                scope.write_memory(memory, &5u32.into(), false)?;
            }
            Ok(())
        });
        assert!(!owner.is_memory_defined(&memory)?);
        owner.process_register_callbacks(CallbackKind::RegisterRead, &input)?;
        owner.process_memory_callbacks(CallbackKind::MemoryRead, &mut memory)?;
        assert!(register_loaded.get());
        assert!(memory_loaded.get());
        let instructions: [u32; 3] = if aarch64 {
            [0xf9400061, 0x8b010002, 0xf9000462]
        } else if thumb {
            [0x6819, 0x1842, 0x605a]
        } else {
            [0xe5931000, 0xe0802001, 0xe5832004]
        };
        let width = if thumb { 2 } else { 4 };
        for (index, code) in instructions.into_iter().enumerate() {
            let bytes = code.to_le_bytes();
            let instruction = Rc::new(RefCell::new(Instruction::at(
                0x4000 + (index * width) as u64,
                &bytes[..width],
            )?));
            assert_eq!(owner.processing(&instruction)?, ExecutionFault::NoFault);
        }
        assert_eq!(
            owner.read_register(&result, false)?,
            BigUint::from(37u32 + 5)
        );
        assert_eq!(
            owner.read_memory(&MemoryAccess::new(0x1000 + u64::from(size), size)?, false)?,
            BigUint::from(37u32 + 5)
        );
    }
    Ok(())
}
