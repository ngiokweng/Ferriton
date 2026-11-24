//! Match focused native concretization lifetimes through the binding-free Context API.

use ferriton_arm_context_core::{Architecture, ArmContext, CallbackId};
use ferriton_ast_foundation_core::{AstContext, MemoryAccess, NodeHandle, SymbolicRegistry};
use ferriton_modes_core::Mode;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

type Selectors = (u32, u32, u32, u32, u32);
type Trace = Rc<RefCell<Vec<String>>>;

const NATIVE: &[(Selectors, &str)] =
    include!("../../memory-concretization-integration/lifetime/observations.inc");

fn record(rows: &Trace, label: &str, fields: &[String]) {
    rows.borrow_mut()
        .push(format!("[\"{label}\",{}]", fields.join(",")));
}

macro_rules! observe {
    ($rows:expr, $label:expr, $($value:expr),+ $(,)?) => {
        record($rows, $label, &[$($value.to_string()),+])
    };
}

fn state(registry: &SymbolicRegistry, seed: u64, old_array: u64) -> [bool; 4] {
    [
        registry.variable(0).is_ok(),
        registry.expression_exists(old_array),
        registry.symbolic_memory_byte(seed).is_some(),
        registry.symbolic_memory_byte(0x1000).is_some(),
    ]
}

fn state_row(rows: &Trace, label: &str, registry: &SymbolicRegistry, seed: u64, old_array: u64) {
    record(
        rows,
        label,
        &state(registry, seed, old_array).map(|value| value.to_string()),
    );
}

fn callback_count(root: &NodeHandle) -> usize {
    let mut pending = vec![root.clone()];
    let mut count = 0;
    while let Some(node) = pending.pop() {
        count += 1;
        pending.extend(
            node.children()
                .into_iter()
                .flatten()
                .filter(|child| child.bitvector_size() != 0),
        );
    }
    count
}

fn scenario((arch, mode, optimized, count, operation): Selectors) -> Result<Vec<String>, String> {
    let mut owner = ArmContext::new();
    owner.set_architecture(if arch == 0 {
        Architecture::Arm32
    } else {
        Architecture::Aarch64
    });
    let size = count + 1;
    let seed_address = if mode == 0 { 0x2000 } else { 0x1000 };
    owner.write_byte(0x1000, 2, false)?;
    owner.write_byte(0x1001, 7, false)?;
    owner.write_byte(seed_address, 2, false)?;
    owner.set_mode(Mode::MemoryArray, true);
    drop(owner.symbolize_memory(
        &mut MemoryAccess::new(seed_address, 1)?,
        "old source".into(),
    )?);
    let old_array = owner
        .symbolic_registry()?
        .symbolic_memory_byte(seed_address)
        .ok_or("Missing seeded byte owner")?
        .id();
    let ast = owner.ast_context();
    let width = if arch == 0 { 32 } else { 64 };
    let array = owner.new_expression_without_callbacks(
        &AstContext::array(&ast, width),
        "replacement array".into(),
    )?;
    let replacement = AstContext::store_node(
        &ast,
        &AstContext::reference(&ast, array)?,
        &AstContext::bitvector(&ast, 9u32.into(), width)?,
        &AstContext::bitvector(&ast, 3u32.into(), 8)?,
    )?;
    owner.set_mode(Mode::AstOptimizations, optimized != 0);
    let rows = Rc::new(RefCell::new(Vec::new()));
    state_row(
        &rows,
        "start",
        owner.symbolic_registry()?,
        seed_address,
        old_array,
    );
    let trace = rows.clone();
    owner.on_memory_read(CallbackId(0), move |scoped, memory| {
        let [variable, array, seed, first] =
            state(scoped.symbolic_registry()?, seed_address, old_array);
        observe!(
            &trace,
            "read",
            memory.address(),
            variable,
            array,
            seed,
            first
        );
        Ok(())
    });
    let trace = rows.clone();
    let allocations = Cell::new(0);
    let remaining = Cell::new(0);
    owner.on_symbolic_simplification(CallbackId(0), move |scoped, node| {
        let node = node.ok_or("Missing concretization callback root")?;
        let root = remaining.get() == 0;
        if root {
            allocations.set(allocations.get() + 1);
            remaining.set(callback_count(node) - 1);
        } else {
            remaining.set(remaining.get() - 1);
        }
        let [variable, array, seed, first] =
            state(scoped.symbolic_registry()?, seed_address, old_array);
        observe!(
            &trace,
            if root { "root" } else { "child" },
            allocations.get(),
            node.node_type() as u32,
            node.bitvector_size(),
            node.evaluate(),
            variable,
            array,
            seed,
            first
        );
        if root && allocations.get() == 1 && mode < 2 {
            if mode == 0 {
                scoped.symbolic_registry_mut()?.concretize_all_memory();
                state_row(
                    &trace,
                    "cleared",
                    scoped.symbolic_registry()?,
                    seed_address,
                    old_array,
                );
            }
            remaining.set(callback_count(&replacement) - 1);
            return Ok(Some(replacement.clone()));
        }
        Ok(Some(node.clone()))
    });
    if operation == 0 {
        owner.concretize_memory(&MemoryAccess::new(0x1000, size)?)?;
    } else {
        owner.write_memory_area(0x1000, if size == 1 { &[5] } else { &[5, 9] }, false)?;
    }
    state_row(
        &rows,
        "returned",
        owner.symbolic_registry()?,
        seed_address,
        old_array,
    );
    let array = owner
        .symbolic_registry()?
        .current_memory_array()
        .ok_or("Missing completed current array")?;
    observe!(
        &rows,
        "array",
        array.id(),
        owner.symbolic_registry()?.next_expression_id(),
        array.root()?.node_type() as u32,
        array.origin_memory().address(),
        array.origin_memory().size()
    );
    for offset in 0..size {
        let at = 0x1000 + u64::from(offset);
        let value = AstContext::select(
            &ast,
            &AstContext::reference(&ast, array.clone())?,
            at.into(),
        )?;
        observe!(
            &rows,
            "byte",
            offset,
            owner.read_byte(at, false)?,
            value.evaluate(),
            owner
                .symbolic_registry()?
                .symbolic_memory_byte(at)
                .is_some()
        );
    }
    let result = rows.borrow().clone();
    Ok(result)
}

#[test]
fn captured_store_and_erased_byte_owners_match_every_frozen_native_row() -> Result<(), String> {
    let mut row_count = 0;
    for &(selectors, native) in NATIVE {
        let rows = scenario(selectors)?;
        row_count += rows.len();
        assert_eq!(format!("[{}]", rows.join(",")), native, "{selectors:?}");
    }
    assert_eq!(NATIVE.len(), 48);
    assert_eq!(row_count, 520);
    Ok(())
}
