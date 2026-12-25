//! Tells long work when it has to stop.

use crate::model::{Error, LoadOptions, Result};
use std::cell::Cell;
use std::time::Instant;

pub struct Clock<'a> {
    options: &'a LoadOptions<'a>,
    start: Instant,
    late: Cell<bool>,
    cancelled: Cell<bool>,
}
impl<'a> Clock<'a> {
    pub fn new(options: &'a LoadOptions<'a>) -> Self {
        Clock { options, start: Instant::now(), late: Cell::new(false), cancelled: Cell::new(false) }
    }
    /// Looks at the time. To be called before and during everything that can take long.
    pub fn stop(&self) -> bool {
        if !self.stopped() {
            self.cancelled.set((self.options.cancelled)());
            self.late.set(self.start.elapsed() > self.options.max_time);
        }
        self.stopped()
    }
    /// What `stop` said last. Costs nothing.
    pub fn stopped(&self) -> bool {
        self.late.get() || self.cancelled.get()
    }
    /// Whether the time ran out, or an error when nobody waits any more.
    pub fn result(&self) -> Result<bool> {
        if self.cancelled.get() {
            Err(Error::Cancelled)
        } else {
            Ok(self.late.get())
        }
    }
}
