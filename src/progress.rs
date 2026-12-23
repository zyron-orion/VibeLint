//! Thread-local progress reporting for long-running scans and archive work.
//!
//! CLI, MCP and library callers normally run without a reporter. The desktop
//! worker installs a reporter inside its blocking job and forwards events to
//! the UI. Events are advisory: failing to report never fails a scan.

use std::cell::RefCell;
use std::sync::Arc;

/// One progress update. `phase` is a stable machine-readable key; `path` is
/// always workspace-relative (never a temporary extraction path).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ProgressEvent {
    pub phase: String,
    pub current: u64,
    pub total: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// Milliseconds since the scan phase started, when measured.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub elapsed_ms: Option<u64>,
    /// Estimated seconds remaining from the current processing rate.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub eta_seconds: Option<u64>,
    /// Current processing rate in files per second.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub files_per_second: Option<f64>,
}

pub type Reporter = Arc<dyn Fn(ProgressEvent) + Send + Sync>;

thread_local! {
    static REPORTER: RefCell<Option<Reporter>> = const { RefCell::new(None) };
}

/// Installs a reporter on the current thread until the returned guard drops.
pub struct Scope(Option<Reporter>);

impl Drop for Scope {
    fn drop(&mut self) {
        let previous = self.0.take();
        REPORTER.with(|slot| {
            *slot.borrow_mut() = previous;
        });
    }
}

pub fn enter(reporter: Reporter) -> Scope {
    let previous = REPORTER.with(|slot| slot.borrow_mut().replace(reporter));
    Scope(previous)
}

pub fn emit(phase: &str, current: u64, total: Option<u64>, path: Option<&str>) {
    emit_event(ProgressEvent {
        phase: phase.to_string(),
        current,
        total,
        path: path.map(str::to_string),
        message: None,
        elapsed_ms: None,
        eta_seconds: None,
        files_per_second: None,
    });
}

pub fn emit_measured(
    phase: &str,
    current: u64,
    total: Option<u64>,
    path: Option<&str>,
    elapsed_ms: u64,
    files_per_second: Option<f64>,
) {
    let eta_seconds = match (total, files_per_second) {
        (Some(total), Some(rate)) if rate > 0.0 && total > current => {
            Some(((total - current) as f64 / rate).ceil() as u64)
        }
        (Some(total), Some(_)) if total <= current => Some(0),
        _ => None,
    };
    emit_event(ProgressEvent {
        phase: phase.to_string(),
        current,
        total,
        path: path.map(str::to_string),
        message: None,
        elapsed_ms: Some(elapsed_ms),
        eta_seconds,
        files_per_second,
    });
}

pub fn emit_message(phase: &str, message: &str) {
    emit_event(ProgressEvent {
        phase: phase.to_string(),
        current: 0,
        total: None,
        path: None,
        message: Some(message.to_string()),
        elapsed_ms: None,
        eta_seconds: None,
        files_per_second: None,
    });
}

fn emit_event(event: ProgressEvent) {
    let reporter = REPORTER.with(|slot| slot.borrow().clone());
    if let Some(reporter) = reporter {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| reporter(event)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn reporter_receives_events_and_scope_is_restored() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = seen.clone();
        {
            let _scope = enter(Arc::new(move |event| sink.lock().unwrap().push(event)));
            emit("reading", 2, Some(10), Some("src/main.rs"));
            emit_message("analyzing", "batch 1");
        }
        emit("reading", 3, Some(10), None);
        let events = seen.lock().unwrap();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].phase, "reading");
        assert_eq!(events[0].current, 2);
        assert_eq!(events[1].message.as_deref(), Some("batch 1"));
    }
}
