//! Complete source evidence projections shared by live results and portable readers.

use crate::wire::{address, settings_digest};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
const ORIGINAL_SOURCE_LIMIT: usize = 256;
fn unsigned(text: &str) -> Result<u128, String> {
    u128::try_from(crate::bitvector::number(&json!(text), 128)?).map_err(|e| e.to_string())
}
use std::collections::{BTreeMap, BTreeSet};

/// Evidence filters intersect within a selector; disjoint address ranges are a union.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Selector {
    source_ids: Option<Vec<String>>,
    kind: Option<String>,
    address_ranges: Option<Vec<crate::MemoryRange>>,
    first_read_site: Option<String>,
}

/// A requested parameter/frozen policy over exact sources selected by recorded evidence.
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    selector: Selector,
    policy: String,
}

/// Check a validated selector range, preserving an exclusive end at 2^64.
fn range_contains_address(range: &crate::MemoryRange, value: &Value) -> bool {
    let start = unsigned(&range.address).unwrap();
    let size = unsigned(&range.size).unwrap();
    address(value).is_ok_and(|a| (a as u128) >= start && (a as u128) < start + size)
}

impl Selector {
    fn matches(&self, row: &Value) -> Result<bool, String> {
        let mut matched = self
            .source_ids
            .as_ref()
            .is_none_or(|ids| ids.iter().any(|id| row["sourceId"] == *id));
        matched &= self.kind.as_ref().is_none_or(|kind| row["kind"] == *kind);
        if let Some(ranges) = &self.address_ranges {
            matched &= row["kind"] == "entryMemory"
                && ranges
                    .iter()
                    .any(|range| range_contains_address(range, &row["address"]));
        }
        if let Some(site) = &self.first_read_site {
            matched &= row["kind"] == "entryMemory"
                && address(&row["absoluteAddress"]).ok() == Some(address(&json!(site))?);
        }
        Ok(matched)
    }
}

/// An immutable selected source universe; equal observations never merge identities.
#[derive(Clone)]
pub struct Catalog {
    pub rows: Vec<Value>,
    pub revision: String,
    pub graph: Value,
    pub guards_sha256: String,
}

impl Catalog {
    /// Bind independent observations, evidence and requested policies without native node IDs.
    pub fn universe_digest(&self, policies: Option<&BTreeMap<String, String>>) -> String {
        let rows: BTreeMap<_, _> = self
            .rows
            .iter()
            .map(|row| {
                let id = row["sourceId"].as_str().unwrap();
                let mut source = row.clone();
                source.as_object_mut().unwrap().remove("id");
                if let Some(policies) = policies {
                    source["policy"] =
                        json!(policies.get(id).map(String::as_str).unwrap_or("parameter"));
                }
                (id, source)
            })
            .collect();
        settings_digest(&json!(rows))
    }

    /// Resolve rules into exact source IDs and policy differences without mutating a result.
    pub fn plan(
        &self,
        rules: Vec<Rule>,
        prior: &BTreeMap<String, String>,
    ) -> Result<Value, String> {
        let mut diagnostics = Vec::new();
        if rules.len() > 64 {
            diagnostics.push(json!({"code":"ruleLimit","actual":rules.len(),"limit":64}));
        }
        let mut chosen: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut unmatched = Vec::new();
        for (index, rule) in rules.iter().enumerate() {
            if !["parameter", "frozen"].contains(&rule.policy.as_str()) {
                return Err("invalid_argument: policy must be parameter or frozen".into());
            }
            if rule
                .selector
                .source_ids
                .as_ref()
                .is_some_and(|ids| ids.len() > 256 || ids.iter().any(|id| id.len() > 32))
                || rule
                    .selector
                    .address_ranges
                    .as_ref()
                    .is_some_and(|ranges| ranges.len() > 64)
                || rule
                    .selector
                    .kind
                    .as_ref()
                    .is_some_and(|kind| !["entryMemory", "entryRegister"].contains(&kind.as_str()))
            {
                return Err(
                    "invalid_argument: selector exceeds source/range limits or has an unknown kind"
                        .into(),
                );
            }
            for range in rule.selector.address_ranges.iter().flatten() {
                let start = unsigned(&range.address)?;
                let size = unsigned(&range.size)?;
                if size == 0 || start > u64::MAX as u128 || size > (1u128 << 64) - start {
                    return Err(
                        "invalid_argument: source address range must be nonempty and fit u64"
                            .into(),
                    );
                }
            }
            if let Some(site) = &rule.selector.first_read_site {
                address(&json!(site))?;
            }
            let selected: Vec<_> = self
                .rows
                .iter()
                .map(|row| Ok((row, rule.selector.matches(row)?)))
                .collect::<Result<Vec<_>, String>>()?
                .into_iter()
                .filter_map(|(row, hit)| hit.then_some(row))
                .collect();
            if let Some(ids) = &rule.selector.source_ids {
                let missing: Vec<_> = ids
                    .iter()
                    .filter(|id| !selected.iter().any(|row| row["sourceId"] == id.as_str()))
                    .collect();
                if !missing.is_empty() {
                    unmatched.push(json!({"ruleIndex":index,"sourceIds":missing}));
                }
            } else if selected.is_empty() {
                unmatched.push(json!({"ruleIndex":index,"selector":rule.selector}));
            }
            if let Some(ranges) = &rule.selector.address_ranges {
                let missing: Vec<_> = ranges
                    .iter()
                    .filter(|range| {
                        !selected
                            .iter()
                            .any(|row| range_contains_address(range, &row["address"]))
                    })
                    .collect();
                if !missing.is_empty() {
                    unmatched.push(json!({"ruleIndex":index,"addressRanges":missing}));
                }
            }
            for row in selected {
                chosen
                    .entry(
                        row["sourceId"]
                            .as_str()
                            .ok_or("invalid source identity")?
                            .into(),
                    )
                    .or_default()
                    .insert(rule.policy.clone());
            }
        }
        let mut policies = prior.clone();
        let mut differences = Vec::new();
        let mut conflicts = Vec::new();
        for (id, requests) in &chosen {
            if requests.len() > 1 {
                conflicts.push(json!({"sourceId":id,"policies":requests}));
                continue;
            }
            let after = requests.first().unwrap();
            let row = self.rows.iter().find(|row| row["sourceId"] == *id).unwrap();
            if row["policy"] != *after {
                differences.push(json!({"sourceId":id,"before":row["policy"],"after":after,"value":row["value"]}));
            }
            policies.insert(id.clone(), after.clone());
        }
        if policies.len() > ORIGINAL_SOURCE_LIMIT {
            diagnostics.push(
                json!({"code":"policyLimit","actual":policies.len(),"limit":ORIGINAL_SOURCE_LIMIT}),
            );
        }
        if self.rows.len() > ORIGINAL_SOURCE_LIMIT {
            diagnostics.push(json!({"code":"sourceLimit","actual":self.rows.len(),"limit":ORIGINAL_SOURCE_LIMIT}));
        }
        Ok(
            json!({"sourceIds":chosen.keys().collect::<Vec<_>>(),"differences":differences,"unmatched":unmatched,
            "conflicts":conflicts,"diagnostics":diagnostics,"applicable":conflicts.is_empty() && diagnostics.is_empty() && !chosen.is_empty(),
            "policies":policies,"limits":{"rules":64,"policySources":ORIGINAL_SOURCE_LIMIT,"pageRows":128,"pageBytes":240*1024}}),
        )
    }

