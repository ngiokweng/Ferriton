//! Shared graph validation and bit-precise dependency selection.
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

mod dependency;
pub use dependency::DependencyOutput;

/// Source definitions that can contribute to a dependency selection.
pub fn is_source(node: &Value) -> bool {
    matches!(
        node["kind"].as_str(),
        Some("entryMemory" | "entryRegister" | "unknownSource" | "memoryFrontier")
    )
}

/// Selected bit ranges and dependency kinds keyed by graph node identity.
pub type DependencySelection = BTreeMap<String, Vec<(u64, u64, &'static str)>>;

type Demand = (String, u64, u64, &'static str);

/// Select value, address and path dependencies from one topologically ordered graph.
pub fn select(
    graph: &[Value],
    root: Option<&str>,
    conditions: &[Value],
    addresses: &[Value],
    formula: bool,
) -> Result<DependencySelection, String> {
    GraphIndex::new(graph)?.select(root, conditions, addresses, formula)
}

/// Validate and index producers once for all roots in this replay.
pub struct GraphIndex<'a> {
    graph: &'a [Value],
    ids: HashMap<String, usize>,
    branches: Vec<String>,
}

impl<'a> GraphIndex<'a> {
    pub fn new(graph: &'a [Value]) -> Result<Self, String> {
        let ids = validated_ids(graph)?;
        let branches = graph
            .iter()
            .filter(|node| node["kind"] == "recordedBranch")
            .map(|node| node["id"].as_str().unwrap().to_owned())
            .collect();
        Ok(Self {
            graph,
            ids,
            branches,
        })
    }

    /// Select dependencies for one root using the validated producer index.
    pub fn select(
        &self,
        root: Option<&str>,
        conditions: &[Value],
        addresses: &[Value],
        formula: bool,
    ) -> Result<DependencySelection, String> {
        let graph = self.graph;
        let ids = &self.ids;
        let mut selected = DependencySelection::new();
        let mut todo = match root {
            Some(id) => vec![(
                id.to_string(),
                0,
                graph[*ids.get(id).ok_or("missing slice root")?]["bitWidth"]
                    .as_u64()
                    .unwrap(),
                "value",
            )],
            None => vec![],
        };
        todo.extend(
            self.branches
                .iter()
                .map(|id| (id.clone(), 0, 1, "recordedBranch")),
        );
        if formula && root.is_some() {
            for guard in conditions.iter().chain(addresses.iter()) {
                let id = guard["root"].as_str().ok_or("invalid guard root")?;
                if ids
                    .get(id)
                    .is_none_or(|index| graph[*index]["bitWidth"] != 1)
                {
                    return Err("invalid guard root".into());
                }
                todo.push((id.to_owned(), 0, 1, "value"));
            }
        }
        let mut work = 0;
        while let Some((id, low, width, dependency)) = todo.pop() {
            work += 1;
            if work > 32768 {
                return Err("slice selection work limit".into());
            }
            let node = &graph[*ids.get(&id).ok_or("missing dependency")?];
            if low + width > node["bitWidth"].as_u64().unwrap() {
                return Err("slice bit range exceeds native definition".into());
            }
            let ranges = selected.entry(id.clone()).or_default();
            if ranges.contains(&(low, width, dependency)) {
                continue;
            }
            ranges.push((low, width, dependency));
            self.expand(node, low, width, dependency, formula, &mut todo)?;
        }
        Ok(selected)
    }

    fn expand(
        &self,
        node: &Value,
        low: u64,
        width: u64,
        dependency: &'static str,
        formula: bool,
        todo: &mut Vec<Demand>,
    ) -> Result<(), String> {
        let graph = self.graph;
        let ids = &self.ids;
        if let Some(addresses) = node["addressInputs"].as_array() {
            todo.extend(addresses.iter().map(|id| {
                (
                    id.as_str().unwrap().to_string(),
                    0,
                    64,
                    if dependency == "recordedBranch" {
                        dependency
                    } else {
                        "addressSelection"
                    },
                )
            }));
        }
        let inputs = node["inputs"].as_array().unwrap();
        let key = |i: usize| inputs[i].as_str().unwrap().to_string();
        let bits = |i: usize| {
            graph[ids[inputs[i].as_str().unwrap()]]["bitWidth"]
                .as_u64()
                .unwrap()
        };
        let meta = |i: usize| {
            graph[ids[inputs[i].as_str().unwrap()]]["value"]
                .as_str()
                .and_then(|s| s.parse::<u64>().ok())
                .ok_or("invalid native AST bit metadata")
        };
        if formula {
            todo.extend((0..inputs.len()).map(|i| (key(i), 0, bits(i), dependency)));
            return Ok(());
        }
        match node["op"].as_str() {
            Some("EXTRACT") if inputs.len() == 3 => {
                let high = meta(0)?;
                let offset = meta(1)?;
                if high < offset || high >= bits(2) || high - offset + 1 != node["bitWidth"] {
                    return Err("invalid native extract width".into());
                }
                todo.extend([
                    (key(0), 0, 0, dependency),
                    (key(1), 0, 0, dependency),
                    (key(2), low + offset, width, dependency),
                ]);
            }
            Some("ZX" | "SX") if inputs.len() == 2 => {
                if bits(1) == 0 || meta(0)?.checked_add(bits(1)) != node["bitWidth"].as_u64() {
                    return Err("invalid native extension width".into());
                }
                todo.push((key(0), 0, 0, dependency));
                if low < bits(1) {
                    todo.push((key(1), low, width.min(bits(1) - low), dependency));
                } else if node["op"] == "SX" {
                    todo.push((key(1), bits(1) - 1, 1, dependency));
                }
            }
            Some("CONCAT") => {
                let mut offset = 0;
                for i in (0..inputs.len()).rev() {
                    let start = low.max(offset);
                    let end = (low + width).min(offset + bits(i));
                    if start < end {
                        todo.push((key(i), start - offset, end - start, dependency));
                    }
                    offset += bits(i);
                }
                if offset != node["bitWidth"] {
                    return Err("invalid native concat width".into());
                }
            }
            _ if matches!(
                node["kind"].as_str(),
                Some("producer" | "entryDefinition" | "memoryRead" | "modeledDefinition")
            ) =>
            {
                todo.extend((0..inputs.len()).map(|i| (key(i), low, width, dependency)))
            }
            _ => todo.extend((0..inputs.len()).map(|i| (key(i), 0, bits(i), dependency))),
        }
        Ok(())
    }
}

/// Validate exact widths and operator arity before evaluation or reconstruction.
pub fn validate_node(
    node: &Value,
    widths: &[u64],
    graph: &[Value],
    ids: &HashMap<String, usize>,
) -> Result<(), String> {
    let width = node["bitWidth"]
        .as_u64()
        .filter(|w| *w <= 512)
        .ok_or("invalid node width")?;
    let inputs = node["inputs"].as_array().ok_or("invalid node inputs")?;
    let meta = |i: usize| {
        inputs
            .get(i)
            .and_then(Value::as_str)
            .and_then(|id| ids.get(id))
            .and_then(|i| graph[*i]["value"].as_str())
            .and_then(|v| v.parse::<u64>().ok())
    };
    let same =
        |count: usize| widths.len() == count && width > 0 && widths.iter().all(|w| *w == width);
    let valid = match node["kind"].as_str() {
        Some("constant") => {
            // Validate decimal literals without converting a wide bitvector through JSON/f64.
            let mut bytes = [0u8; 64];
            let mut overflow = false;
            let literal = node["value"]
                .as_str()
                .filter(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()))
                .ok_or("invalid constant literal")?;
            for digit in literal.bytes() {
                let mut carry = u16::from(digit - b'0');
                for byte in &mut bytes {
                    let value = u16::from(*byte) * 10 + carry;
                    *byte = value as u8;
                    carry = value >> 8;
                }
                overflow |= carry != 0;
            }
            !overflow
                && if width == 0 {
                    node["value"]
                        .as_str()
                        .and_then(|v| v.parse::<u64>().ok())
                        .is_some_and(|v| v <= 512)
                } else {
                    bytes
                        .iter()
                        .enumerate()
                        .all(|(i, b)| i * 8 < width as usize || *b == 0)
                        && (width % 8 == 0 || bytes[(width / 8) as usize] < (1u8 << (width % 8)))
                }
        }
        Some("operation") => match node["op"].as_str().unwrap_or("") {
            "BVADD" | "BVSUB" | "BVMUL" | "BVAND" | "BVOR" | "BVXOR" | "BVNAND" | "BVNOR"
            | "BVXNOR" | "BVUDIV" | "BVUREM" | "BVSDIV" | "BVSREM" | "BVSMOD" | "BVSHL"
            | "BVLSHR" | "BVASHR" => same(2),
            "BVNEG" | "BVNOT" | "BSWAP" => same(1),
            "BVROL" | "BVROR" => {
                same(2)
                    || widths.len() == 2
                        && widths[0] == 0
                        && widths[1] == width
                        && meta(0).is_some()
            }
            "EQUAL" | "BVULT" | "BVULE" | "BVUGT" | "BVUGE" | "BVSLT" | "BVSLE" | "BVSGT"
            | "BVSGE" => width == 1 && widths.len() == 2 && widths[0] > 0 && widths[0] == widths[1],
            "DISTINCT" => {
                width == 1
                    && widths.len() >= 2
                    && widths[0] > 0
                    && widths.iter().all(|w| *w == widths[0])
            }
            "LAND" | "LOR" | "LXOR" | "IFF" => {
                width == 1 && widths.len() >= 2 && widths.iter().all(|w| *w == 1)
            }
            "LNOT" => width == 1 && widths == [1],
            "ITE" => {
                widths.len() == 3 && widths[0] == 1 && widths[1] == width && widths[2] == width
            }
            "EXTRACT" => {
                widths.len() == 3
                    && widths[0] == 0
                    && widths[1] == 0
                    && meta(0)
                        .zip(meta(1))
                        .is_some_and(|(hi, lo)| hi >= lo && hi < widths[2] && hi - lo + 1 == width)
            }
            "ZX" | "SX" => {
                widths.len() == 2
                    && widths[0] == 0
                    && widths[1] > 0
                    && meta(0).and_then(|n| n.checked_add(widths[1])) == Some(width)
            }
            "CONCAT" => {
                widths.len() >= 2
                    && widths.iter().all(|w| *w > 0)
                    && widths.iter().sum::<u64>() == width
            }
            _ => false,
        },
        Some("producer" | "entryDefinition" | "memoryRead") => widths == [width] && width > 0,
        Some("entryRegister" | "entryMemory" | "unknownSource" | "memoryFrontier") => {
            widths.is_empty() && width > 0
        }
        Some("recordedBranch") => width == 1 && (widths.is_empty() || widths == [1]),
        _ => false,
    };
    if !valid {
        return Err("invalid formula operator/literal bitvector shape".into());
    }
    Ok(())
}

