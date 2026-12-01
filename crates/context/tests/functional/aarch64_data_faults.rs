//! Flat-memory synchronous aborts, symbolic range membership and restartable MOPS.

use ferriton_arm_context_core::{
    Aarch64MemoryFaultAccess as Access, Architecture, ArmContext, CallbackId, ExecutionFault,
};
use ferriton_ast_foundation_core::{AstContext, Instruction, MemoryAccess, OperandWrapper};
use num_bigint::BigUint;
use std::{cell::RefCell, rc::Rc};

fn context() -> ArmContext {
    let mut ctx = ArmContext::new();
    ctx.set_architecture(Architecture::Aarch64);
    ctx.set_aarch64_memory_model(ferriton_arm_context_core::Aarch64MemoryModel::El1);
    write(&mut ctx, "pc", 0x4000);
    ctx
}
fn write(ctx: &mut ArmContext, name: &str, value: u64) {
    ctx.write_register(&ctx.register(name).unwrap(), &value.into(), false)
        .unwrap();
}
fn read(ctx: &mut ArmContext, name: &str) -> BigUint {
    ctx.read_register(&ctx.register(name).unwrap(), false)
        .unwrap()
}
fn execute(ctx: &mut ArmContext, word: u32) -> ExecutionFault {
    let instruction = Rc::new(RefCell::new(
        Instruction::at(0x4000, &word.to_le_bytes()).unwrap(),
    ));
    ctx.processing(&instruction)
        .unwrap_or_else(|e| panic!("{word:08x}: {e}"))
}

#[test]
fn ordinary_loads_and_stores_fault_before_destination_or_writeback_and_debugger_access_bypasses_faults()
 {
    for (word, write_fault) in [(0xf8408420u32, false), (0xf8008420, true)] {
        let mut ctx = context();
        write(&mut ctx, "x0", 0x1234);
        write(&mut ctx, "x1", 0x1000);
        ctx.write_memory_area(0x1000, &[0xab; 16], false).unwrap();
        ctx.add_aarch64_memory_fault(
            0x1003,
            1,
            if write_fault {
                Access::Write
            } else {
                Access::Read
            },
        )
        .unwrap();
        let old = ctx
            .symbolize_register(&ctx.register("x0").unwrap(), "preserved".into())
            .unwrap();
        let old_root = ctx.register_ast(&ctx.register("x0").unwrap()).unwrap();
        assert_eq!(execute(&mut ctx, word), ExecutionFault::DataAbort);
        assert_eq!(read(&mut ctx, "pc"), 0x4000u32.into());
        assert_eq!(read(&mut ctx, "x1"), 0x1000u32.into());
        assert_eq!(ctx.read_memory_area(0x1000, 16, false).unwrap(), [0xab; 16]);
        assert_eq!(read(&mut ctx, "x0"), 0x1234u32.into());
        ctx.set_concrete_variable_value(&old, 0x5678u32.into())
            .unwrap();
        assert_eq!(old_root.evaluate(), 0x5678u32.into());
        let fault = ctx.aarch64_data_abort().unwrap().unwrap();
        assert_eq!(
            (fault.address, fault.size, fault.write),
            (0x1003, 8, write_fault)
        );
        ctx.write_memory(&MemoryAccess::new(0x1000, 8).unwrap(), &0u32.into(), false)
            .unwrap();
        assert_eq!(
            ctx.read_memory(&MemoryAccess::new(0x1000, 8).unwrap(), false)
                .unwrap(),
            0u32.into()
        );
        assert_eq!(execute(&mut ctx, 0xd503201f), ExecutionFault::NoFault);
        assert!(ctx.aarch64_data_abort().unwrap().is_none());
    }
}

#[test]
fn symbolic_fault_range_membership_is_an_explicit_path_and_handles_wrapping_addresses() {
    for (base, start, size, fault_at) in [
        (0x1000u64, 0x1007u64, 2u64, 0x1007u64),
        (u64::MAX - 3, 0, 4, 0),
        (u64::MAX - 3, u64::MAX - 1, 4, u64::MAX - 1),
    ] {
        let mut ctx = context();
        write(&mut ctx, "x1", base);
        let variable = ctx
            .symbolize_register(&ctx.register("x1").unwrap(), "fault-address".into())
            .unwrap();
        ctx.add_aarch64_memory_fault(start, size, Access::Read)
            .unwrap();
        assert_eq!(execute(&mut ctx, 0xf9400020), ExecutionFault::DataAbort);
        assert_eq!(ctx.aarch64_data_abort().unwrap().unwrap().address, fault_at);
        let path = ctx.path_predicate().unwrap();
        assert!(path.evaluate() != BigUint::default());
        ctx.set_concrete_variable_value(&variable, 0x2000u32.into())
            .unwrap();
        assert_eq!(path.evaluate(), BigUint::default());
    }
    let mut ctx = context();
    write(&mut ctx, "x1", 0x2000);
    let variable = ctx
        .symbolize_register(&ctx.register("x1").unwrap(), "valid-address".into())
        .unwrap();
    ctx.add_aarch64_memory_fault(0x1000, 8, Access::Read)
        .unwrap();
    assert_eq!(execute(&mut ctx, 0xf9400020), ExecutionFault::NoFault);
    let path = ctx.path_predicate().unwrap();
    ctx.set_concrete_variable_value(&variable, 0x1000u32.into())
        .unwrap();
    assert_eq!(path.evaluate(), BigUint::default());
}

