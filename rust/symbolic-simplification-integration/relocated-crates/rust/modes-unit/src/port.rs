//! Native execution-mode flags; mode-dependent engine effects are separate.
#![forbid(unsafe_code)]

#[cfg(feature = "verification")]
use pyo3::{
    prelude::*,
    types::{PyBool, PyInt, PyList},
};
#[cfg(feature = "verification")]
use serde_json::json;

/// Declared Triton mode_e IDs. Undeclared native enum casts are outside this API.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Mode {
    AlignedMemory = 0,
    AstOptimizations = 1,
    ConcretizeUndefinedRegisters = 2,
    ConstantFolding = 3,
    MemoryArray = 4,
    OnlyOnSymbolized = 5,
    OnlyOnTainted = 6,
    PcTrackingSymbolic = 7,
    SymbolizeIndexRotation = 8,
    SymbolizeLoad = 9,
    SymbolizeStore = 10,
    TaintThroughPointers = 11,
}

impl Mode {
    pub const ALL: [Self; 12] = [
        Self::AlignedMemory,
        Self::AstOptimizations,
        Self::ConcretizeUndefinedRegisters,
        Self::ConstantFolding,
        Self::MemoryArray,
        Self::OnlyOnSymbolized,
        Self::OnlyOnTainted,
        Self::PcTrackingSymbolic,
        Self::SymbolizeIndexRotation,
        Self::SymbolizeLoad,
        Self::SymbolizeStore,
        Self::TaintThroughPointers,
    ];
}

/// Independent value semantics for the finite set of declared modes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Modes {
    enabled: u16,
}

impl Default for Modes {
    fn default() -> Self {
        Self {
            enabled: 1 << Mode::PcTrackingSymbolic as u8,
        }
    }
}

impl Modes {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn is_mode_enabled(&self, mode: Mode) -> bool {
        self.enabled & (1 << mode as u8) != 0
    }
    pub fn set_mode(&mut self, mode: Mode, flag: bool) {
        if flag {
            self.enabled |= 1 << mode as u8;
        } else {
            self.enabled &= !(1 << mode as u8);
        }
    }
    /// Clearing removes the constructor's PC tracking default as well.
    pub fn clear_modes(&mut self) {
        self.enabled = 0;
    }
}

#[cfg(feature = "verification")]
enum Operation {
    Set(Mode, bool),
    Query(Mode),
    Snapshot,
    Save,
    Restore,
    SelfAssign,
    Reset,
    Clear,
}

// Test transport uses the same Python JSON parser as the original adapter:
// preserve integer -0, duplicate keys, and ignored nonstandard/deep values.
#[cfg(feature = "verification")]
fn parse_operations(request: &str) -> Option<Vec<Operation>> {
    Python::initialize();
    Python::attach(|py| -> PyResult<Vec<Operation>> {
        let root = py.import("json")?.call_method1("loads", (request,))?;
        let mut operations = Vec::new();
        for op in root.get_item("ops")?.cast::<PyList>()?.iter() {
            operations.push(match op.get_item("op")?.extract::<String>()?.as_str() {
                "snapshot" => Operation::Snapshot,
                "save" => Operation::Save,
                "restore" => Operation::Restore,
                "self_assign" => Operation::SelfAssign,
                "reset" => Operation::Reset,
                "clear" => Operation::Clear,
                name @ ("set" | "query") => {
                    let number = op.get_item("mode")?;
                    let invalid = || pyo3::exceptions::PyValueError::new_err("invalid mode");
                    if number.is_instance_of::<PyBool>() {
                        return Err(invalid());
                    }
                    let index = number.cast::<PyInt>()?.extract::<usize>()?;
                    let mode = *Mode::ALL.get(index).ok_or_else(invalid)?;
                    if name == "set" {
                        Operation::Set(mode, op.get_item("flag")?.cast::<PyBool>()?.extract()?)
                    } else {
                        Operation::Query(mode)
                    }
                }
                _ => return Err(pyo3::exceptions::PyValueError::new_err("invalid operation")),
            });
        }
        Ok(operations)
    })
    .ok()
}

