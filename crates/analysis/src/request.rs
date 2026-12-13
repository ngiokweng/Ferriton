//! Frozen, storage-independent analysis requests.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// A lossless contiguous memory range.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MemoryRange {
    pub address: String,
    pub size: String,
}

/// Native replay settings. An ordered target list shares one guarded path.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunSettings {
    pub source_execution_id: String,
    pub end_execution_id: String,
    pub registers: Vec<String>,
    pub memory: Vec<String>,
    /// Optional typed native operation; omitted retains forward-taint behavior.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub analysis_kind: Option<String>,
    /// Batch path formulas, mutually exclusive with the single-target fields.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub targets: Vec<crate::Target>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_register: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_memory: Option<MemoryRange>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_bytes: Option<Vec<Option<String>>>,
    /// Raw capture availability, independent of the virtual memory value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_observed: Option<Vec<bool>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_bit_offset: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_bit_width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_value: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limits: Option<SliceLimits>,
    /// Entry source identity to immutable parameter/frozen policy; frozen means its recorded value.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub source_policies: BTreeMap<String, String>,
    /// Automatic scope is a fixed rule; resolved intervals are reported separately.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_scope: Option<OutputScope>,
    #[serde(default, skip_deserializing, skip_serializing_if = "Option::is_none")]
    pub scope_context: Option<Value>,
    #[serde(default, skip_deserializing, skip_serializing_if = "Option::is_none")]
    pub scratch_reserved: Option<u64>,
    /// An immutable derived operation over the retained parent register formula.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub simplification: Option<SimplificationOptions>,
    /// A fixed output query; no live native context is retained.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub solving: Option<SolvingOptions>,
    /// Immutable bounded native candidate search, separate from simplification.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub synthesis: Option<SynthesisOptions>,
    /// Retain bounded original evidence for every unknown-policy application.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unknown_audit: bool,
    /// Slice graph retention; formulas always retain their complete conditions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch_evidence: Option<String>,
}

/// Typed formula/source operand, bound to the parent graph environment.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum SolvingSubject {
    Formula,
    Source {
        #[serde(rename = "sourceId")]
        source_id: String,
    },
}

/// Bitvector comparisons distinguish signed and unsigned ordering explicitly.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SolvingRelation {
    Eq,
    Ne,
    Ult,
    Ule,
    Ugt,
    Uge,
    Slt,
    Sle,
    Sgt,
    Sge,
}

/// An exact-width condition; values use unsigned decimal or hexadecimal text.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SolvingCondition {
    pub subject: SolvingSubject,
    pub bit_width: u32,
    pub relation: SolvingRelation,
    pub value: String,
}

impl SolvingCondition {
    /// Check a source/output assignment with this condition's exact signedness.
    pub fn satisfied(&self, value: u128) -> Result<bool, String> {
        let expected = self.literal()?;
        let signed = |n: u128| {
            if self.bit_width == 128 {
                n as i128
            } else {
                (n << (128 - self.bit_width)) as i128 >> (128 - self.bit_width)
            }
        };
        Ok(match self.relation {
            SolvingRelation::Eq => value == expected,
            SolvingRelation::Ne => value != expected,
            SolvingRelation::Ult => value < expected,
            SolvingRelation::Ule => value <= expected,
            SolvingRelation::Ugt => value > expected,
            SolvingRelation::Uge => value >= expected,
            SolvingRelation::Slt => signed(value) < signed(expected),
            SolvingRelation::Sle => signed(value) <= signed(expected),
            SolvingRelation::Sgt => signed(value) > signed(expected),
            SolvingRelation::Sge => signed(value) >= signed(expected),
        })
    }
    /// Parse this condition's unsigned decimal/hex value within its 1..128-bit width.
    /// Returns the exact u128 value; rejects malformed text, unsupported widths and overflow.
    pub fn literal(&self) -> Result<u128, String> {
        if !(1..=128).contains(&self.bit_width) {
            return Err("invalid_argument: condition width must be 1..128".into());
        }
        let digits = self
            .value
            .strip_prefix("0x")
            .or_else(|| self.value.strip_prefix("0X"));
        let valid = match digits {
            Some(hex) => !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit()),
            None => !self.value.is_empty() && self.value.bytes().all(|b| b.is_ascii_digit()),
        };
        if !valid || self.value.len() > 130 {
            return Err(
                "invalid_argument: condition requires exact unsigned decimal/hex text".into(),
            );
        }
        let value = if let Some(hex) = digits {
            u128::from_str_radix(hex, 16)
        } else {
            self.value.parse::<u128>()
        }
        .map_err(|e| e.to_string())?;
        if self.bit_width < 128 && value >> self.bit_width != 0 {
            return Err("invalid_argument: condition value exceeds width".into());
        }
        Ok(value)
    }
}

/// One dynamic conditional branch and the requested taken/fallthrough direction.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BranchSelection {
    pub execution_id: String,
    pub taken: bool,
}

