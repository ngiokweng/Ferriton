//! Native SymbolicVariable metadata; engine allocation and ownership are separate.
#![forbid(unsafe_code)]

#[cfg(feature = "verification")]
use pyo3::{
    prelude::*,
    types::{PyBool, PyList},
};
#[cfg(feature = "verification")]
use serde_json::{Value, json};
use std::fmt;

#[path = "metadata.rs"]
mod metadata;
pub use metadata::MetadataString;

/// Triton's variable_e IDs, independent of expression_e IDs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum VariableKind {
    Memory = 0,
    Register = 1,
    Undefined = 2,
}

/// Metadata with an explicit caller-owned ID and independently mutable alias/comment.
#[derive(Clone, Debug)]
pub struct SymbolicVariable {
    kind: VariableKind,
    origin: u64,
    id: usize,
    size: u32,
    name: String,
    alias: MetadataString,
    comment: MetadataString,
}

impl SymbolicVariable {
    pub fn new(
        kind: VariableKind,
        origin: u64,
        id: usize,
        size: u32,
        alias: String,
    ) -> Result<Self, String> {
        if size > 512 {
            return Err("SymbolicVariable::SymbolicVariable(): Size cannot be greater than triton::bitsize::max_supported.".into());
        }
        if size == 0 {
            return Err("SymbolicVariable::SymbolicVariable(): Size cannot be zero.".into());
        }
        Ok(Self {
            kind,
            origin,
            id,
            size,
            name: format!("SymVar_{id}"),
            alias: alias.into(),
            comment: MetadataString::default(),
        })
    }
    /// Construct a variable with a length-aware arbitrary-byte native alias.
    pub fn new_bytes(
        kind: VariableKind,
        origin: u64,
        id: usize,
        size: u32,
        alias: Vec<u8>,
    ) -> Result<Self, String> {
        let mut variable = Self::new(kind, origin, id, size, String::new())?;
        variable.set_alias_bytes(alias);
        Ok(variable)
    }
    pub fn get_type(&self) -> VariableKind {
        self.kind
    }
    pub fn get_origin(&self) -> u64 {
        self.origin
    }
    pub fn get_id(&self) -> usize {
        self.id
    }
    pub fn get_size(&self) -> u32 {
        self.size
    }
    pub fn get_name(&self) -> &str {
        &self.name
    }
    /// Borrow the text view, replacing invalid UTF-8; alias_bytes is lossless.
    pub fn get_alias(&self) -> &str {
        self.alias.as_text()
    }
    /// Borrow the text view, replacing invalid UTF-8; comment_bytes is lossless.
    pub fn get_comment(&self) -> &str {
        self.comment.as_text()
    }
    pub fn set_alias(&mut self, alias: String) {
        self.alias = alias.into();
    }
    pub fn set_comment(&mut self, comment: String) {
        self.comment = comment.into();
    }
    /// Borrow the exact native alias bytes.
    pub fn alias_bytes(&self) -> &[u8] {
        self.alias.as_bytes()
    }
    /// Borrow the exact native comment bytes.
    pub fn comment_bytes(&self) -> &[u8] {
        self.comment.as_bytes()
    }
    /// Replace the alias with arbitrary bytes, including invalid UTF-8.
    pub fn set_alias_bytes(&mut self, alias: Vec<u8>) {
        self.alias = MetadataString::from_bytes(alias);
    }
    /// Replace the comment with arbitrary bytes, including invalid UTF-8.
    pub fn set_comment_bytes(&mut self, comment: Vec<u8>) {
        self.comment = MetadataString::from_bytes(comment);
    }
    /// Render the native variable stream without a UTF-8 conversion.
    pub fn render_bytes(&self) -> Vec<u8> {
        let mut bytes = if self.alias.is_empty() {
            self.name.as_bytes()
        } else {
            self.alias.as_bytes()
        }
        .to_vec();
        bytes.extend_from_slice(format!(":{}", self.size).as_bytes());
        bytes
    }
    /// The native operator< compares IDs alone, including objects with different fields.
    pub fn is_less_than(&self, other: &Self) -> bool {
        self.id < other.id
    }
}

impl fmt::Display for SymbolicVariable {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = if self.alias.is_empty() {
            &self.name
        } else {
            self.alias.as_text()
        };
        write!(formatter, "{name}:{}", self.size)
    }
}

#[cfg(feature = "verification")]
enum Operation {
    New(VariableKind, u64, usize, u32, String),
    Alias(String),
    Comment(String),
    Snapshot,
    Save,
    Restore,
    SelfAssign,
    Reset,
}

#[cfg(feature = "verification")]
fn invalid_input() -> PyErr {
    pyo3::exceptions::PyValueError::new_err("invalid request")
}

#[cfg(feature = "verification")]
fn unsigned(op: &Bound<'_, PyAny>, field: &str) -> PyResult<u64> {
    let number = op.get_item(field)?;
    if number.is_instance_of::<PyBool>() {
        return Err(invalid_input());
    }
    number.extract()
}

