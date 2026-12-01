//! Symbolic variable metadata and byte-preserving strings.
#![forbid(unsafe_code)]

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
        if size > 524_288 {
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

// Verification transport only: preserve Python JSON's -0, duplicate keys and
// ignored fields without adding a second JSON decoder to the metadata class.
