//! Which computation settings of a `with` clause changed a result (spec §2.5.3).
//!
//! A statement with `with` is followed by a line that lists its settings, but only those that
//! made a difference. For the settings that change how a value is computed (`complex`,
//! `compare`, `compare_digits` and the limits), the places that consult them report
//! here whether the session's own value would have decided differently. The work limits
//! (`limits.*`) report how much a statement used, in the units the engine counts in. Display settings are
//! checked by showing the result again, in the evaluator.
//!
//! Nothing is recorded unless a statement with such a setting is running, and then only for the
//! settings whose value differs from the session's.

use crate::settings::Limit;
use std::cell::RefCell;

/// The session's values of the computation settings that a `with` clause changed. `None` (or
/// `false`) for a setting that it did not change.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Watch {
    /// `complex` was changed.
    pub complex: bool,
    /// `compare` was changed.
    pub compare: bool,
    pub compare_digits: Option<u32>,
    /// The session's value of each limit that was changed, in the engine's units: bits for
    /// the digit limits, calls or nodes for the others. Indexed like [`Limit::ALL`].
    pub limits: [Option<u64>; 6],
}

impl Watch {
    fn any(&self) -> bool {
        self.complex
            || self.compare
            || self.compare_digits.is_some()
            || self.limits.iter().any(Option::is_some)
    }
}

/// The settings whose value made a difference.
#[allow(
    clippy::struct_excessive_bools,
    reason = "one flag per setting, read by name"
)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Used {
    pub complex: bool,
    pub compare: bool,
    pub compare_digits: bool,
    /// The statement went past the session's value of the limit. Indexed like [`Limit::ALL`].
    pub limits: [bool; 6],
}

thread_local! {
    static STATE: RefCell<Option<(Watch, Used)>> = const { RefCell::new(None) };
}

/// Records while it lives; [`Recording::finish`] gives the result.
pub(crate) struct Recording(());

impl Recording {
    pub(crate) fn start(watch: Watch) -> Self {
        let state = watch.any().then(|| (watch, Used::default()));
        STATE.with(|s| *s.borrow_mut() = state);
        Recording(())
    }

    /// Ends the recording.
    pub(crate) fn finish(self) -> Used {
        let used = STATE.with(|s| s.borrow().map(|(_, used)| used).unwrap_or_default());
        drop(self);
        used
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        STATE.with(|s| *s.borrow_mut() = None);
    }
}

fn record(f: impl FnOnce(&Watch, &mut Used)) {
    STATE.with(|s| {
        if let Some((watch, used)) = s.borrow_mut().as_mut() {
            f(watch, used);
        }
    });
}

/// A real function was given a real argument outside its real domain: the `complex` setting
/// decided between an error and a complex result.
pub(crate) fn complex_decided() {
    record(|w, u| u.complex |= w.complex);
}

/// A comparison ran out of digits: `compare` decided between an error and a marked result, and
/// `compare_digits` decided when to stop.
pub(crate) fn tolerance_reached() {
    record(|w, u| {
        u.compare |= w.compare;
        u.compare_digits |= w.compare_digits.is_some();
    });
}

/// The session's `compare_digits`, if it differs; a comparison that has not run out of digits
/// asks [`session_digits_reached`] whether it would have with the session's value.
pub(crate) fn session_compare_digits() -> Option<u32> {
    let mut digits = None;
    record(|w, _| digits = w.compare_digits);
    digits
}

pub(crate) fn session_digits_reached() {
    record(|w, u| {
        u.compare_digits |= w.compare_digits.is_some();
        u.compare |= w.compare;
    });
}

/// An exact result of at most `bits` bits was allowed.
pub(crate) fn exact_size(bits: u64) {
    real_limit(Limit::ExactDigits, bits);
}

/// A call went `depth` calls deep.
pub(crate) fn call_depth(depth: usize) {
    real_limit(Limit::CallDepth, u64::try_from(depth).unwrap_or(u64::MAX));
}

/// A statement used `amount` of `limit`, in the units of [`Watch::limits`].
pub(crate) fn real_limit(limit: Limit, amount: u64) {
    let i = limit as usize;
    record(|w, u| u.limits[i] |= w.limits[i].is_some_and(|most| amount > most));
}
