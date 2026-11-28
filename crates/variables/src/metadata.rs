//! Length-aware native metadata, including strings that are not valid UTF-8.

use std::fmt;

/// Original bytes and a cached text view for the existing UTF-8 convenience API.
/// Byte access is lossless; the text view replaces invalid sequences with U+FFFD.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MetadataString {
    bytes: Vec<u8>,
    text: String,
}

impl MetadataString {
    /// Own arbitrary native `std::string` bytes without interpreting NUL terminators.
    pub fn from_bytes(bytes: Vec<u8>) -> Self {
        let text = String::from_utf8_lossy(&bytes).into_owned();
        Self { bytes, text }
    }

    /// Borrow the exact original bytes, including invalid UTF-8 and embedded NUL.
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Borrow the compatibility text view; invalid UTF-8 is replaced with U+FFFD.
    pub fn as_text(&self) -> &str {
        &self.text
    }

    /// Borrow valid UTF-8, reporting invalid metadata instead of replacing it.
    pub fn as_utf8(&self) -> Result<&str, std::str::Utf8Error> {
        std::str::from_utf8(&self.bytes)
    }

    /// Test the original byte length.
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }
}

impl From<String> for MetadataString {
    fn from(text: String) -> Self {
        Self {
            bytes: text.as_bytes().to_vec(),
            text,
        }
    }
}

impl fmt::Display for MetadataString {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_text())
    }
}
