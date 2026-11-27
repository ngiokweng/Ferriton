//! Shared ARM operand properties translated from pinned Triton.
//! The scenario function is a temporary differential-test transport.

#![forbid(unsafe_code)]

#[cfg(feature = "verification")]
use serde_json::{Value, json};

/// Triton IDs, including zero (INVALID), are preserved by the setters.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ArmOperandProperties {
    shift_type: u32,
    shift_immediate: u32,
    shift_register: u32,
    extend_type: u32,
    extend_size: u32,
    vas_type: u32,
    vector_index: i32,
    subtracted: bool,
}

impl Default for ArmOperandProperties {
    fn default() -> Self {
        Self::new()
    }
}

impl ArmOperandProperties {
    pub const SHIFT_LAST_ITEM: u32 = 11;
    pub const EXTEND_LAST_ITEM: u32 = 9;
    pub const VAS_LAST_ITEM: u32 = 15;

    pub const fn new() -> Self {
        Self {
            shift_type: 0,
            shift_immediate: 0,
            shift_register: 0,
            extend_type: 0,
            extend_size: 0,
            vas_type: 0,
            vector_index: -1,
            subtracted: false,
        }
    }

    pub fn get_shift_type(&self) -> u32 {
        self.shift_type
    }

    pub fn get_shift_immediate(&self) -> u32 {
        self.shift_immediate
    }

    pub fn get_shift_register(&self) -> u32 {
        self.shift_register
    }

    pub fn get_extend_type(&self) -> u32 {
        self.extend_type
    }

    pub fn get_extend_size(&self) -> u32 {
        self.extend_size
    }

    pub fn get_vas_type(&self) -> u32 {
        self.vas_type
    }

    pub fn get_vas_name(&self) -> &'static str {
        const NAMES: [&str; 15] = [
            "invalid", "16B", "8B", "4B", "1B", "8H", "4H", "2H", "1H", "4S", "2S", "1S", "2D",
            "1D", "1Q",
        ];
        NAMES
            .get(self.vas_type as usize)
            .copied()
            .unwrap_or("invalid")
    }

    /// Size in bytes; the original returns 8 for 1Q, which is preserved here.
    pub fn get_vas_size(&self) -> u32 {
        match self.vas_type {
            1 | 5 | 9 | 12 => 16,
            2 | 6 | 10 | 13 | 14 => 8,
            3 | 7 | 11 => 4,
            8 => 2,
            4 => 1,
            _ => 0,
        }
    }

    pub fn get_vector_index(&self) -> i32 {
        self.vector_index
    }

    pub fn is_subtracted(&self) -> bool {
        self.subtracted
    }

    pub fn set_shift_type(&mut self, kind: u32) -> Result<(), String> {
        if kind >= Self::SHIFT_LAST_ITEM {
            return Err("ArmOperandProperties::setShiftType(): invalid type of shift.".into());
        }
        self.shift_type = kind;
        Ok(())
    }

    /// The original uint32 overload; register storage is unchanged.
    pub fn set_shift_immediate(&mut self, value: u32) {
        self.shift_immediate = value;
    }

    /// The original register_e overload; immediate storage is unchanged.
    pub fn set_shift_register(&mut self, register_id: u32) {
        self.shift_register = register_id;
    }

    pub fn set_extend_type(&mut self, kind: u32) -> Result<(), String> {
        if kind >= Self::EXTEND_LAST_ITEM {
            return Err("ArmOperandProperties::setExtendType(): invalid type of extend.".into());
        }
        self.extend_type = kind;
        Ok(())
    }

    /// Mutates extend_size before checking overflow and destination width, as in C++.
    /// Callers must inspect the retained state even when this returns an error.
    pub fn set_extended_size(&mut self, destination_bits: u32) -> Result<(), String> {
        let source_bits = match self.extend_type {
            1 | 5 => 8,
            2 | 6 => 16,
            3 | 7 => 32,
            4 | 8 => 64,
            _ => {
                return Err(
                    "ArmOperandProperties::setExtendedSize(): invalid type of extend".into(),
                );
            }
        };
        self.extend_size = destination_bits.wrapping_sub(source_bits);
        if self.extend_size > 64 {
            return Err("ArmOperandProperties::setExtendedSize(): invalid size of extension (integer overflow).".into());
        }
        if !matches!(destination_bits, 8 | 16 | 32 | 64) {
            return Err(
                "ArmOperandProperties::setExtendedSize(): size must be 8, 16, 32 or 64.".into(),
            );
        }
        Ok(())
    }

    pub fn set_vas_type(&mut self, kind: u32) -> Result<(), String> {
        if kind >= Self::VAS_LAST_ITEM {
            return Err("ArmOperandProperties::setVASType(): invalid type of VAS.".into());
        }
        self.vas_type = kind;
        Ok(())
    }

    pub fn set_vector_index(&mut self, index: i32) {
        self.vector_index = index;
    }

    pub fn set_subtracted(&mut self, value: bool) {
        self.subtracted = value;
    }
}

