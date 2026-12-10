// Rebuild slice 5b deleted the old `FCFSScheduler` (the walk's version: admission decided in
// engine passes, instruments in booking order); the event core runs [`Fcfs`] below.

/// First-come first-served on the event core (rebuild slice 5a2; Kleinrock 1975, sec. 1.6):
/// every instrument serves its queue in order of arrival AT THAT QUEUE (earliest join, then join
/// order, Q2), and storage admits in order of submission. Routing is the stated neutral default,
/// earliest start: the instrument where this step could start soonest, counting the transit there
/// and the work already queued. Every hook is the `Session` default; no state.
#[derive(Debug, Clone, Copy, Default)]
pub struct Fcfs;

impl crate::scheduler::Scheduler for Fcfs {
    fn name(&self) -> &'static str {
        "fcfs"
    }

    fn session(&self, _init: &crate::scheduler::Init) -> Box<dyn crate::scheduler::Session> {
        Box::new(Fcfs)
    }
}

impl crate::scheduler::Session for Fcfs {}