// Verification transport only: preserve Python JSON's -0, duplicate keys and
// ignored fields without adding a second JSON decoder to the metadata class.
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
                "alias" => Operation::Alias(op.get_item("value")?.extract()?),
                "comment" => Operation::Comment(op.get_item("value")?.extract()?),
                "new" => Operation::New(
                    match unsigned(&op, "kind")? {
                        0 => VariableKind::Memory,
                        1 => VariableKind::Register,
                        2 => VariableKind::Undefined,
                        _ => return Err(invalid_input()),
                    },
                    unsigned(&op, "origin")?,
                    usize::try_from(unsigned(&op, "id")?).map_err(|_| invalid_input())?,
                    u32::try_from(unsigned(&op, "size")?).map_err(|_| invalid_input())?,
                    op.get_item("alias")?.extract()?,
                ),
                _ => return Err(invalid_input()),
            });
        }
        Ok(operations)
    })
    .ok()
}

#[cfg(feature = "verification")]
fn snapshot(value: &SymbolicVariable) -> Value {
    let text = value.to_string();
    json!({"kind": value.get_type() as u32, "origin": value.get_origin(),
        "id": value.get_id(), "size": value.get_size(), "name": value.get_name(),
        "alias": value.get_alias(), "comment": value.get_comment(),
        "text": text, "pointer_text": text})
}

/// Explicit fixtures of the test transport, not native default constructors.
#[cfg(feature = "verification")]
fn seed(id: usize) -> Result<SymbolicVariable, String> {
    SymbolicVariable::new(VariableKind::Undefined, 0, id, 1, String::new())
}

/// Temporary characterization bridge; invalid requests do not partially execute.
#[cfg(feature = "verification")]
pub fn scenario(request: String) -> Result<String, String> {
    let Some(operations) = parse_operations(&request) else {
        return Ok("\"invalid request\"".into());
    };
    let (mut value, mut saved) = (seed(0)?, seed(1)?);
    let mut results = Vec::with_capacity(operations.len());
    for operation in operations {
        let result = match operation {
            Operation::New(kind, origin, id, size, alias) => {
                SymbolicVariable::new(kind, origin, id, size, alias).map(|new| value = new)
            }
            _ => {
                match operation {
                    Operation::Alias(alias) => value.set_alias(alias),
                    Operation::Comment(comment) => value.set_comment(comment),
                    Operation::Save => saved.clone_from(&value),
                    Operation::Restore => value.clone_from(&saved),
                    Operation::Reset => value = seed(0)?,
                    _ => {}
                }
                Ok(())
            }
        };
        let mut row = json!({"state": snapshot(&value), "saved": snapshot(&saved),
            "current_lt_saved": value.is_less_than(&saved), "saved_lt_current": saved.is_less_than(&value)});
        if let Err(error) = result {
            row["error"] = json!(error);
        }
        results.push(row);
    }
    serde_json::to_string(&results).map_err(|error| error.to_string())
}

#[cfg(all(test, feature = "verification"))]
mod tests {
    use super::*;

    #[test]
    fn alias_name_and_comment_stay_independent_in_copies() {
        let mut original = SymbolicVariable::new(
            VariableKind::Register,
            u64::MAX,
            usize::MAX,
            512,
            "符號\0🙂".into(),
        )
        .unwrap();
        original.set_comment("before\0after".into());
        let copy = original.clone();
        original.set_alias(String::new());
        original.set_comment("changed".into());
        assert_eq!(copy.get_alias(), "符號\0🙂");
        assert_eq!(copy.get_comment(), "before\0after");
        assert_eq!(copy.to_string(), "符號\0🙂:512");
        assert_eq!(original.to_string(), format!("SymVar_{}:512", usize::MAX));
        original.clone_from(&copy);
        assert_eq!(snapshot(&original), snapshot(&copy));
    }

    #[test]
    fn ordering_uses_only_the_caller_supplied_id() {
        let a = SymbolicVariable::new(VariableKind::Memory, 0, 7, 1, "z".into()).unwrap();
        let b = SymbolicVariable::new(VariableKind::Register, 123, 7, 512, "a".into()).unwrap();
        let c = SymbolicVariable::new(VariableKind::Undefined, 0, 8, 8, String::new()).unwrap();
        assert!(!a.is_less_than(&b));
        assert!(!b.is_less_than(&a));
        assert!(a.is_less_than(&c));
        assert!(!c.is_less_than(&a));
    }

    #[test]
    fn failed_replacement_preserves_current_and_saved_objects() {
        let output = scenario(r#"{"ops":[{"op":"comment","value":"retained"},{"op":"save"},{"op":"new","kind":0,"origin":99,"id":7,"size":0,"alias":"bad"},{"op":"new","kind":1,"origin":3,"id":4,"size":513,"alias":"bad"}]}"#.into()).unwrap();
        let rows: Value = serde_json::from_str(&output).unwrap();
        for index in [2, 3] {
            assert_eq!(rows[index]["state"], rows[1]["state"]);
            assert_eq!(rows[index]["saved"], rows[1]["saved"]);
        }
        assert_eq!(
            rows[2]["error"],
            "SymbolicVariable::SymbolicVariable(): Size cannot be zero."
        );
        assert_eq!(
            rows[3]["error"],
            "SymbolicVariable::SymbolicVariable(): Size cannot be greater than triton::bitsize::max_supported."
        );
    }

    #[test]
    fn malformed_request_is_rejected_before_any_native_style_operations() {
        for input in [
            "null",
            "{}",
            r#"{"ops":[{"op":"save"},{"op":"alias","value":false}]}"#,
        ] {
            assert_eq!(scenario(input.into()).unwrap(), "\"invalid request\"");
        }
        assert_eq!(scenario(r#"{"ops":[]}"#.into()).unwrap(), "[]");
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
