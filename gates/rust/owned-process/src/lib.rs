//! A child process with one owner for its whole life.
//!
//! Each public function names who owns the child and returns a type that holds
//! that ownership: a deadline that kills and reaps it, or a drop that does. A
//! process handed back as a bare `Child` has no owner anyone can check, and
//! one whose owner dies first runs on under init with nobody counting it.

mod deadline;
mod group;
mod reap_on_drop;
mod tree;

#[cfg(all(test, unix))]
mod test_support;

pub use deadline::{start_deadline_owned, DeadlineOwnedChild, DeadlinePoll};
pub use group::{group_alive, kill_group, process_alive};
pub use process_wrap;
pub use tree::{
    start_deadline_owned_process_tree, start_deadline_owned_wrapped, DeadlineOwnedProcessTree,
};
