//! One-line human descriptions for every scheduler name. Split out of
//! `report.rs` (C7).
//!
//! Each line says what the rule does, and says so plainly when it is a simlab heuristic: the 2026-11-28
//! scheduler audit found that none of the 30 was the algorithm it is named after. All 35 rules now
//! run natively on the event core, and each line below says what its rule does (adaptive, benchaware and momentum are simlab's own heuristics and say so). The
//! web Rules picker shows the same lines (`web/lib/settings/schedulers.ts`), and a web test
//! pins the two copies together. 35 entries: exactly `scheduler::names()`. `greedy` (renamed
//! `random`, slice 1) and `critical` (merged into `heft`, slice 10) are load-only aliases with no line.

pub(crate) fn scheduler_desc(name: &str) -> Option<&'static str> {
    match name {
        "planned:cpsat" => return Some(PLANNED_CPSAT_DESC),
        "replanned:cpsat" => return Some(REPLANNED_CPSAT_DESC),
        "reinserted:cpsat" => return Some(REINSERTED_CPSAT_DESC),
        _ => {}
    }
    use crate::inputs::{PLANNED, PLANNED_ND, REINSERTED, REINSERTED_ND, REPLANNED};
    let forms = [(PLANNED, PLANNED_DESC), (REPLANNED, REPLANNED_DESC), (REINSERTED, REINSERTED_DESC), (PLANNED_ND, PLANNED_ND_DESC), (REINSERTED_ND, REINSERTED_ND_DESC)];
    let nondelay = |form: &str| form == PLANNED_ND || form == REINSERTED_ND;
    let planner = |form: &str, rule: &str| scheduler_desc(rule).is_some() || (nondelay(form) && rule == "cpsat");
    let planned = |(form, desc): &(&str, &'static str)| name.strip_prefix(form).filter(|rule| planner(form, rule)).map(|_| *desc);
    if let Some(desc) = forms.iter().find_map(planned) {
        return Some(desc);
    }
    SCHEDULER_DESCS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, d)| *d)
}

/// `planned:<rule>`, any rule above (`scheduler::planned`).
const PLANNED_DESC: &str = "A day planned beforehand, then followed with right-shift repair (Abumaizar and Svestka 1997): the named rule's run of the day with no failures is recorded as a timetable (each instrument's order of work, where each step goes, the order of admission). The run then sends each step where the plan did, admits in the plan's order, and keeps each instrument to its order, idle until the step it serves next is there. A failure keeps the work at its instrument until the repair, and everything later shifts right in the same order. Storage serves the waiting plate that comes first in its plan and never waits; a pass through storage the plan did not have goes when nothing planned waits.";

/// `replanned:<rule>`, any rule above (`scheduler::planned::replan`).
const REPLANNED_DESC: &str = "A day planned beforehand and planned again at every failure: the named rule's run of the day with no failures is recorded as a timetable and followed as a planned rule follows it. At each failure, the rest of the day is planned again from the run as it stands: a copy of the run continues under the named rule from that instant with no further failures, and the timetable it produces replaces the plan. What started stays as it was, what the failure moved goes where the new plan sends it, and the failed instrument is out until its repair. One more simulated day per failure.";

/// `planned:cpsat` (`scheduler::planned::cpsat`, builds with the `cpsat` feature).
const PLANNED_CPSAT_DESC: &str = "A day planned beforehand by CP-SAT (OR-tools' constraint solver), then followed with right-shift repair as planned:<rule> follows its plan: the day's work is posed as a flexible job shop (each operation on one of the instruments that may serve it, one at a time on each, after its predecessors and the transit between benches) and solved for the objective set (plan_objective: total time to result, or makespan) within the budget set (plan_budget, the solver's deterministic time, so one budget gives one plan). The search starts from every operation placed as early as it can go in submission order, and the plan is never worse than that start. The problem leaves out staffed hours, operators and carriers, so where a lab has them the day runs later than planned, in the plan's order.";

