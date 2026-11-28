//! Swab's engine, without any UI: the catalogue of what can be cleaned, the read-only scan, the ticks and
//! the clean-up. Every path it removes is re-checked against its rule's folders right before.

pub mod catalog;
pub mod clean;
pub mod disk;
pub mod format;
pub mod scan;

pub use catalog::{Action, Filter, Mode, Rule, Safety};
pub use clean::{Outcome, clean};
pub use scan::{Category, Item, Scan, scan};
