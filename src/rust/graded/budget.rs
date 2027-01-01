//! A wall-clock budget for the generic graded-letter converter.
//!
//! Some deep BTBMS terms make the converter's search explode. Rather than
//! freezing the page, a conversion that runs past its budget aborts with an
//! error and reports that it timed out, so the caller can keep showing the
//! last term that did convert.

use std::cell::Cell;

/// How long one conversion may run before it is abandoned, in milliseconds.
pub(crate) const BUDGET_MS: f64 = 500.0;

#[cfg(target_arch = "wasm32")]
mod clock {
    use wasm_bindgen::prelude::wasm_bindgen;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = performance, js_name = now)]
        fn performance_now() -> f64;
    }

    pub(super) fn now_ms() -> f64 {
        performance_now()
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod clock {
    thread_local! {
        static ORIGIN: std::time::Instant = std::time::Instant::now();
    }

    pub(super) fn now_ms() -> f64 {
        ORIGIN.with(|o| o.elapsed().as_secs_f64() * 1000.0)
    }
}

thread_local! {
    static DEADLINE: Cell<Option<f64>> = Cell::new(None);
    static TICKS: Cell<u32> = Cell::new(0);
    static ABORTED: Cell<bool> = Cell::new(false);
}

/// Clears the timed-out marker before a new top-level conversion.
pub(crate) fn reset() {
    ABORTED.with(|a| a.set(false));
}

/// Whether the current (or just-finished) conversion ran out of time.
pub(crate) fn aborted() -> bool {
    ABORTED.with(|a| a.get())
}

/// Marks the current conversion as timed out, used when a failed term is
/// answered from a memo instead of running the converter again.
pub(crate) fn mark_aborted() {
    ABORTED.with(|a| a.set(true));
}

/// Runs `f` with a deadline of `ms` milliseconds (or the enclosing deadline,
/// whichever is sooner), restoring the previous deadline afterwards.
pub(crate) fn with_budget<T>(
    ms: f64,
    f: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    let deadline = clock::now_ms() + ms;
    let prev = DEADLINE.with(|d| {
        let old = d.get();
        let chosen = match old {
            Some(old) if old < deadline => old,
            _ => deadline,
        };
        d.set(Some(chosen));
        old
    });
    if prev.is_none() {
        reset();
    }
    TICKS.with(|t| t.set(0));
    let result = f();
    DEADLINE.with(|d| d.set(prev));
    result
}

/// Whether the current conversion has run out of time.
///
/// The clock is read only once every 256 calls; the rest cost one cell
/// increment. Debug builds skip the check so tests keep their exact timings.
pub(crate) fn expired() -> bool {
    if cfg!(debug_assertions) {
        return false;
    }
    DEADLINE.with(|d| {
        let Some(deadline) = d.get() else {
            return false;
        };
        if deadline == f64::NEG_INFINITY {
            mark_aborted();
            return true;
        }
        let tick = TICKS.with(|t| {
            let v = t.get().wrapping_add(1);
            t.set(v);
            v
        });
        if tick & 0xff != 0 {
            return false;
        }
        if clock::now_ms() >= deadline {
            d.set(Some(f64::NEG_INFINITY));
            mark_aborted();
            true
        } else {
            false
        }
    })
}

/// The error string used when the budget runs out.
pub(crate) fn exceeded() -> String {
    "conversion budget exceeded".to_string()
}
