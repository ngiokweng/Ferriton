//! Native Ferriton analysis shared by desktop, MCP and the Python SDK.

mod models;
mod replay;
mod symbolic;

pub const MEMORY_MODEL: &str = "aarch64-virtual-el0-v2";

/// Create an AArch64 virtual replay context with live EL0 controls and sparse zero-filled memory.
pub fn new_context() -> ferriton::ArmContext {
    let mut context = ferriton::ArmContext::new();
    context.set_architecture(ferriton::Architecture::Aarch64);
    context.set_aarch64_memory_model(ferriton::Aarch64MemoryModel::El0);
    context
}

use serde_json::Value;
use std::{path::Path, sync::atomic::AtomicBool, time::Instant};

#[cfg(any(test, feature = "native-test-hooks"))]
type Hook = dyn Fn(&str, &mut Value, &AtomicBool, Instant) -> Result<(), String> + Send + Sync;

/// A per-run injection seam for producer and result-verification behavior tests.
#[cfg(any(test, feature = "native-test-hooks"))]
#[derive(Clone)]
pub struct NativeHook(std::sync::Arc<Hook>);
#[cfg(any(test, feature = "native-test-hooks"))]
impl std::fmt::Debug for NativeHook {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("NativeHook")
    }
}
#[cfg(any(test, feature = "native-test-hooks"))]
impl NativeHook {
    pub fn new(
        hook: impl Fn(&str, &mut Value, &AtomicBool, Instant) -> Result<(), String>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        Self(std::sync::Arc::new(hook))
    }
}
#[cfg(any(test, feature = "native-test-hooks"))]
thread_local! { static TEST_HOOK:std::cell::RefCell<Option<NativeHook>>=const {std::cell::RefCell::new(None)}; }

/// Scope a test producer injection to its calling worker, including nested work.
#[cfg(any(test, feature = "native-test-hooks"))]
pub fn with_test_hook<T>(hook: Option<NativeHook>, work: impl FnOnce() -> T) -> T {
    struct Restore(Option<NativeHook>);
    impl Drop for Restore {
        fn drop(&mut self) {
            TEST_HOOK.with(|slot| *slot.borrow_mut() = self.0.take());
        }
    }
    let _restore = Restore(TEST_HOOK.with(|slot| slot.replace(hook)));
    work()
}

/// Invoke a run's test injection without retaining a thread-local borrow across callbacks.
#[cfg(any(test, feature = "native-test-hooks"))]
pub fn test_hook(
    stage: &str,
    value: &mut Value,
    cancelled: &AtomicBool,
    deadline: Instant,
) -> Result<(), String> {
    TEST_HOOK
        .with(|slot| slot.borrow().clone())
        .map_or(Ok(()), |hook| (hook.0)(stage, value, cancelled, deadline))
}