#[test]
fn fault_responses_survive_engine_reinitialization_and_reset_clears_them() {
    let mut ctx = context();
    assert!(
        ctx.add_aarch64_memory_fault(0, 0, Access::ReadWrite)
            .is_err()
    );
    ctx.add_aarch64_memory_fault(0x1000, 8, Access::ReadWrite)
        .unwrap();
    ctx.remove_engines();
    ctx.init_engines().unwrap();
    write(&mut ctx, "x1", 0x1000);
    assert_eq!(execute(&mut ctx, 0xf9400020), ExecutionFault::DataAbort);
    ctx.reset();
    write(&mut ctx, "x1", 0x1000);
    assert_eq!(execute(&mut ctx, 0xf9400020), ExecutionFault::NoFault);
    ctx.set_architecture(Architecture::Arm32);
    assert!(
        ctx.add_aarch64_memory_fault(0x1000, 8, Access::Read)
            .is_err()
    );
}

#[test]
fn data_abort_checks_use_the_address_and_ranges_selected_by_read_callbacks() {
    for initially_faulting in [false, true] {
        let mut ctx = context();
        write(&mut ctx, "x0", 0x1234);
        write(&mut ctx, "x1", 0x1000);
        ctx.write_memory_area(0x2000, &[0x5a; 8], false).unwrap();
        ctx.add_aarch64_memory_fault(
            if initially_faulting { 0x1003 } else { 0x2003 },
            1,
            Access::Read,
        )
        .unwrap();
        let calls = Rc::new(RefCell::new(0));
        let seen = calls.clone();
        ctx.on_memory_read_mut(CallbackId(1), move |_, memory| {
            *seen.borrow_mut() += 1;
            memory.set_lea(None);
            memory.set_address(0x2000);
            Ok(())
        });
        assert_eq!(
            execute(&mut ctx, 0xf9400020),
            if initially_faulting {
                ExecutionFault::NoFault
            } else {
                ExecutionFault::DataAbort
            }
        );
        assert_eq!(*calls.borrow(), 1);
        if initially_faulting {
            assert_eq!(read(&mut ctx, "x0"), 0x5a5a5a5a5a5a5a5au64.into());
            assert!(ctx.aarch64_data_abort().unwrap().is_none());
        } else {
            assert_eq!(read(&mut ctx, "x0"), 0x1234u32.into());
            assert_eq!(ctx.aarch64_data_abort().unwrap().unwrap().address, 0x2003);
            assert_eq!(read(&mut ctx, "pc"), 0x4000u32.into());
        }
    }
    let mut ctx = context();
    write(&mut ctx, "x1", 0x1000);
    ctx.on_memory_read(CallbackId(2), |owner, memory| {
        owner.add_aarch64_memory_fault(memory.address(), 1, Access::Read)
    });
    assert_eq!(execute(&mut ctx, 0xf9400020), ExecutionFault::DataAbort);
    assert_eq!(ctx.aarch64_data_abort().unwrap().unwrap().address, 0x1000);
}

#[test]
fn explicit_analysis_stores_bypass_execution_abort_ranges_without_internal_unwind_errors() {
    let mut ctx = context();
    ctx.add_aarch64_memory_fault(0x1000, 8, Access::ReadWrite)
        .unwrap();
    let instruction = Rc::new(RefCell::new(Instruction::default()));
    let memory = MemoryAccess::new(0x1000, 8).unwrap();
    let value = AstContext::bitvector(&ctx.ast_context(), 0x12345678u32.into(), 64).unwrap();
    ctx.create_memory_expression(&instruction, &value, &memory, "analysis store".into())
        .unwrap();
    assert_eq!(
        ctx.read_memory(&memory, false).unwrap(),
        0x12345678u32.into()
    );
    ctx.create_expression(
        &instruction,
        &value,
        &OperandWrapper::from_memory(&memory),
        "analysis expression".into(),
    )
    .unwrap();
    assert!(ctx.aarch64_data_abort().unwrap().is_none());
    write(&mut ctx, "x1", 0x1000);
    assert_eq!(execute(&mut ctx, 0xf9400020), ExecutionFault::DataAbort);
}