/// Reject malformed or cyclic definitions before any graph traversal or evaluation.
pub fn validate(graph: &[Value]) -> Result<(), String> {
    validated_ids(graph).map(|_| ())
}

fn validated_ids(graph: &[Value]) -> Result<HashMap<String, usize>, String> {
    let mut ids = HashMap::<String, usize>::new();
    if graph.len() > 8192 {
        return Err("graph node budget exceeded".into());
    }
    for (index, node) in graph.iter().enumerate() {
        let id = node["id"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or("missing node identity")?;
        if ids.contains_key(id) {
            return Err("duplicate node identity".into());
        }
        let inputs = node["inputs"].as_array().ok_or("invalid node inputs")?;
        let mut widths = Vec::new();
        for input in inputs {
            let prior = *ids
                .get(input.as_str().ok_or("invalid input identity")?)
                .ok_or("missing or forward dependency")?;
            widths.push(
                graph[prior]["bitWidth"]
                    .as_u64()
                    .ok_or("invalid dependency width")?,
            );
        }
        if let Some(addresses) = node.get("addressInputs") {
            for input in addresses.as_array().ok_or("invalid address dependencies")? {
                let prior = *ids
                    .get(input.as_str().ok_or("invalid address identity")?)
                    .ok_or("missing address dependency")?;
                if graph[prior]["bitWidth"] != 64 {
                    return Err("invalid address width".into());
                }
            }
        }
        validate_node(node, &widths, graph, &ids)?;
        ids.insert(id.to_owned(), index);
    }
    Ok(ids)
}

/// Classify output dependencies as definite, possible or absent in the recorded interval.
/// Unknown effects preserve possible influence even when no native read set was available.
pub fn influence(
    graph: &[Value],
    registers: &[String],
    memory: &[String],
    deadline: std::time::Instant,
) -> Result<Value, String> {
    use serde_json::json;
    let ctx = crate::new_context();
    let aliases = registers
        .iter()
        .map(|name| {
            crate::replay::register_values(&ctx, name, &json!("0"))?
                .into_iter()
                .map(|(register, _)| {
                    Ok((
                        ctx.parent_register(&register)?.get_name(),
                        u64::from(register.get_low()),
                        u64::from(register.get_bit_size()),
                    ))
                })
                .collect::<Result<Vec<_>, String>>()
        })
        .collect::<Result<Vec<_>, String>>()?
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
    let index = GraphIndex::new(graph)?;
    let mut sources = HashMap::<String, Vec<(u64, u64)>>::new();
    for node in graph {
        let Some(id) = node["id"].as_str() else {
            return Err("missing source identity".into());
        };
        if node["kind"] == "entryRegister" {
            for (canonical, low, width) in &aliases {
                if node["register"] == *canonical {
                    sources.entry(id.into()).or_default().push((*low, *width));
                }
            }
        }
        if node["kind"] == "entryMemory" {
            let location = crate::wire::address(&node["address"])?;
            for range in memory {
                let (start, size) = range.split_once(':').ok_or("invalid memory source")?;
                let start = crate::wire::address(&json!(start))?;
                let size = crate::wire::address(&json!(size))?;
                if location >= start && u128::from(location) < u128::from(start) + u128::from(size)
                {
                    sources.entry(id.into()).or_default().push((0, 8));
                }
            }
        }
    }
    let mut outputs = Vec::new();
    let mut cache = HashMap::new();
    let has_sources = !registers.is_empty() || !memory.is_empty();
    let mut branch_unknown = false;
    if has_sources {
        for branch in &index.branches {
            let demand = (branch.clone(), 0, 1, "recordedBranch");
            branch_unknown |= index
                .influence_of(demand, &sources, &mut cache, deadline)?
                .unknown;
        }
    }
    for node in graph.iter().filter(|n| {
        n["kind"] == "producer" && (n["register"].is_string() || n["memoryAccess"].is_object())
    }) {
        let demand = (
            node["id"].as_str().unwrap().to_owned(),
            0,
            node["bitWidth"].as_u64().unwrap(),
            "value",
        );
        let result = index.influence_of(demand, &sources, &mut cache, deadline)?;
        let definite = result.definite;
        let possible = has_sources && (branch_unknown || result.unknown);
        outputs.push(json!({"nodeId":node["id"],"executionId":node["executionId"],"register":node["register"],"memoryAccess":node["memoryAccess"],"influence":if definite{"definite"}else if possible{"possible"}else{"none"}}));
    }
    Ok(json!({"schemaVersion":2,"outputs":outputs}))
}

#[derive(Clone, Copy, Default)]
struct Influence {
    definite: bool,
    unknown: bool,
}

impl GraphIndex<'_> {
    // Postorder traversal without recursion. A result is reusable only for the
    // same bit range and dependency kind under this call's source selection.
    fn influence_of(
        &self,
        root: Demand,
        sources: &HashMap<String, Vec<(u64, u64)>>,
        cache: &mut HashMap<Demand, Influence>,
        deadline: std::time::Instant,
    ) -> Result<Influence, String> {
        // A different extraction range can create a distinct entry at every
        // ancestor. Bound retention across outputs as well as per-root work.
        if cache.len() >= 32768 {
            cache.clear();
        }
        let mut todo = vec![root];
        let mut parents = Vec::new();
        let mut result = Influence::default();
        let mut work = 0;
        while let Some(demand) = todo.pop() {
            work += 1;
            if work > 32768 {
                return Err("slice selection work limit".into());
            }
            if work % 256 == 1 && std::time::Instant::now() >= deadline {
                return Err("analysis_budget: influence selection time".into());
            }
            if let Some(hit) = cache.get(&demand) {
                result.definite |= hit.definite;
                result.unknown |= hit.unknown;
            } else {
                let (id, low, width, kind) = &demand;
                let node = &self.graph[self.ids[id]];
                if low + width > node["bitWidth"].as_u64().unwrap() {
                    return Err("slice bit range exceeds native definition".into());
                }
                let children = todo.len();
                self.expand(node, *low, *width, kind, false, &mut todo)?;
                let local = Influence {
                    definite: *kind == "value"
                        && sources.get(id).is_some_and(|ranges| {
                            ranges
                                .iter()
                                .any(|(start, len)| *low < start + len && *start < low + width)
                        }),
                    unknown: matches!(
                        node["kind"].as_str(),
                        Some("unknownSource" | "memoryFrontier")
                    ),
                };
                parents.push((children, demand, result));
                result = local;
            }
            // All children above this stack offset have contributed their flags.
            while parents
                .last()
                .is_some_and(|(base, _, _)| *base == todo.len())
            {
                let (_, key, parent) = parents.pop().unwrap();
                if cache.len() < 32768 {
                    cache.insert(key, result);
                }
                result.definite |= parent.definite;
                result.unknown |= parent.unknown;
            }
        }
        Ok(result)
    }
}