    /// Page original source nodes or evidence groups within 128 rows and 240 KiB.
    pub fn page(&self, group: Option<&str>, offset: usize, limit: usize) -> Result<Value, String> {
        if !(1..=128).contains(&limit) {
            return Err("invalid_argument: source page limit must be 1..128".into());
        }
        let rows = match group {
            Some(by) => self.groups(by)?,
            None => self.rows.clone(),
        };
        let mut page = crate::presentation::bounded_rows(rows, offset, limit, "nodes")?;
        page["revision"] = json!(self.revision);
        page["graphSha256"] = self.graph.clone();
        page["sourceCount"] = json!(self.rows.len());
        page["limits"] =
            json!({"pageRows":128,"pageBytes":240*1024,"policySources":ORIGINAL_SOURCE_LIMIT});
        Ok(page)
    }

    fn groups(&self, by: &str) -> Result<Vec<Value>, String> {
        let mut groups: BTreeMap<String, Vec<&Value>> = BTreeMap::new();
        if by == "address" {
            let mut memory: Vec<_> = self
                .rows
                .iter()
                .filter(|n| n["kind"] == "entryMemory")
                .map(|n| Ok((address(&n["address"])? as u128, n)))
                .collect::<Result<_, String>>()?;
            memory.sort_by_key(|(a, _)| *a);
            let mut ranges: Vec<Value> = Vec::new();
            let mut start = 0;
            while start < memory.len() {
                let mut end = start + 1;
                while end < memory.len() && memory[end].0 == memory[end - 1].0 + 1 {
                    end += 1;
                }
                let first = memory[start].0;
                ranges.push(json!({"key":format!("0x{first:x}:{}", end-start), "count":end-start,
                    "addressRange":{"address":format!("0x{first:x}"),"size":(end-start).to_string()},
                    "sourceIds":memory[start..end].iter().map(|(_, n)| &n["sourceId"]).collect::<Vec<_>>() }));
                start = end;
            }
            return Ok(ranges);
        }
        for row in &self.rows {
            let key = match by {
                "kind" => row["kind"].as_str().unwrap_or("unknown").to_string(),
                "firstRead" => {
                    if row["kind"] == "entryMemory" {
                        row["absoluteAddress"]
                            .as_str()
                            .unwrap_or("unknown")
                            .to_string()
                    } else {
                        format!("entry:{}", row["executionId"].as_str().unwrap_or("unknown"))
                    }
                }
                _ => {
                    return Err(
                        "invalid_argument: group_by must be kind, address or firstRead".into(),
                    );
                }
            };
            groups.entry(key).or_default().push(row);
        }
        Ok(groups
            .into_iter()
            .map(|(key, rows)| {
                json!({"key":key,"count":rows.len(),
            "sourceIds":rows.iter().map(|n| &n["sourceId"]).collect::<Vec<_>>() })
            })
            .collect())
    }
}