#[test]
fn mops_copy_and_set_preserve_completed_byte_counts_and_resume_after_a_data_abort() {
    for (base, reverse, source_fault) in [
        (0x19010440u32, false, false),
        (0x19010440, false, true),
        (0x1d010440, true, false),
        (0x1d010440, true, true),
        (0x19c10440, false, false),
    ] {
        let mut ctx = context();
        let copying = base != 0x19c10440;
        let (dst, src) = if reverse {
            (0x1002, 0x1000)
        } else {
            (0x2000, 0x1000)
        };
        let data: Vec<_> = (0u8..32).collect();
        ctx.write_memory_area(0x1000, &data, false).unwrap();
        write(&mut ctx, "x0", dst);
        write(&mut ctx, "x1", if copying { src } else { 0x55 });
        write(&mut ctx, "x2", 8);
        assert_eq!(execute(&mut ctx, base), ExecutionFault::NoFault);
        let completed = 3;
        let fault_at = if source_fault { src } else { dst }
            + if reverse {
                8 - completed - 1
            } else {
                completed
            };
        ctx.add_aarch64_memory_fault(
            fault_at,
            1,
            if source_fault {
                Access::Read
            } else {
                Access::Write
            },
        )
        .unwrap();
        let main = if copying {
            base | (1 << 22)
        } else {
            base | (1 << 14)
        };
        assert_eq!(execute(&mut ctx, main), ExecutionFault::DataAbort);
        assert_eq!(
            read(&mut ctx, "x2"),
            if reverse { 5u64 } else { 0u64.wrapping_sub(5) }.into()
        );
        assert_eq!(read(&mut ctx, "pc"), 0x4004u32.into());
        assert_eq!(ctx.aarch64_data_abort().unwrap().unwrap().address, fault_at);
        ctx.clear_aarch64_memory_faults();
        assert_eq!(execute(&mut ctx, main), ExecutionFault::NoFault);
        assert_eq!(read(&mut ctx, "x2"), 0u32.into());
        assert_eq!(
            ctx.read_memory_area(dst, 8, false).unwrap(),
            if copying {
                data[..8].to_vec()
            } else {
                vec![0x55; 8]
            }
        );
    }
}

#[test]
fn setg_data_abort_still_attempts_the_tag_and_only_advances_complete_granules() {
    let mut ctx = context();
    write(&mut ctx, "tcr_el1", 1 << 37);
    write(&mut ctx, "sctlr_el1", 1 << 43);
    write(&mut ctx, "x0", 0x0900_0000_0000_1000);
    write(&mut ctx, "x1", 0x55);
    write(&mut ctx, "x2", 32);
    ctx.write_memory_area(0x1000, &[0xab; 32], false).unwrap();
    assert_eq!(execute(&mut ctx, 0x1dc10440), ExecutionFault::NoFault);
    ctx.add_aarch64_memory_fault(0x1015, 1, Access::Write)
        .unwrap();
    assert_eq!(execute(&mut ctx, 0x1dc14440), ExecutionFault::DataAbort);
    assert_eq!(read(&mut ctx, "x2"), 0u64.wrapping_sub(16).into());
    assert_eq!(ctx.read_memory_area(0x1000, 21, false).unwrap(), [0x55; 21]);
    assert_eq!(ctx.read_memory_area(0x1015, 11, false).unwrap(), [0xab; 11]);
    assert_eq!(ctx.allocation_tag(0x1000).unwrap(), 9);
    assert_eq!(ctx.allocation_tag(0x1010).unwrap(), 9);
    ctx.clear_aarch64_memory_faults();
    assert_eq!(execute(&mut ctx, 0x1dc14440), ExecutionFault::NoFault);
    assert_eq!(ctx.read_memory_area(0x1000, 32, false).unwrap(), [0x55; 32]);
    assert_eq!(read(&mut ctx, "x2"), 0u32.into());
}

#[test]
fn aborting_store_exclusive_consumes_the_monitor_without_publishing_a_success_status() {
    let mut ctx = context();
    write(&mut ctx, "x11", 0x1000);
    write(&mut ctx, "x1", 0x11223344);
    ctx.write_memory_area(0x1000, &[0xab; 8], false).unwrap();
    assert_eq!(execute(&mut ctx, 0xc85f7d62), ExecutionFault::NoFault);
    write(&mut ctx, "x0", 0xdeadbeef);
    ctx.add_aarch64_memory_fault(0x1000, 8, Access::Write)
        .unwrap();
    assert_eq!(execute(&mut ctx, 0xc8007d61), ExecutionFault::DataAbort);
    assert_eq!(read(&mut ctx, "x0"), 0xdeadbeefu32.into());
    assert_eq!(ctx.read_memory_area(0x1000, 8, false).unwrap(), [0xab; 8]);
    assert!(
        !ctx.is_memory_exclusive(&MemoryAccess::new(0x1000, 8).unwrap())
            .unwrap()
    );
    // Arm permits no abort if the monitor fails, even at an inaccessible address.
    assert_eq!(execute(&mut ctx, 0xc8007d61), ExecutionFault::NoFault);
    assert_eq!(read(&mut ctx, "x0"), 1u32.into());
    assert!(ctx.aarch64_data_abort().unwrap().is_none());
}
