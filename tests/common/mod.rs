#![allow(dead_code, reason = "each test binary uses some of these")]

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

/// Sets a flag when dropped, for checking that cancelled work is dropped.
pub(crate) struct DropGuard(Arc<AtomicBool>);

impl DropGuard {
    pub(crate) fn new(flag: Arc<AtomicBool>) -> Self {
        Self(flag)
    }
}

impl Drop for DropGuard {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}
