//! Differential observer for the native ARM SymbolicEngine memory-area API.
#![forbid(unsafe_code)]

use ferriton_aarch64_core::Aarch64Cpu;
use ferriton_architecture_values_core::MemoryState;
use ferriton_arm32_core::Arm32Cpu;
use ferriton_ast_foundation_observer::{
    AstContext, MemoryAccess, NodeHandle, RegistryCopyObservation, SymbolicRegistry,
};
use ferriton_modes_core::Mode;
use num_bigint::BigUint;
use serde::{Serialize, Serializer, ser::SerializeMap};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
enum Fixture {
    Read,
    Symbolize,
    Resymbolize,
    Sparse,
    ByteFlags,
    AccessFlags,
    Empty,
    Transition,
}

impl Fixture {
    fn parse(name: &str, size: usize) -> Option<Self> {
        Some(match name {
            "read" => Self::Read,
            "symbolize" => Self::Symbolize,
            "resymbolize" => Self::Resymbolize,
            "sparse" if size == 5 => Self::Sparse,
            "concretize-byte-flags" if size == 3 => Self::ByteFlags,
            "concretize-access-flags" if size == 2 => Self::AccessFlags,
            "empty" if size == 0 => Self::Empty,
            "mode-transition" if size == 3 => Self::Transition,
            _ => return None,
        })
    }
}

// The native observer returns a JSON string whose object field order is observable.
struct Row(Vec<(&'static str, Value)>);

impl Row {
    fn new<const N: usize>(step: &'static str, fields: [(&'static str, Value); N]) -> Self {
        Self(
            std::iter::once(("step", json!(step)))
                .chain(fields)
                .collect(),
        )
    }

    fn action(step: &'static str, result: Result<(), String>) -> Self {
        Self::new(step, [("error", json!(result.err()))])
    }
}

impl Serialize for Row {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (key, value) in &self.0 {
            map.serialize_entry(key, value)?;
        }
        map.end()
    }
}

fn array_id(state: &RegistryCopyObservation) -> Option<u64> {
    state
        .array
        .as_ref()?
        .upgrade()
        .map(|expr| expr.borrow().id())
}

fn node(root: &NodeHandle) -> Value {
    json!([
        root.node_type() as u32,
        root.bitvector_size(),
        root.evaluate().to_str_radix(10),
        root.is_symbolized()
    ])
}

