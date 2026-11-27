//! Hex transport for native byte metadata characterization.
#![forbid(unsafe_code)]
#[path = "observe.rs"]
mod observe;
use std::collections::BTreeMap;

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
    // Python keeps the last duplicate key and treats integer -0 as zero, while
    // floating spellings such as -0.0 must still fail its exact-int guard.
    let Ok(fields) =
        serde_json::from_str::<BTreeMap<String, Box<serde_json::value::RawValue>>>(&request)
    else {
        return Ok("\"invalid request\"".into());
    };
    let integer = |name: &str| {
        fields.get(name).and_then(|value| {
            if value.get() == "-0" {
                Some(0)
            } else {
                value.get().parse::<u32>().ok()
            }
        })
    };
    let Some(mode) = integer("mode") else {
        return Ok("\"invalid request\"".into());
    };
    let Some(family) = integer("family") else {
        return Ok("\"invalid request\"".into());
    };
    let Some(text) = fields
        .get("bytes")
        .and_then(|value| serde_json::from_str::<String>(value.get()).ok())
    else {
        return Ok("\"invalid request\"".into());
    };
    let text = text.as_bytes();
    if fields.len() != 3
        || mode > 2
        || family > 9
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
    serde_json::to_string(&observe::observe(bytes, mode, family)?)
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

    #[test]
    fn transport_keeps_python_last_key_and_exact_integer_rules() {
        let baseline = super::scenario(r#"{"bytes":"ff","mode":0,"family":0}"#.into()).unwrap();
        for request in [
            r#"{"bytes":"00","bytes":"ff","mode":0,"family":0}"#,
            r#"{"bytes":"ff","mode":2,"mode":-0,"family":0}"#,
            r#"{"bytes":"ff","mode":0,"family":10,"family":-0}"#,
        ] {
            assert_eq!(super::scenario(request.into()).unwrap(), baseline);
        }
        for request in [
            r#"{"bytes":"ff","mode":-0.0,"family":0}"#,
            r#"{"bytes":"ff","mode":0.0,"family":0}"#,
            r#"{"bytes":"ff","mode":false,"family":0}"#,
            r#"{"bytes":"ff","mode":0,"family":true}"#,
            r#"{"bytes":"ff","mode":0,"family":0,"unknown":0}"#,
        ] {
            assert_eq!(
                super::scenario(request.into()).unwrap(),
                "\"invalid request\""
            );
        }
    }
}
