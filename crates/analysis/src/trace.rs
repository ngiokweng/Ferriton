//! Bounded storage adapters for recorded execution evidence.

use crate::wire;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs::File,
    io::{BufRead, BufReader, Read, Seek, SeekFrom},
    path::Path,
};

/// Storage-independent ordered evidence. Positions identify records, never code addresses.
pub trait TraceSource {
    /// Return the immutable architecture and initial observations.
    fn header(&self) -> Result<Value, String>;
    /// Return the number of instruction and external-event records.
    fn record_count(&self) -> usize;
    /// Locate one dynamic execution, including repeated code addresses.
    fn execution_position(&self, execution: &str) -> Result<usize, String>;
    /// Read at most `count` records and `max_bytes` encoded bytes in storage order.
    /// Return a nonempty prefix or a `trace_read_budget` error for an oversized batch.
    fn read_records(
        &self,
        start: usize,
        count: usize,
        max_bytes: usize,
    ) -> Result<Vec<Value>, String>;
}

/// Seekable NDJSON adapter with a bounded position index and verified input seal.
pub struct NdjsonTrace {
    file: std::sync::Mutex<File>,
    header: Value,
    offsets: Vec<(u64, usize)>,
    executions: HashMap<String, usize>,
}

impl NdjsonTrace {
    /// Open and verify a trace, rejecting duplicate keys, truncated data and corrupt seals.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, String> {
        let file = File::open(path).map_err(|e| e.to_string())?;
        let mut reader = BufReader::new(file.try_clone().map_err(|e| e.to_string())?);
        let mut raw = Vec::new();
        read_line(&mut reader, &mut raw)?;
        let header = wire::decode(&raw)?;
        if header["type"] != "header"
            || header["format"] != "nggtui2-analysis-input"
            || header["schemaVersion"] != 1
        {
            return Err("schema_version: unsupported trace interchange".into());
        }
        let mut digest = Sha256::new();
        digest.update(&raw);
        let mut offset = raw.len() as u64;
        let mut offsets = Vec::new();
        let mut executions = HashMap::new();
        let mut instructions = 0;
        let mut last = Value::Null;
        loop {
            read_line(&mut reader, &mut raw)?;
            let row = wire::decode(&raw)?;
            if row["type"] == "summary" {
                if row["recordCount"] != offsets.len()
                    || row["instructionCount"] != instructions
                    || row["lastExecutionId"] != last
                    || row["sha256"] != format!("{:x}", digest.finalize())
                {
                    return Err("digest_mismatch: trace completion seal differs".into());
                }
                if reader.read(&mut [0]).map_err(|e| e.to_string())? != 0 {
                    return Err("trailing_data: bytes follow trace seal".into());
                }
                break;
            }
            if row["sequence"] != offsets.len() {
                return Err("record_order: noncontiguous sequence".into());
            }
            if offsets.len() >= 1_000_000 {
                return Err("trace_index_budget: too many records".into());
            }
            if row["type"] == "instruction" {
                let id = wire::canonical_id(&row["executionId"])?;
                if executions.insert(id.to_string(), offsets.len()).is_some() {
                    return Err("record_order: duplicate execution".into());
                }
                instructions += 1;
                last = row["executionId"].clone();
            } else if row["type"] != "boundary" {
                return Err("invalid_record: expected instruction or boundary".into());
            }
            offsets.push((offset, raw.len()));
            offset += raw.len() as u64;
            digest.update(&raw);
        }
        Ok(Self {
            file: std::sync::Mutex::new(file),
            header,
            offsets,
            executions,
        })
    }
}

fn read_line(reader: &mut impl BufRead, raw: &mut Vec<u8>) -> Result<(), String> {
    raw.clear();
    reader
        .take(4 * 1024 * 1024 + 1)
        .read_until(b'\n', raw)
        .map_err(|e| e.to_string())?;
    if raw.last() != Some(&b'\n') || raw.len() > 4 * 1024 * 1024 {
        return Err("input_truncated: missing or oversized NDJSON line".into());
    }
    Ok(())
}

impl TraceSource for NdjsonTrace {
    fn header(&self) -> Result<Value, String> {
        Ok(self.header.clone())
    }
    fn record_count(&self) -> usize {
        self.offsets.len()
    }
    fn execution_position(&self, execution: &str) -> Result<usize, String> {
        self.executions
            .get(execution)
            .copied()
            .ok_or_else(|| "execution_missing: dynamic execution absent".into())
    }
    fn read_records(
        &self,
        start: usize,
        count: usize,
        max_bytes: usize,
    ) -> Result<Vec<Value>, String> {
        let end = start
            .checked_add(count)
            .filter(|end| *end <= self.offsets.len())
            .ok_or("invalid_interval")?;
        let total = self.offsets[start..end]
            .iter()
            .try_fold(0usize, |sum, (_, n)| sum.checked_add(*n))
            .ok_or("trace_read_budget")?;
        if total > max_bytes {
            return Err("trace_read_budget: requested evidence exceeds byte allowance".into());
        }
        if count == 0 {
            return Ok(Vec::new());
        }
        // Cloned file handles share their seek position. Keep the seek and
        // contiguous read together, and release the lock before decoding.
        let mut bytes = vec![0; total];
        {
            let mut file = self.file.lock().map_err(|_| "trace file lock poisoned")?;
            file.seek(SeekFrom::Start(self.offsets[start].0))
                .map_err(|e| e.to_string())?;
            file.read_exact(&mut bytes).map_err(|e| e.to_string())?;
        }
        let mut rows = Vec::with_capacity(count);
        let mut remaining = bytes.as_slice();
        for &(_, size) in &self.offsets[start..end] {
            let (line, rest) = remaining.split_at(size);
            rows.push(wire::decode(line)?);
            remaining = rest;
        }
        Ok(rows)
    }
}