/// `replanned:cpsat`.
const REPLANNED_CPSAT_DESC: &str = "A day planned beforehand by CP-SAT, as planned:cpsat plans it, and planned again by CP-SAT at every failure: the rest of the day is posed from the run as it stands (what started is fixed, what waits is bound to its instrument, what the failure moved is free from where it stands, a failed instrument is out until its repair) and solved from the plan it replaces, within plan_budget each time.";

/// `reinserted:<rule>`, any rule above (`scheduler::planned::replan`, `planning::Insertion`).
const REINSERTED_DESC: &str = "A day planned beforehand, followed as a planned rule follows it, and repaired by insertion at every failure: only the failed instrument's work that has not started moves (the failed step, what waits there or is on its way, and what the plan gives it later), one entry at a time in its planned order, to the instrument that may serve it (the failed one included, from its repair) and the place in that instrument's remaining order where inserting it costs least. The cost is the entry's projected completion plus the delay it gives each later entry there, projected with planned minutes and absorbed by idle gaps, each weighed by the reciprocal of its experiment's priced remaining work (prw's key, as ewr weighs it). A place that would make the plan wait on itself is never taken. Nothing else in the plan moves.";

/// `reinserted:cpsat`.
const REINSERTED_CPSAT_DESC: &str = "A day planned beforehand by CP-SAT, as planned:cpsat plans it, followed, and repaired by insertion at every failure as reinserted:<rule> repairs its plan: only the failed instrument's work moves, each entry to the instrument and place where inserting it costs least, and nothing else in the plan changes.";

/// `planned-nd:<planner>`, a rule above or cpsat (`scheduler::planned::follow`, non-delay).
const PLANNED_ND_DESC: &str = "A day planned beforehand (by the named rule's run of the day with no failures, or by CP-SAT) and followed with right-shift repair as planned:<planner> follows it, but non-delay: no instrument stays idle while a plate waits in its queue. A free instrument serves the step its plan serves next if it is there; else a step the plan does not give it; else, of the steps waiting, the one that comes first in its planned order. Each step still goes where the plan sent it and experiments are admitted in the plan's order. With no failures it is the planning rule's own day.";

/// `reinserted-nd:<planner>`, a rule above or cpsat.
const REINSERTED_ND_DESC: &str = "A day planned beforehand (by the named rule's run of the day with no failures, or by CP-SAT), repaired by insertion at every failure as reinserted:<planner> repairs it, and followed non-delay: no instrument stays idle while a plate waits in its queue. A free instrument serves the step its plan serves next if it is there; else a step the plan does not give it; else, of the steps waiting, the one that comes first in its planned order. Each step still goes where the latest plan sent it and experiments are admitted in the plan's order.";