/// Finite solver budget and immutable typed constraints for a derived run.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct SolvingOptions {
    pub parent_run_id: String,
    pub parent_graph_sha256: String,
    pub solver_millis: u64,
    pub conditions: Vec<SolvingCondition>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch: Option<BranchSelection>,
}
impl Default for SolvingOptions {
    fn default() -> Self {
        Self {
            parent_run_id: String::new(),
            parent_graph_sha256: String::new(),
            solver_millis: 2000,
            conditions: vec![],
            branch: None,
        }
    }
}

/// Frozen scope rule. Automatic suffix expansion never changes the caller's target or budgets.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct OutputScope {
    pub mode: String,
    pub lookback: u64,
}
impl Default for OutputScope {
    fn default() -> Self {
        Self {
            mode: "automatic".into(),
            lookback: 100000,
        }
    }
}

/// Candidate generator. Both backends require an SMT solver for verification.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SimplificationBackend {
    #[default]
    Native,
    Llvm,
}

impl SimplificationBackend {
    fn is_native(&self) -> bool {
        *self == Self::Native
    }
}

/// Finite candidate/solver budgets and additional exact source equalities.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct SimplificationOptions {
    #[serde(skip_serializing_if = "SimplificationBackend::is_native")]
    pub backend: SimplificationBackend,
    pub parent_run_id: String,
    pub parent_graph_sha256: String,
    pub solver_millis: u64,
    pub candidate_nodes: usize,
    pub assumptions: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub candidate_value: Option<String>,
}

impl Default for SimplificationOptions {
    fn default() -> Self {
        Self {
            backend: SimplificationBackend::Native,
            parent_run_id: String::new(),
            parent_graph_sha256: String::new(),
            solver_millis: 2000,
            candidate_nodes: 128,
            assumptions: BTreeMap::new(),
            candidate_value: None,
        }
    }
}

/// Finite native search and proof budgets over a fixed parent environment.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct SynthesisOptions {
    pub parent_run_id: String,
    pub parent_graph_sha256: String,
    pub search_millis: u64,
    pub solver_millis: u64,
    pub candidate_nodes: usize,
    pub assumptions: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub candidate_value: Option<String>,
}

impl Default for SynthesisOptions {
    fn default() -> Self {
        Self {
            parent_run_id: String::new(),
            parent_graph_sha256: String::new(),
            search_millis: 2000,
            solver_millis: 2000,
            candidate_nodes: 128,
            assumptions: BTreeMap::new(),
            candidate_value: None,
        }
    }
}

impl SynthesisOptions {
    /// Convert synthesis proof limits to the shared equivalence request.
    pub fn verification(&self) -> SimplificationOptions {
        SimplificationOptions {
            backend: SimplificationBackend::Native,
            parent_run_id: self.parent_run_id.clone(),
            parent_graph_sha256: self.parent_graph_sha256.clone(),
            solver_millis: self.solver_millis,
            candidate_nodes: self.candidate_nodes,
            assumptions: self.assumptions.clone(),
            candidate_value: self.candidate_value.clone(),
        }
    }
}

/// Finite native graph budgets; callers may lower the measured work caps.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct SliceLimits {
    pub executions: u64,
    pub nodes: usize,
    pub millis: u64,
    pub native_states: u64,
    pub ast_work: u64,
    pub scratch_bytes: u64,
}

impl SliceLimits {
    pub fn validate(&self) -> Result<(), String> {
        for (field, received, minimum, maximum) in [
            ("executions", self.executions, 1, 100000),
            ("nodes", self.nodes as u64, 256, 8192),
            ("millis", self.millis, 1, 30000),
            ("nativeStates", self.native_states, 1, 32768),
            ("astWork", self.ast_work, 1, 32768),
            ("scratchBytes", self.scratch_bytes, 32768, 64 * 1024 * 1024),
        ] {
            if !(minimum..=maximum).contains(&received) {
                return Err(format!(
                    "invalid_argument: limits.{field}: received {received}; minimum={minimum}, maximum={maximum}"
                ));
            }
        }
        Ok(())
    }
}

impl Default for SliceLimits {
    fn default() -> Self {
        Self {
            executions: 100000,
            nodes: 8192,
            millis: 30000,
            native_states: 32768,
            ast_work: 32768,
            scratch_bytes: 64 * 1024 * 1024,
        }
    }
}

impl MemoryRange {
    /// Resolve a 1..64-byte target while rejecting overflow and wrapping.
    pub fn bounds(&self) -> Result<(u64, usize), String> {
        let parse = |s: &str| {
            if let Some(h) = s.strip_prefix("0x") {
                u128::from_str_radix(h, 16)
            } else {
                s.parse::<u128>()
            }
        };
        let start = parse(&self.address).map_err(|e| e.to_string())?;
        let size = parse(&self.size).map_err(|e| e.to_string())?;
        if start > u64::MAX as u128 || !(1..=64).contains(&size) || start + size > 1u128 << 64 {
            return Err("invalid_argument: memory target requires 1..64 nonwrapping bytes".into());
        }
        Ok((start as u64, size as usize))
    }
}
