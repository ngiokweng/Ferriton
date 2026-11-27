//! Hex transport for native byte metadata characterization.
#![forbid(unsafe_code)]
#[path = "observe.rs"]
mod observe;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    bytes: String,
    mode: u32,
    family: u32,
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        output.push(DIGITS[usize::from(byte >> 4)] as char);
        output.push(DIGITS[usize::from(byte & 15)] as char);
    }
    output
}

/// Observe exact native metadata bytes for a validated hex request; malformed inputs are inert.
pub fn scenario(request: String) -> Result<String, String> {
    let Ok(value) = serde_json::from_str::<Request>(&request) else {
        return Ok("\"invalid request\"".into());
    };
    let text = value.bytes.as_bytes();
    if value.mode > 2
        || value.family > 5
        || text.len() % 2 != 0
        || text
            .iter()
            .any(|b| !b.is_ascii_digit() && !(b'a'..=b'f').contains(b))
    {
        return Ok("\"invalid request\"".into());
    }
    let digit = |b: u8| {
        if b.is_ascii_digit() {
            b - b'0'
        } else {
            b - b'a' + 10
        }
    };
    let bytes = text
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| (digit(b[0]) << 4) | digit(b[1]))
        .collect();
    serde_json::to_string(&observe::observe(bytes, value.mode, value.family)?)
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn invalid_utf8_roundtrips_without_replacement() {
        let output = super::scenario(r#"{"bytes":"ff0080","mode":0,"family":0}"#.into()).unwrap();
        let value: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(value["payload"], "ff0080");
        assert_eq!(value["text"], "ff0080");
    }
    #[test]
    fn malformed_transport_has_no_native_side_effects() {
        assert_eq!(
            super::scenario(r#"{"bytes":"FF","mode":0,"family":0}"#.into()).unwrap(),
            "\"invalid request\""
        );
    }
}
