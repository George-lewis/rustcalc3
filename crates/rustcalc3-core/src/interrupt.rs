//! Cancelling a running statement (spec §5.3: Ctrl-C in the REPL).
//!
//! The evaluation thread holds the flag in a thread-local, so the number engine can check it
//! in its loops without passing it around. A cancelled statement fails like any other, so the
//! session is unchanged (spec §3.3).

use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

thread_local! {
    static FLAG: RefCell<Option<Arc<AtomicBool>>> = const { RefCell::new(None) };
}

/// Makes `flag` the interrupt flag of the current thread.
pub(crate) fn install(flag: Arc<AtomicBool>) {
    FLAG.with(|f| *f.borrow_mut() = Some(flag));
}

/// True if the statement running on this thread should stop.
pub(crate) fn requested() -> bool {
    FLAG.with(|f| {
        f.borrow()
            .as_ref()
            .is_some_and(|a| a.load(Ordering::Relaxed))
    })
}

/// Cancels the statement that a [`Session`](crate::Session) is running. It can be used from
/// another thread, for example a Ctrl-C handler.
#[derive(Clone, Debug, Default)]
pub struct Interrupter(pub(crate) Arc<AtomicBool>);

impl Interrupter {
    /// Asks the running statement to stop. It then fails with an `interrupted` diagnostic. If
    /// no statement is running, the next one starts normally.
    pub fn interrupt(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub(crate) fn clear(&self) {
        self.0.store(false, Ordering::Relaxed);
    }
}