#[cfg(feature = "verification")]
enum Operation {
    Snapshot,
    Save,
    Restore,
    Reset,
    ShiftType(u32),
    ShiftImmediate(u32),
    ShiftRegister(u32),
    ExtendType(u32),
    ExtendedSize(u32),
    VasType(u32),
    VectorIndex(i32),
    Subtracted(bool),
}

#[cfg(feature = "verification")]
fn parse_operations(request: &str) -> Option<Vec<Operation>> {
    let root: Value = serde_json::from_str(request).ok()?;
    let mut operations = Vec::new();
    for op in root.get("ops")?.as_array()? {
        let name = op.get("op")?.as_str()?;
        let no_value = match name {
            "snapshot" => Some(Operation::Snapshot),
            "save" => Some(Operation::Save),
            "restore" => Some(Operation::Restore),
            "reset" => Some(Operation::Reset),
            _ => None,
        };
        if let Some(operation) = no_value {
            operations.push(operation);
            continue;
        }
        let value = op.get("value")?;
        let operation = match name {
            "subtracted" => Operation::Subtracted(value.as_bool()?),
            "vector_index" => Operation::VectorIndex(i32::try_from(value.as_i64()?).ok()?),
            _ => {
                let value = u32::try_from(value.as_u64()?).ok()?;
                match name {
                    "shift_type" if value <= 15 => Operation::ShiftType(value),
                    "extend_type" if value <= 15 => Operation::ExtendType(value),
                    "vas_type" if value <= 15 => Operation::VasType(value),
                    "shift_register" if value <= 1305 => Operation::ShiftRegister(value),
                    "shift_immediate" => Operation::ShiftImmediate(value),
                    "extended_size" => Operation::ExtendedSize(value),
                    _ => return None,
                }
            }
        };
        operations.push(operation);
    }
    Some(operations)
}

#[cfg(feature = "verification")]
fn snapshot(value: &ArmOperandProperties) -> Value {
    json!({
        "shift_type": value.get_shift_type(),
        "shift_immediate": value.get_shift_immediate(),
        "shift_register": value.get_shift_register(),
        "extend_type": value.get_extend_type(),
        "extend_size": value.get_extend_size(),
        "vas_type": value.get_vas_type(),
        "vas_name": value.get_vas_name(),
        "vas_size": value.get_vas_size(),
        "vector_index": value.get_vector_index(),
        "subtracted": value.is_subtracted(),
    })
}

/// Temporary test bridge; malformed requests follow the Python adapter's contract.
#[cfg(feature = "verification")]
pub fn scenario(request: String) -> Result<String, String> {
    let Some(operations) = parse_operations(&request) else {
        return Ok("\"invalid request\"".into());
    };
    let mut value = ArmOperandProperties::new();
    let mut saved = ArmOperandProperties::new();
    let mut results = Vec::with_capacity(operations.len());
    for operation in operations {
        let result = match operation {
            Operation::ShiftType(kind) => value.set_shift_type(kind),
            Operation::ExtendType(kind) => value.set_extend_type(kind),
            Operation::ExtendedSize(bits) => value.set_extended_size(bits),
            Operation::VasType(kind) => value.set_vas_type(kind),
            _ => {
                match operation {
                    Operation::ShiftImmediate(imm) => value.set_shift_immediate(imm),
                    Operation::ShiftRegister(reg) => value.set_shift_register(reg),
                    Operation::VectorIndex(index) => value.set_vector_index(index),
                    Operation::Subtracted(flag) => value.set_subtracted(flag),
                    Operation::Save => saved = value,
                    Operation::Restore => value = saved,
                    Operation::Reset => value = ArmOperandProperties::new(),
                    _ => {}
                }
                Ok(())
            }
        };
        let mut output = json!({"state": snapshot(&value)});
        if let Err(error) = result {
            output["error"] = json!(error);
        }
        results.push(output);
    }
    serde_json::to_string(&results).map_err(|error| error.to_string())
}

#[cfg(all(test, feature = "verification"))]
mod tests {
    use super::*;

    #[test]
    fn default_fields_match_native_constructor() {
        assert_eq!(ArmOperandProperties::default(), ArmOperandProperties::new());
        assert_eq!(
            snapshot(&ArmOperandProperties::new()),
            json!({
                "shift_type": 0, "shift_immediate": 0, "shift_register": 0,
                "extend_type": 0, "extend_size": 0, "vas_type": 0,
                "vas_name": "invalid", "vas_size": 0, "vector_index": -1, "subtracted": false,
            })
        );
    }