#[cfg(feature = "verification")]
fn snapshot(value: &Modes) -> [bool; 12] {
    Mode::ALL.map(|mode| value.is_mode_enabled(mode))
}

/// Temporary verification API; validate the complete request before executing.
#[cfg(feature = "verification")]
pub fn scenario(request: String) -> Result<String, String> {
    let Some(operations) = parse_operations(&request) else {
        return Ok("\"invalid request\"".into());
    };
    let (mut value, mut saved) = (Modes::new(), Modes::new());
    let mut results = Vec::with_capacity(operations.len());
    for operation in operations {
        match operation {
            Operation::Set(mode, flag) => value.set_mode(mode, flag),
            Operation::Save => saved = value.clone(),
            Operation::Restore => value.clone_from(&saved),
            Operation::Reset => value = Modes::new(),
            Operation::Clear => value.clear_modes(),
            _ => {}
        }
        let mut row = json!({"state": snapshot(&value), "saved": snapshot(&saved)});
        if let Operation::Query(mode) = operation {
            row["enabled"] = json!(value.is_mode_enabled(mode));
        }
        results.push(row);
    }
    serde_json::to_string(&results).map_err(|error| error.to_string())
}

#[cfg(all(test, feature = "verification"))]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn clear_and_default_have_different_pc_tracking_state() {
        let mut modes = Modes::new();
        assert_eq!(snapshot(&modes).iter().filter(|&&flag| flag).count(), 1);
        assert!(modes.is_mode_enabled(Mode::PcTrackingSymbolic));
        modes.clear_modes();
        assert_eq!(snapshot(&modes), [false; 12]);
        modes.clear_modes();
        assert_eq!(modes, Modes { enabled: 0 });
        assert_ne!(modes, Modes::default());
    }

    #[test]
    fn every_subset_has_independent_flags_and_copies() {
        for bits in 0..4096 {
            let mut modes = Modes::new();
            for mode in Mode::ALL {
                let enabled = bits & (1 << mode as u8) != 0;
                modes.set_mode(mode, enabled);
                modes.set_mode(mode, enabled);
            }
            assert_eq!(modes.enabled, bits);
            let saved = modes.clone();
            for mode in Mode::ALL {
                modes.set_mode(mode, !saved.is_mode_enabled(mode));
            }
            assert_eq!(modes.enabled, bits ^ 4095);
            assert_eq!(saved.enabled, bits);
            modes.clone_from(&saved);
            assert_eq!(modes, saved);
        }
    }

    #[test]
    fn transport_preserves_python_json_and_strict_field_types() {
        for text in [
            r#"{"ops":[{"op":"set","mode":false,"flag":true}]}"#,
            r#"{"ops":[{"op":"clear"},{"op":"set","mode":0,"flag":1}]}"#,
            r#"{"ops":[{"op":"query","mode":12}]}"#,
        ] {
            assert_eq!(scenario(text.into()).unwrap(), "\"invalid request\"");
        }
        let output = scenario(
            r#"{"ops":null,"ops":[{"op":"set","mode":-0,"flag":true}],"ignored":NaN}"#.into(),
        )
        .unwrap();
        let rows: Value = serde_json::from_str(&output).unwrap();
        assert_eq!(rows[0]["state"][0], true);
        assert_eq!(rows[0]["state"][7], true);
    }

    #[test]
    fn native_recorded_scenarios_match_without_normalization() {
        for (index, line) in include_str!("../cases.jsonl").lines().enumerate() {
            let case: Value = serde_json::from_str(line).unwrap();
            assert_eq!(
                scenario(case["args"][0].as_str().unwrap().into()).unwrap(),
                case["ok"].as_str().unwrap(),
                "recorded case {index}"
            );
        }
    }
}