const SCHEDULER_DESCS: &[(&str, &str)] = &[
    (
        "random",
        "Random routing (Harchol-Balter 2013, ch. 24): each step goes to a uniformly random working instrument of its class, drawn from the rule's own stream (run seed plus a salt), so it never changes the work. Instruments serve first-come; storage admits in submission order.",
    ),
    (
        "fcfs",
        "First-come first-served (Kleinrock 1975): every instrument serves its queue in order of arrival, and storage admits in submission order (one that does not fit holds the gate; nothing behind it goes ahead). Each step goes where it could start soonest, counting the trip and the work already waiting.",
    ),
    (
        "lcfs",
        "Last-come first-served (Kleinrock 1975; Harchol-Balter 2013, ch. 30), a stack: a freed instrument, the Store included, serves the step that joined most recently, and storage admits the newest experiment (ties go to the newest). Each step goes where it could start soonest. At default load queues are about one deep, so its average is within 0.1 minute of fcfs's, on a different schedule.",
    ),
    (
        "balanced",
        "Least work left (Harchol-Balter 2013, ch. 24; Winston 1977): each step goes to the instrument that will hold the least work with it there: minutes left in service, minutes queued or on their way, and the step's own minutes there. The trip is ignored, so a far idle instrument beats a near busy one; a plate not yet sent adds nothing. Instruments serve first-come; storage admits in submission order. On identical instruments with equal trips it picks what fcfs picks.",
    ),
    (
        "cfs",
        "The Completely Fair Scheduler (Molnar, Linux 2.6.23): each instrument keeps a virtual runtime per experiment, advanced when a step ends by its real minutes x 1024 / tickets. The least vruntime is served, so minutes follow tickets. A returning experiment is placed at the later of its own vruntime and min_vruntime (no sleeper credit), a first-time visitor one slice later (start debit). Storage admits by the same vruntime. A running step is never interrupted. Each step goes where it could start soonest. Needs tickets (the weight) on every experiment.",
    ),
    (
        "priority",
        "Priority scheduling (Silberschatz, Galvin and Gagne, sec. 5.3.4), non-preemptive: every instrument, the Store and measurement included, serves the waiting plate of highest priority, and storage admits by it; ties first-come. A running step is never interrupted. No aging, so steady urgent work can starve the rest. Each step goes where it could start soonest. Needs a priority on every experiment.",
    ),
    (
        "multilevel",
        "Multilevel queue (Silberschatz, Galvin and Gagne, sec. 5.3.5): each experiment belongs permanently to one class, 0 (top) to 2. An instrument serves a class only when every class above it is empty there; storage admits the same way. Class 0 is round robin with a one-step quantum, the others first-come. A running step is never interrupted. Without a declared class, the priority's band decides (8-10 is class 0, 4-7 class 1, 0-3 class 2), and the run says how many. Each step goes where it could start soonest. Needs a class or priority on every experiment.",
    ),
    (
        "mlfq",
        "Multi-level feedback queue (Corbato et al., CTSS 1962; rules as in OSTEP ch. 8): three queues, higher first, one step per turn within a queue. A job that uses up its allotment at a level (30, 60, then 120 instrument minutes) drops one, and every 720 minutes all return to the top. Real minutes are charged when a step ends; a running step is never interrupted. New jobs enter at the top; stated adaptation: a declared priority enters at its band (8-10 top, 4-7 middle, 0-3 bottom), and the run says how many had none. Storage admits by level. Each step goes where it could start soonest.",
    ),
    (
        "lottery",
        "Lottery scheduling (Waldspurger and Weihl, OSDI 1994): a freed instrument draws one winning ticket among the experiments waiting there, so over many draws shares follow tickets and none starves; several waiting plates hold an experiment's tickets once. Storage draws the same way, and a winner that does not fit holds the gate (not redrawn). Draws use the rule's own stream (run seed plus a salt). A quantum is one step, never interrupted; no compensation tickets. Each step goes where it could start soonest. Needs tickets on every experiment.",
    ),
    (
        "stride",
        "Stride scheduling (Waldspurger and Weihl 1995): each instrument keeps a pass per experiment, with stride 10000 / tickets. A newcomer starts at the global pass plus its stride; the least pass is served, then advances one stride per served step (the quantum), so service follows tickets within a step or two, deterministically. Storage admits by the same pass. A running step is never interrupted. Each step goes where it could start soonest. Needs tickets on every experiment.",
    ),
    (
        "roundrobin",
        "Round robin (Silberschatz et al. 10e, sec. 5.3.3) with a quantum of one step: each instrument keeps a circular queue. A finished job rejoins at the tail, and an experiment with several plates waiting takes one step per turn. A running step is never interrupted. Storage admits in submission order. Each step goes where it could start soonest. Exactly fcfs with one plate per experiment (the default); differs only when an experiment has several plates waiting at one instrument.",
    ),
    (
        "shortestqueue",
        "Join the shortest queue (Winston 1977; Harchol-Balter 2013, ch. 24): each step goes to the instrument with the fewest plates queued, in service or on their way (a group on a multi-sample instrument counts each plate). Speed and trip are ignored; ties go to the least work left, then the lowest instrument. Instruments serve first-come; storage admits in submission order.",
    ),
    (
        "lookahead",
        "One-step lookahead placement (Lookahead-HEFT: Bittencourt, Sakellariou and Madeira 2010): each candidate is scored by where the experiment's NEXT step would finish from there: the finish here, plus the trip to each instrument of the next step's class (this one included), its wait now and the step's minutes there. The least score wins; with no next step, the earliest finish. Next is the first later step that depends on this one (the last looks to measurement). Live, not planned ahead. Instruments serve first-come; storage admits in submission order.",
    ),
    (
        "adaptive",
        "simlab heuristic, no published algorithm. Each step goes to the least (soonest start there) + 1 x recent usage: the instrument's busy minutes with a half-life of 60 minutes. Among instruments that could start about as soon, the one worked less lately wins; usage never outweighs a long queue. Times are minutes from now, so the time of the week does not matter. Instruments serve first-come; storage admits in submission order.",
    ),
    (
        "mct",
        "Minimum completion time (Armstrong, Hensgen and Kidd 1998; Braun et al. 2001), immediate mode: each step goes where it would finish first: the later of the plate's arrival and the end of everything ahead, plus that instrument's own minutes. It waits for a busy fast instrument when that still beats an idle slow one. Instruments serve first-come; storage admits in submission order. On identical instruments with equal trips it picks what fcfs picks.",
    ),
    (
        "heft",
        "HEFT (Topcuoglu, Hariri and Wu 2002): a step's upward rank is its planned minutes plus the longest way on through the DAG, hops at the mean transit between classes, the last step adding its hop and return. The greatest waiting rank is served, ties first-come; a retrieval carries its step's rank plus the hop there and its own minutes, a return its own minutes, and storage admits the greatest step rank. Each step is placed on the earliest finish: trip, work waiting and that instrument's own minutes. A running step is never interrupted. Also stands for the old critical (longest remaining path first), merged into it.",
    ),
    (
        "benchaware",
        "simlab heuristic, no published algorithm. Each step goes to the least (earliest finish) + 1 x (minutes outstanding per instrument on its bench: in service, under repair, queued or travelling at instruments that can serve the step). More instruments or storage traffic do not load a bench; among about equal finishes the less loaded bench wins, at any time of the week. Instruments serve first-come; storage admits in submission order.",
    ),
    (
        "ewr",
        "Experiment-weighted routing: every waiting step weighs 1 / its experiment's key, the priced remaining work prw orders by, and every instrument serves in prw's order. A ready step goes where inserting it costs least: its start there in that order (after the work on its way there and the steps of key at most its own, never before it arrives), plus its minutes, plus its minutes x the sum of its key over the key of each step it would overtake. That is the rise in the weighted sum of finish times, if nothing else arrives. Ties to the earliest start, then the lowest instrument. Storage admits by least work left, unpriced. With equal keys and minutes and no trips it routes as earliest start.",
    ),
    (
        "ldr",
        "Lasting-delay routing: every instrument serves in prw's order. A ready step goes where its experiment's result can come soonest plus the delay it causes there: its finish (or, if later, when its experiment's other steps out will let it end), plus, for each step it would push back, the delay times the share expected to reach that experiment's result (none while another of its steps sets a later end; the margin is taken as normally spread) times the chance it lasts (a smaller-key arrival may take the slot elsewhere first, at the rate seen over the pool's last 256 joins). Closed hours are not discounted. What is in service ends as the realised over planned minutes seen so far say. Ties to the earliest start. Storage admits by least work left, unpriced. With equal keys and minutes it routes as earliest start.",
    ),
    (
        "ucf",
        "Unblock, then cheapest first: a carrier order for labs that state carriers. When free carriers can take several waiting moves, first one that empties an instrument at whose door a carrier holds a plate (it frees both); then the move that costs the carriers least time: the empty leg of the nearest free carrier, the loaded leg, and the time it would hold the plate at a full destination, estimated from the rest of the service there, 5 minutes for a pickup if a finished plate is inside, the waiting steps with no more work left, and the moves already on their way there that were asked for earlier; then the experiment with least work left; ties to the oldest move. Instruments serve the least work left (srtf); storage admits by least work left; each step goes where it could start soonest. The 5 minutes are a tuned estimate. Without carriers nothing waits for one, and it is srtf.",
    ),
    (
        "momentum",
        "simlab heuristic, no published algorithm (after adaptive load sharing: Eager, Lazowska and Zahorjan 1986). Each step goes to the least (earliest finish) + 1 x (rise over 60 minutes in outstanding minutes on the bench's instruments that can serve the step, per instrument, never negative). Only a RISING load pays: a clearing or steady bench adds nothing. Work counts from joining an instrument until its service ends. Instruments serve first-come; storage admits in submission order.",
    ),
    (
        "sjf",
        "Shortest job first (Smith 1956, the SPT rule): a freed instrument serves the waiting step of the experiment with the least total work (its plan's instrument-minutes: steps, measurement, retrievals and returns), and storage admits the same way; ties first-come. The length is fixed at arrival. A running step is never interrupted. Each step goes where it could start soonest.",
    ),
    (
        "srtf",
        "Shortest remaining time first (Schrage 1968): a freed instrument serves the waiting step of the experiment with the least work left (planned instrument-minutes not yet served); ties go to the experiment it served last. Storage admits by least total work. Preemption only between steps: a job is overtaken when its next step queues behind one with less left. Each step goes where it could start soonest.",
    ),
    (
        "edf",
        "Earliest deadline first (Liu and Layland 1973; non-preemptive form of Jeffay, Stanat and Martel 1991): a freed instrument serves the waiting step with the earliest deadline (the step's own due time where the file gives one, else its experiment's), and storage admits by the experiment's; ties first-come. A running step is never interrupted. Each step goes where it could start soonest, counting the trip and the work already waiting. Needs a deadline on every experiment, or due times on its steps.",
    ),
    (
        "llf",
        "Least laxity first (Mok 1983; Dertouzos and Mok 1989): laxity is the deadline minus now minus the longest chain of work ahead (unfinished steps, trips, retrieval and return). The least laxity is served, re-evaluated at each step boundary, so its order crosses over as work gets done, which edf's never does. A step with its own due time has its own laxity: that time less now less its minutes. No deadline is infinite laxity; ties go to the experiment the instrument served last. Storage admits by least laxity. A running step is never interrupted. Each step goes where it could start soonest.",
    ),
    (
        "rms",
        "Rate monotonic (Liu and Layland 1973): a freed instrument serves the waiting step of the task with the shortest period, and storage admits the same way. A one-shot experiment is background work, served only when no recurring job waits there. With no recurring task there is nothing to order, and a front end that can refuse says so. Preemption only between steps. Each step goes where it could start soonest.",
    ),
    (
        "dms",
        "Deadline monotonic (Leung and Whitehead 1982): a freed instrument serves the waiting step whose task has the smallest relative deadline (deadline minus release), even when another's absolute deadline is earlier; storage admits the same way. A one-shot experiment is its own task; a recurring task has one relative deadline for all its jobs. Preemption only between steps. Each step goes where it could start soonest. Needs a deadline on every experiment.",
    ),
    (
        "ljf",
        "Longest job first, the mirror of sjf: serves and admits the greatest total work first; ties first-come. A running step is never interrupted. Each step goes where it could start soonest, which makes it longest-processing-time list scheduling. Deliberately bad for mean time.",
    ),
    (
        "lrtf",
        "Longest remaining time first, the mirror of srtf: serves the most work left; ties go to the experiment the instrument served last. Storage admits the greatest total work first. Preemption only between steps. Each step goes where it could start soonest. Deliberately bad for mean time.",
    ),
    (
        "hrrn",
        "Highest response ratio next (Brinch Hansen 1973): serves and admits the greatest (wait + work) / work, where wait runs from submission and work is the total. Short jobs are favoured, but an old long job overtakes a young short one. A running step is never interrupted. Each step goes where it could start soonest.",
    ),
    (
        "wfq",
        "Weighted fair queueing (Demers, Keshav and Shenker 1989; Parekh and Gallager's PGPS): each instrument is a link, each experiment a flow weighted by tickets, each step a packet of its planned minutes. A joining step is stamped S = max(the flow's last finish tag, V), F = S + minutes / tickets; V runs at 1 / (tickets of the flows queued or in service there, the real queue rather than the exact fluid reference). The least tag is served, so service stays within one step of its share, a late flow gets no credit, and equal tickets are first-come. Storage admits by the first step's tag. A running step is never interrupted. Each step goes where it could start soonest. Needs tickets on every experiment.",
    ),
    (
        "car",
        "Carrier-aware routing, for labs that state carriers: each step goes where it would finish first once a carrier can bring it: when the first carrier able to serve both ends can reach the plate (free now, at the end of its trip, when the service at the door where it holds ends, or when its shift opens) plus the loaded leg, or the instrument's planned free time if later, and no earlier than a carrier can take out a finished plate inside; then its minutes, plus 30 if only a person can make the move, plus half the wait after the step for a carrier able to take the plate on to its storage. An experiment's plates are stored on the bench with least planned work per instrument, plus 60 for each of its steps whose type the bench lacks. Carriers take moves in ucf's order; instruments serve the least work left (srtf); storage admits by least work left. The 30, 1/2 and 60 are tuned values. Without carriers it routes by earliest finish and places storage the same way.",
    ),
    (
        "mixed",
        "Mixed hotels, for labs where some instruments have a plate hotel and others none: each instrument is priced by whether a plate can wait at its door. Where the hotel has a free place for the step's plates (slots not taken now by finished plates or by plates waiting to go in), by ewr's cost: its start there in prw's order, never before the first carrier able to serve both ends can bring it, plus its minutes, plus its minutes x the sum of its key over the key of each step it would overtake. Elsewhere by car's cost: when a carrier can bring it or the instrument is free, plus its minutes, 30 if only a person can make the move and half the wait after the step for a carrier. The step goes to the least; ties to the earliest start when every tied instrument has a free hotel place, else to the lower instrument. An instrument with a hotel serves the waiting step of least key, the priced remaining work prw orders by; any other, storage included, serves the least work left (srtf). Carriers take moves in ucf's order, storage admits by least work left and plates are stored as car stores them. With no hotel anywhere it is car.",
    ),
    (
        "coffman",
        "Coffman-Graham (Coffman and Graham 1972, for unit tasks on identical processors): every step in the system is a task of one DAG, labelled by what follows it: the task whose decreasing list of successor labels is lexicographically smallest is labelled first, so a long chain ahead means a high label. The highest waiting label is served, ties first-come. Stated adaptation: a label sees the DAG's shape only, not minutes or speed, and steps with identical remaining DAGs share one. A retrieval, park or return carries its step's label; storage admits the highest first-step label. A running step is never interrupted. Each step goes where it could start soonest.",
    ),
    (
        "prw",
        "Priced remaining work: a freed instrument serves the waiting step of the experiment with the least remaining work, each planned minute priced by how busy its pool is (the instruments that may serve it): 0.05 plus the pool's clearing time over the busiest pool's, clearing time being the mean minutes its working instruments need to finish what they hold, queued and on its way included. Work in an idle pool counts little. With one pool, or all equally busy, it serves as srtf. Ties first-come. Storage admits by least work left, unpriced. Each step goes where it could start soonest.",
    ),
];

#[cfg(test)]
mod tests;