fn raw(engine: &SymbolicRegistry) -> Result<Vec<(&'static str, Value)>, String> {
    let state = engine.observe_copy();
    let bytes = state
        .bytes
        .iter()
        .map(|(address, weak)| {
            let expression = weak.upgrade().ok_or("Missing observed byte owner")?;
            let expression = expression.borrow();
            let root = expression.root()?;
            Ok(json!([
                address,
                expression.id(),
                root.node_type() as u32,
                root.bitvector_size(),
                root.evaluate().to_str_radix(10),
                root.is_symbolized(),
                expression.origin_memory().address(),
                expression.origin_memory().size(),
                expression.comment()
            ]))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let aligned = state
        .aligned
        .iter()
        .map(|(address, (size, weak))| {
            let expression = weak.upgrade().ok_or("Missing observed aligned owner")?;
            Ok(json!([address, size, expression.borrow().id()]))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let mut variables = Vec::new();
    for (id, weak) in &state.variables {
        if let Some(variable) = weak.upgrade() {
            let metadata = variable.borrow();
            variables.push(json!([
                id,
                metadata.get_origin(),
                metadata.get_size(),
                metadata.get_alias(),
                engine.concrete_variable_value(&variable)?.to_str_radix(10)
            ]));
        }
    }
    Ok(vec![
        ("next", json!(state.next)),
        (
            "expressions",
            json!(
                state
                    .expressions
                    .iter()
                    .map(|(id, weak)| (id, weak.strong_count() != 0))
                    .collect::<Vec<_>>()
            ),
        ),
        (
            "variables",
            json!(
                state
                    .variables
                    .iter()
                    .map(|(id, weak)| (id, weak.strong_count() != 0))
                    .collect::<Vec<_>>()
            ),
        ),
        ("bytes", json!(bytes)),
        ("aligned", json!(aligned)),
        ("array", json!(array_id(&state))),
        ("variable_metadata", json!(variables)),
    ])
}

fn state(
    step: &'static str,
    engine: &mut SymbolicRegistry,
    cpu: &impl MemoryState,
    base: u64,
    size: usize,
) -> Result<Row, String> {
    let mut row = Row::new(step, []);
    row.0.extend(raw(engine)?);
    row.0.extend([
        (
            "symbolized",
            json!(engine.is_memory_range_symbolized(base, size as u32)),
        ),
        (
            "zero_symbolized",
            json!(engine.is_memory_range_symbolized(base, 0)),
        ),
        (
            "before_symbolized",
            json!(engine.is_memory_range_symbolized(base.wrapping_sub(1), 1)),
        ),
        (
            "after_symbolized",
            json!(engine.is_memory_range_symbolized(base.wrapping_add(size as u64), 1)),
        ),
        ("concrete", json!(cpu.read_concrete_memory_area(base, size))),
    ]);
    let (values, error) = match engine.symbolic_memory_area_value(cpu, base, size) {
        Ok(values) => (values, None),
        Err(error) => (Vec::new(), Some(error)),
    };
    let after = engine.observe_copy();
    row.0.extend([
        ("values", json!(values)),
        ("read_error", json!(error)),
        ("after_read_next", json!(after.next)),
        ("array_after_read", json!(array_id(&after))),
    ]);
    Ok(row)
}

fn update(
    engine: &SymbolicRegistry,
    cpu: &mut impl MemoryState,
    first_id: usize,
    size: usize,
    value: usize,
) -> Result<(), String> {
    for i in 0..size {
        engine.set_concrete_memory_variable(
            cpu,
            &engine.variable(first_id + i)?,
            BigUint::from((value + i) & 255),
        )?;
    }
    Ok(())
}

fn flags(
    engine: &mut SymbolicRegistry,
    cpu: &impl MemoryState,
    base: u64,
    size: usize,
    access: bool,
    array: bool,
) -> Result<(), String> {
    if access {
        engine.concretize_memory_with_array(cpu, &MemoryAccess::new(base, 2)?, array)
    } else {
        for i in 0..size {
            engine.concretize_memory_byte_with_array(cpu, base.wrapping_add(i as u64), array)?;
        }
        Ok(())
    }
}

fn observe(
    mut cpu: impl MemoryState,
    mode: u8,
    fixture: Fixture,
    base: u64,
    size: usize,
) -> Result<String, String> {
    let modes = AstContext::default_modes();
    modes
        .borrow_mut()
        .set_mode(Mode::AlignedMemory, matches!(mode, 1 | 3));
    modes.borrow_mut().set_mode(Mode::MemoryArray, mode >= 2);
    if mode == 4 {
        for flag in [
            Mode::AstOptimizations,
            Mode::OnlyOnSymbolized,
            Mode::SymbolizeLoad,
        ] {
            modes.borrow_mut().set_mode(flag, true);
        }
    }
    let context = AstContext::shared(modes.clone());
    let mut engine = SymbolicRegistry::new(modes.clone(), context.clone());
    cpu.write_concrete_memory_value(base.wrapping_sub(1), 1, &BigUint::from(0xa5u8))?;
    let seed: Vec<_> = (0..size).map(|i| ((i * 37 + 17) & 255) as u8).collect();
    cpu.write_concrete_memory_area(base, &seed);
    cpu.write_concrete_memory_value(base.wrapping_add(size as u64), 1, &BigUint::from(0x5au8))?;
    let mut rows = Vec::new();
    match fixture {
        Fixture::Read => {
            rows.push(state("concrete_only", &mut engine, &cpu, base, size)?);
            rows.push(state("second_read", &mut engine, &cpu, base, size)?);
        }
        Fixture::Symbolize | Fixture::Resymbolize => {
            rows.push(Row::action(
                "symbolize",
                engine.symbolize_memory_area(&mut cpu, base, size),
            ));
            rows.push(state("symbolized", &mut engine, &cpu, base, size)?);
            let saved = if size != 0 {
                Some(engine.memory_ast(&cpu, &MemoryAccess::new(base, 1)?)?)
            } else {
                None
            };
            let mut old_reads = Vec::new();
            if matches!(fixture, Fixture::Resymbolize) {
                let old_variables = (0..size)
                    .map(|i| engine.variable(i))
                    .collect::<Result<Vec<_>, _>>()?;
                for i in 0..size {
                    old_reads.push(
                        engine.memory_ast(
                            &cpu,
                            &MemoryAccess::new(base.wrapping_add(i as u64), 1)?,
                        )?,
                    );
                }
                rows.push(Row::action(
                    "resymbolize",
                    engine.symbolize_memory_area(&mut cpu, base, size),
                ));
                rows.push(state("replaced", &mut engine, &cpu, base, size)?);
                let result = old_variables
                    .iter()
                    .enumerate()
                    .try_for_each(|(i, variable)| {
                        engine.set_concrete_memory_variable(
                            &mut cpu,
                            variable,
                            BigUint::from((0xe0 + i) & 255),
                        )
                    });
                rows.push(Row::action("update_old", result));
                rows.push(state(
                    "old_variables_updated",
                    &mut engine,
                    &cpu,
                    base,
                    size,
                )?);
                if let Some(saved) = &saved {
                    rows.push(Row::new("old_read_updated", [("node", node(saved))]));
                }
            }
            let first_id = if matches!(fixture, Fixture::Resymbolize) {
                size
            } else {
                0
            };
            rows.push(Row::action(
                "update_current",
                update(&engine, &mut cpu, first_id, size, 0x80),
            ));
            rows.push(state(
                "current_variables_updated",
                &mut engine,
                &cpu,
                base,
                size,
            )?);
            if let Some(saved) = &saved {
                rows.push(Row::new("retained_read", [("node", node(saved))]));
            }
            drop(old_reads);
        }
        Fixture::Sparse => {
            engine.symbolize_memory_area(&mut cpu, base.wrapping_add(1), 1)?;
            engine.symbolize_memory_area(&mut cpu, base.wrapping_add(3), 1)?;
            rows.push(state("sparse", &mut engine, &cpu, base, size)?);
            rows.push(Row::new(
                "queries",
                [(
                    "values",
                    json!([
                        engine.is_memory_range_symbolized(base, 1),
                        engine.is_memory_range_symbolized(base, 2),
                        engine.is_memory_range_symbolized(base.wrapping_add(2), 1),
                        engine.is_memory_range_symbolized(base.wrapping_add(2), 2),
                        engine.is_memory_range_symbolized(base.wrapping_add(size as u64), 0),
                    ]),
                )],
            ));
            let root = AstContext::bitvector(&context, BigUint::from(0x42u8), 8)?;
            let expression = engine.new_expression(Some(&root), 2, String::new())?;
            engine.assign_memory_expression(
                &mut cpu,
                &expression,
                &MemoryAccess::new(base.wrapping_add(1), 1)?,
            )?;
            rows.push(state("constant_replaced", &mut engine, &cpu, base, size)?);
            engine.concretize_memory_byte(&cpu, base.wrapping_add(3))?;
            rows.push(state(
                "last_symbolic_removed",
                &mut engine,
                &cpu,
                base,
                size,
            )?);
        }
        Fixture::ByteFlags | Fixture::AccessFlags => {
            engine.symbolize_memory_area(&mut cpu, base, size)?;
            let saved = engine.memory_ast(&cpu, &MemoryAccess::new(base, 1)?)?;
            let physical: Vec<_> = (0..size).map(|i| (0xc0 + i) as u8).collect();
            cpu.write_concrete_memory_area(base, &physical);
            rows.push(state("physical_diverged", &mut engine, &cpu, base, size)?);
            let access = matches!(fixture, Fixture::AccessFlags);
            rows.push(Row::action(
                "concretize_false",
                flags(&mut engine, &cpu, base, size, access, false),
            ));
            rows.push(state(
                "erased_without_array_store",
                &mut engine,
                &cpu,
                base,
                size,
            )?);
            rows.push(Row::new("retained_after_erase", [("node", node(&saved))]));
            rows.push(Row::action(
                "concretize_true",
                flags(&mut engine, &cpu, base, size, access, true),
            ));
            rows.push(state("imported_concrete", &mut engine, &cpu, base, size)?);
            rows.push(Row::new("retained_after_import", [("node", node(&saved))]));
        }
        Fixture::Empty => {
            let mut empty = MemoryAccess::default();
            empty.set_address(base);
            rows.push(Row::action(
                "symbolize_zero",
                engine.symbolize_memory_area(&mut cpu, base, 0),
            ));
            rows.push(Row::action(
                "concretize_zero",
                engine.concretize_memory(&cpu, &empty),
            ));
            rows.push(Row::new(
                "empty_queries",
                [
                    ("access", json!(engine.is_memory_symbolized(&empty))),
                    ("range", json!(engine.is_memory_range_symbolized(base, 0))),
                    (
                        "values_size",
                        json!(engine.symbolic_memory_area_value(&cpu, base, 0)?.len()),
                    ),
                ],
            ));
            rows.push(state("empty_state", &mut engine, &cpu, base, 0)?);
        }
        Fixture::Transition => {
            modes.borrow_mut().set_mode(Mode::AlignedMemory, true);
            modes.borrow_mut().set_mode(Mode::MemoryArray, false);
            let _word = engine.symbolize_memory(
                &mut cpu,
                &MemoryAccess::new(base, 4)?,
                "old word".into(),
            )?;
            rows.push(state("old_aligned", &mut engine, &cpu, base, size)?);
            modes.borrow_mut().set_mode(Mode::MemoryArray, true);
            rows.push(Row::action(
                "area_in_array",
                engine.symbolize_memory_area(&mut cpu, base, size),
            ));
            rows.push(state("array_area", &mut engine, &cpu, base, size)?);
            modes.borrow_mut().set_mode(Mode::MemoryArray, false);
            rows.push(state(
                "array_cells_in_bitvector_mode",
                &mut engine,
                &cpu,
                base,
                size,
            )?);
            rows.push(Row::action(
                "repair_cells",
                engine.symbolize_memory_area(&mut cpu, base, size),
            ));
            rows.push(state("bitvector_area", &mut engine, &cpu, base, size)?);
        }
    }
    serde_json::to_string(&rows).map_err(|error| error.to_string())
}

fn unsigned(fields: &serde_json::Map<String, Value>, name: &str, request: &str) -> Option<u64> {
    let value = fields.get(name)?;
    if let Some(value) = value.as_u64() {
        return Some(value);
    }
    if value.as_f64()? != 0.0 {
        return None;
    }
    // Python decodes the integer token -0 as int(0), whereas serde_json keeps
    // its sign as f64. Preserve that token without accepting floats like -0.0.
    let raw: BTreeMap<String, &serde_json::value::RawValue> = serde_json::from_str(request).ok()?;
    (raw.get(name)?.get().trim() == "-0").then_some(0)
}

pub fn scenario(request: String) -> Result<String, String> {
    let Ok(Value::Object(fields)) = serde_json::from_str::<Value>(&request) else {
        return Ok("\"invalid request\"".into());
    };
    let parameters = || -> Option<(&str, u8, Fixture, u64, usize)> {
        if fields.len() != 5 {
            return None;
        }
        let arch = fields.get("arch")?.as_str()?;
        let mode = match fields.get("mode")?.as_str()? {
            "bitvector" => 0,
            "aligned" => 1,
            "array" => 2,
            "array-aligned" => 3,
            "array-optimized" => 4,
            _ => return None,
        };
        let base = unsigned(&fields, "base", &request)?;
        let size = unsigned(&fields, "size", &request)?;
        if size > 129 {
            return None;
        }
        let size = size as usize;
        let fixture = Fixture::parse(fields.get("fixture")?.as_str()?, size)?;
        Some((arch, mode, fixture, base, size))
    };
    let Some((arch, mode, fixture, base, size)) = parameters() else {
        return Ok("\"invalid request\"".into());
    };
    match arch {
        "arm32" => observe(Arm32Cpu::new(), mode, fixture, base, size),
        "aarch64" => observe(Aarch64Cpu::new(), mode, fixture, base, size),
        _ => Ok("\"invalid request\"".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integer_negative_zero_is_distinct_from_a_floating_zero() {
        for (base, size, valid) in [
            ("-0", "3", true),
            ("0", "-0", true),
            ("-0.0", "3", false),
            ("0", "-0.0", false),
        ] {
            let request = format!(
                r#"{{"arch":"arm32","mode":"bitvector","fixture":"read","base":{base},"size":{size}}}"#
            );
            let result = scenario(request).unwrap();
            assert_eq!(result != "\"invalid request\"", valid);
        }
    }

    #[test]
    fn array_map_queries_and_selected_values_remain_distinct() {
        for arch in ["arm32", "aarch64"] {
            let request =
                json!({"arch":arch,"mode":"array","fixture":"sparse","base":4096,"size":5});
            let result = scenario(request.to_string()).unwrap();
            let rows: Vec<Value> = serde_json::from_str(&result).unwrap();
            let last = rows.last().unwrap();
            assert_eq!(last["symbolized"], true);
            assert_eq!(last["values"], json!([0, 66, 0, 128, 0]));
            assert_eq!(last["bytes"].as_array().unwrap().len(), 1);
        }
    }

    #[test]
    fn non_access_length_uses_per_byte_allocations_in_aligned_mode() {
        let request =
            json!({"arch":"arm32","mode":"aligned","fixture":"symbolize","base":4096,"size":3});
        let result = scenario(request.to_string()).unwrap();
        let rows: Vec<Value> = serde_json::from_str(&result).unwrap();
        assert_eq!(rows[1]["next"], json!([6, 3]));
        assert_eq!(
            rows[1]["aligned"],
            json!([[4096, 1, 0], [4097, 1, 2], [4098, 1, 4]])
        );
    }
}