    #[test]
    fn vas_names_sizes_and_one_q_quirk() {
        let mut value = ArmOperandProperties::new();
        let expected = [
            ("invalid", 0),
            ("16B", 16),
            ("8B", 8),
            ("4B", 4),
            ("1B", 1),
            ("8H", 16),
            ("4H", 8),
            ("2H", 4),
            ("1H", 2),
            ("4S", 16),
            ("2S", 8),
            ("1S", 4),
            ("2D", 16),
            ("1D", 8),
            ("1Q", 8),
        ];
        for (id, (name, bytes)) in expected.iter().enumerate() {
            value.set_vas_type(id as u32).unwrap();
            assert_eq!(
                (value.get_vas_name(), value.get_vas_size()),
                (*name, *bytes)
            );
        }
    }

    #[test]
    fn invalid_enum_setters_preserve_previous_state() {
        let mut value = ArmOperandProperties::new();
        value.set_shift_type(10).unwrap();
        value.set_extend_type(8).unwrap();
        value.set_extended_size(64).unwrap();
        value.set_vas_type(14).unwrap();
        let saved = value;
        for id in [15, 16, u32::MAX] {
            assert!(value.set_shift_type(id).is_err());
            assert!(value.set_extend_type(id).is_err());
            assert!(value.set_vas_type(id).is_err());
            assert_eq!(value, saved);
        }
        assert!(value.set_shift_type(11).is_err());
        assert!(value.set_extend_type(9).is_err());
        value.set_shift_type(0).unwrap();
        value.set_extend_type(0).unwrap();
        value.set_vas_type(0).unwrap();
    }

    #[test]
    fn failed_extension_retains_mutation_and_error_precedence() {
        let mut value = ArmOperandProperties::new();
        value.set_extend_type(1).unwrap();
        assert_eq!(value.set_extended_size(0), Err("ArmOperandProperties::setExtendedSize(): invalid size of extension (integer overflow).".into()));
        assert_eq!(value.get_extend_size(), u32::MAX - 7);
        assert_eq!(
            value.set_extended_size(9),
            Err("ArmOperandProperties::setExtendedSize(): size must be 8, 16, 32 or 64.".into())
        );
        assert_eq!(value.get_extend_size(), 1);
        assert!(
            value
                .set_extended_size(73)
                .unwrap_err()
                .contains("integer overflow")
        );
        assert_eq!(value.get_extend_size(), 65);
        value.set_extend_type(0).unwrap();
        assert_eq!(
            value.set_extended_size(64),
            Err("ArmOperandProperties::setExtendedSize(): invalid type of extend".into())
        );
        assert_eq!(value.get_extend_size(), 65);
    }

    #[test]
    fn extension_widths_and_type_changes_do_not_clear_size() {
        let mut value = ArmOperandProperties::new();
        for (kind, source) in [
            (1, 8),
            (2, 16),
            (3, 32),
            (4, 64),
            (5, 8),
            (6, 16),
            (7, 32),
            (8, 64),
        ] {
            value.set_extend_type(kind).unwrap();
            value.set_extended_size(64).unwrap();
            assert_eq!(value.get_extend_size(), 64 - source);
            value.set_extend_type(0).unwrap();
            assert_eq!(value.get_extend_size(), 64 - source);
        }
    }

    #[test]
    fn copying_preserves_independent_storage_and_signed_vector_index() {
        let mut value = ArmOperandProperties::new();
        value.set_shift_immediate(u32::MAX);
        value.set_shift_register(1300);
        value.set_shift_type(7).unwrap();
        value.set_extend_type(5).unwrap();
        value.set_extended_size(64).unwrap();
        value.set_vas_type(14).unwrap();
        value.set_vector_index(i32::MIN);
        value.set_subtracted(true);
        let saved = value;
        value.set_shift_type(0).unwrap();
        assert_eq!(value.get_shift_immediate(), u32::MAX);
        assert_eq!(value.get_shift_register(), 1300);
        value.set_vector_index(i32::MAX);
        value.set_subtracted(false);
        assert_eq!(saved.get_vector_index(), i32::MIN);
        assert!(saved.is_subtracted());
        value = saved;
        assert_eq!(value, saved);
    }

    #[test]
    fn transport_validates_whole_request_before_running_it() {
        for request in [
            "null",
            "[]",
            "{}",
            r#"{"ops":[{"op":"shift_type","value":true}]}"#,
            r#"{"ops":[{"op":"shift_type","value":1},{"op":"vas_type","value":16}]}"#,
        ] {
            assert_eq!(scenario(request.into()).unwrap(), "\"invalid request\"");
        }
        assert_eq!(scenario(r#"{"ops":[]}"#.into()).unwrap(), "[]");
    }

    #[test]
    fn recorded_native_characterization_matches() {
        for (index, line) in include_str!("../cases.jsonl").lines().enumerate() {
            let case: Value = serde_json::from_str(line).unwrap();
            let request = case["args"][0].as_str().unwrap().to_owned();
            assert_eq!(
                scenario(request).unwrap(),
                case["ok"].as_str().unwrap(),
                "recorded case {index}"
            );
        }
    }
}
