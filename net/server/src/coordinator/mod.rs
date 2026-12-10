mod client_manager;
mod task_handler;
// S-81: more inherent `impl TaskHandler` blocks, split by responsibility.
mod dispatch;
mod status;
mod task_queue;

#[cfg(test)]
mod client_manager_test;
#[cfg(test)]
mod statustests;
#[cfg(test)]
mod task_handler_test;

pub use client_manager::*;
/// The submission's own columns (S-157), needed by the route that fills them.
pub use status::Submitted;
pub use task_handler::*;
pub use task_queue::*;