/// Load bounded declarative producer faults for the opt-in native acceptance build.
#[cfg(feature = "native-test-hooks")]
pub fn file_test_hook(path: std::path::PathBuf) -> NativeHook {
    NativeHook::new(move |stage, value, cancelled, deadline| {
        if !path.is_file() {
            return Ok(());
        }
        let config: Value =
            serde_json::from_slice(&std::fs::read(&path).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        for rule in config["rules"]
            .as_array()
            .ok_or("native test control requires rules")?
        {
            if rule["stage"].as_str() != Some(stage) {
                continue;
            }
            if rule["match"]
                .as_object()
                .is_some_and(|fields| fields.iter().any(|(key, expected)| value[key] != *expected))
            {
                continue;
            }
            if rule["armed"]
                .as_str()
                .is_some_and(|file| !Path::new(file).exists())
            {
                continue;
            }
            let marker = rule["marker"].as_str().map(Path::new);
            if rule["once"].as_bool() == Some(true) && marker.is_some_and(Path::exists) {
                continue;
            }
            if let Some(marker) = marker {
                std::fs::write(
                    marker,
                    serde_json::json!({"pid":std::process::id(),"stage":stage,"value":value})
                        .to_string(),
                )
                .map_err(|e| e.to_string())?;
            }
            if rule["action"] == "hold" {
                let stop = Instant::now()
                    + std::time::Duration::from_millis(
                        rule["millis"].as_u64().unwrap_or(60_000).min(60_000),
                    );
                while !cancelled.load(std::sync::atomic::Ordering::Acquire)
                    && Instant::now() < deadline
                    && Instant::now() < stop
                {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                std::thread::sleep(std::time::Duration::from_millis(
                    rule["releaseMillis"].as_u64().unwrap_or(0).min(1000),
                ));
                return Err(if cancelled.load(std::sync::atomic::Ordering::Acquire) {
                    "cancelled: native producer cancelled"
                } else {
                    "deadline: native test gate reached deadline"
                }
                .into());
            }
            if let Some(error) = rule["error"].as_str() {
                return Err(error.into());
            }
            if let Some(patch) = rule["patch"].as_object() {
                for (key, item) in patch {
                    value[key] = item.clone();
                }
            }
            if stage == "result-file" {
                let output = Path::new(value["path"].as_str().ok_or("native result path missing")?);
                let mut rows = std::fs::read_to_string(output)
                    .map_err(|e| e.to_string())?
                    .lines()
                    .map(serde_json::from_str::<Value>)
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|e| e.to_string())?;
                if rule["truncateFooter"] == true {
                    rows.pop();
                }
                if let Some(patch) = rule["headerPatch"].as_object() {
                    for (key, item) in patch {
                        rows[0][key] = item.clone();
                    }
                }
                if let Some(patch) = rule["summaryPatch"].as_object()
                    && let Some(row) = rows.last_mut()
                {
                    for (key, item) in patch {
                        row[key] = item.clone();
                    }
                }
                let mut bytes = Vec::new();
                for row in rows {
                    serde_json::to_writer(&mut bytes, &row).map_err(|e| e.to_string())?;
                    bytes.push(b'\n');
                }
                std::fs::write(output, bytes).map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    })
}

/// Replay a frozen interval from an NDJSON file with native cancellation and progress callbacks.
pub fn run(
    input: &Path,
    output: &Path,
    settings: &RunSettings,
    cancelled: &AtomicBool,
    deadline: Instant,
    identity: &Value,
    progress: &dyn Fn(Value),
) -> Result<(), String> {
    replay::run(
        input, output, settings, cancelled, deadline, identity, progress,
    )
}

/// Stream pre-built header and ordered instruction/boundary records directly into replay,
/// writing result NDJSON to `output` without any intermediate input file.
/// Returns the canonical `inputSha256` computed during replay when the stream completes.
#[allow(clippy::too_many_arguments)]
pub fn run_records(
    header: Value,
    records: &mut impl FnMut() -> Result<Option<Value>, String>,
    output: &Path,
    settings: &RunSettings,
    cancelled: &AtomicBool,
    deadline: Instant,
    identity: &Value,
    progress: &dyn Fn(Value),
) -> Result<Option<String>, String> {
    replay::run_records(
        header, records, output, settings, cancelled, deadline, identity, progress,
    )
}

/// Stream a bounded slice `[start..=end]` directly from a `TraceSource` into `output`,
/// without writing or re-parsing an intermediate NDJSON input file.
#[allow(clippy::too_many_arguments)]
pub fn run_source<S: TraceSource>(
    source: &S,
    start: usize,
    end: usize,
    output: &Path,
    settings: &RunSettings,
    cancelled: &AtomicBool,
    deadline: Instant,
    identity: &Value,
    progress: &dyn Fn(Value),
) -> Result<Option<String>, String> {
    replay::run_source(
        source, start, end, output, settings, cancelled, deadline, identity, progress,
    )
}

/// Reconstruct and solve a saved formula directly in the Rust core.
pub fn solve_saved(
    document: &Value,
    cancelled: &AtomicBool,
    deadline: Instant,
    identity: &Value,
) -> Result<Value, String> {
    symbolic::solve_saved(document, cancelled, deadline, identity)
}

/// Check a frozen model against its recorded observations without executing Python.
pub fn check_model(
    document: &Value,
    cancelled: &AtomicBool,
    deadline: Instant,
) -> Result<Value, String> {
    symbolic::check_model(document, cancelled, deadline)
}

pub mod request;
pub mod wire;
pub use request::*;

pub mod trace;
pub use trace::{NdjsonTrace, TraceSource};
mod batch;
mod formula;
mod session;
pub use batch::BatchArtifact;
pub use formula::{FormulaControl, FormulaFormat, FormulaOperation, ImmutableFormula};
pub use session::{AnalysisArtifact, AnalysisSession, ExplainOptions, Target};

pub mod bitvector;
pub mod graph;
mod path_model;
pub use path_model::PathModel;

mod opaque;
pub use opaque::validate_opaque_calls;

pub mod presentation;
pub mod scope;

pub mod validation;

pub mod source_policy;
