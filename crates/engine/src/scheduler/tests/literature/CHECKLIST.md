# Scheduler Validation Checklist

**Status: all 35 rules run natively on the event core, 32 as the algorithm their name says and 3
(adaptive, benchaware, momentum) as stated simlab heuristics.** `critical` is a load-only alias of
heft (entry 29), `greedy` of random (entry 3). The 2026-11-28 scheduler audit
(`target/audit/REPORT.md`) had found that each check this file used to carry was false: the tests
behind them checked states the engine cannot reach, or pinned a workaround. The engine was rebuilt
(rebuild slices 0 to 12, `target/audit/ENGINE_PLAN.md`) and every rule re-implemented against the
acceptance tests in `tests/it/textbook/`, none of which is ignored; the boxes below are checked
only where those tests pass.

The engine the rules run on (REPORT.md section 4): per-experiment real work from the plan's
step durations (`paths/work.rs`); an instrument-side queue per instrument served by the rule when
it frees, in simulated time (`engine/core/`); a causal storage gate that never holds more plates
than slots (`tests/it/sched/storagegate.rs`); and the rule's own routing for every step, measurement
and failure reroute included. A rule chooses where each step goes when it becomes ready, whom an
instrument serves when it frees, and who enters storage next. Preemption happens only between
steps (a slice is one step); the placement rules have no discipline to preempt with. A plate
passes back through storage between two steps on one instrument only when others wait there (Q3);
that park is overhead, not the plan's work (`avg_complexity` leaves it out, `execution_efficiency`
counts its time against efficiency like transit).

**Two test levels required per rule:**
- **L1 (Unit):** the rule's decision is right in isolation.
- **L2 (Integration):** a full `engine::run()` shows the behaviour the literature predicts.

**Format:** `[L1] [L2]`. Both must pass before a rule is marked.

---

## Basic (6)

- [x] [x] **1. fcfs** (`basic/fcfs.rs`, native `Fcfs`): implemented to its definition.
  - Definition: each instrument serves waiting work in arrival order.
  - Implementation: FIFO at every instrument by join order (the Q2 tie-break), admission by submission at the causal storage gate, routing by the stated neutral default (earliest start: the trip there plus the work waiting or on its way).
  - L1: `engine/core/tests/fcfsrun.rs` (hand-worked timetable, the inbound count). L2: `tests/it/textbook/basic/fcfs.rs`, both tests un-ignored and passing.
  - Stated identity: on identical instruments with equal trips, fcfs, balanced and mct pick alike.

- [x] [x] **2. lcfs** (`basic/lcfs.rs`, native `Lcfs`): implemented to its definition.
  - Definition: newest waiting work served first.
  - Implementation: at an instrument, the entry with the greatest `(ready, entry id)`; at the storage gate, the greatest `(submit, experiment id)`; routing by the stated neutral default (earliest start). No adaptation: the Store's queue is a stack too.
  - L2: `tests/it/textbook/basic/lcfs.rs`, both tests un-ignored and passing; `tests/it/sched/storagegate.rs` `adm_700` runs it at the gate.

- [x] [x] **3. random** (`basic/random.rs`, `greedy` until rebuild slice 1): implemented to its definition.
  - Definition: random routing (Harchol-Balter 2013, ch. 24): each job to a uniformly random server, sizes independent of the routing.
  - Done in slice 1: renamed (greedy is a load-only alias), and the draw comes from its own stream (`scheduler::rng`, run seed plus `SCHED_SEED_SALT`), so it no longer changes the workload: `textbook/basic/random.rs` and `tests/it/demand/rulerng.rs` pass.
  - Since slice 5b: native `Random` on the event core; each instrument serves its own queue FIFO, admission by submission. L1: `engine/core/tests/fcfsrun.rs` (native random).
  - L2: `textbook/basic/random.rs`, un-ignored and passing; its path-length precondition was corrected against Q3 (every plate walks Store, Inc, Store, Inc, Store, Inc, Store under every rule) as the reviewer ruled.

- [x] [x] **4. balanced** (`basic/balanced.rs`, native `Routed` over `compose::least_work`): implemented to its definition.
  - Definition: least-work-left routing (Harchol-Balter 2013 ch. 24; Winston 1977).
  - Implementation: a step joins the instrument with the least `residual + queued + inbound minutes + its own minutes there`, trip ignored; FIFO discipline and admission.
  - L2: `tests/it/textbook/basic/balanced.rs`, the fast-incubator test un-ignored and passing; `tests/it/sched/placement.rs` pins the gap-probe scenario. Both tests in the file are un-ignored and passing; the fast-gap precondition was corrected as agreed with the slice-11 reviewer (it now excludes E2's own visit).
  - Stated identity: on identical instruments with equal trips it equals fcfs and mct.

- [x] [x] **5. roundrobin** (`basic/roundrobin.rs`, native `RoundRobin`): implemented to its definition.
  - Definition: round-robin time slicing among ready jobs.
  - Implementation: quantum = one step, preemption only between steps. Each instrument is a circular FIFO: an entry's tail time is the later of its `ready` and the end of that instrument's last step of its experiment (recorded in `on_complete`); the smallest tail time is served, ties by entry id. Routing neutral, admission FIFO.
  - L2: `tests/it/textbook/basic/roundrobin.rs`, both tests un-ignored and passing; `tests/it/sched/roundrobin.rs` pins the fcfs identity (one plate per experiment) and the one-step-per-turn rotation (a multi-plate experiment) by hand-derived timetables.
  - Stated identity: with one plate per experiment it equals fcfs.

- [x] [x] **6. shortestqueue** (`basic/shortestqueue.rs`, native `Routed` over `compose::fewest_jobs`): implemented to its definition.
  - Definition: join the instrument with the fewest jobs present (Winston 1977).
  - Implementation: plates queued, in service and inbound (a Multi group counts each plate); ties to least work, then lowest id; FIFO discipline.
  - L2: `tests/it/textbook/basic/shortestqueue.rs`, the burst-spread test un-ignored and passing (12 plates on 3 incubators go 4/4/4); the gap-probe test is un-ignored and passing too, its precondition corrected as agreed (excludes E2's own visit); `tests/it/sched/placement.rs` pins the same scenario on the choice and the start.

---

## Priority (9)

- [x] [x] **7. priority** (`priority/basic.rs`, native `priority()`): implemented to its definition.
  - Definition: the highest-priority ready job is served first at every instrument.
  - L2: `tests/it/textbook/basic/priority.rs`, both un-ignored and passing. Stated: no aging; ties first-come; a running step is never interrupted.

- [x] [x] **8. multilevel** (`priority/multilevel.rs`, native `Multilevel`): implemented to its definition.
  - Definition: fixed classes, each with its own discipline, and a policy between them.
  - L2: `tests/it/textbook/basic/multilevel.rs` (both) and `tests/it/sched/queues.rs` (a declared class beats the band). Stated: class 0 is round robin (one-step quantum), the others FIFO, fixed priority between classes; with no declared class the priority's band (8-10, 4-7, 0-3) is the class, reported in `Results.inputs`.

- [x] [x] **9. mlfq** (`priority/mlfq.rs`, native `Mlfq`): implemented to its definition.
  - Definition: jobs are demoted as they use their allotment, with a periodic boost.
  - L2: `tests/it/textbook/share/mlfq.rs` (both) and `tests/it/sched/queues.rs` (the boost). Stated constants: 3 levels, allotments 30/60/120 instrument-minutes charged in real step minutes, boost every 720 min; a priority seeds the starting level by band, none enters the top.

- [x] [x] **10. lottery** (`priority/lottery.rs`, native `Lottery`): implemented to its definition.
  - Definition: each quantum of instrument time goes to a ticket-weighted draw.
  - L1: `engine/core/tests/failure.rs` (withdraw hook, the share rules finish a failing week). L2: `tests/it/textbook/share/lottery.rs`, all three un-ignored and passing. Stated: a quantum is one step, no compensation tickets; the gate winner is served, never redrawn.

- [x] [x] **11. stride** (`priority/stride.rs`, native `Stride`): implemented to its definition.
  - Definition: deterministic proportional share of instrument time by pass values.
  - L1: `scheduler/tests/shares.rs` (the ledger). L2: `tests/it/textbook/share/stride.rs`, all three un-ignored and passing. Stated: a quantum is one step; every instrument and the gate is its own resource.

- [x] [x] **12. cfs** (`priority/cfs.rs`, native `Cfs`): implemented to its definition.
  - Definition: serve the least vruntime; vruntime grows by time run / weight.
  - L1: `scheduler/tests/shares.rs`. L2: `tests/it/textbook/share/cfs.rs`, both un-ignored and passing. Stated: preemption only between steps; START_DEBIT for a first-time visitor.

- [x] [x] **13. lookahead** (`priority/lookahead.rs`, native `Lookahead`): implemented to its definition.
  - Definition: Lookahead-HEFT (Bittencourt et al. 2010): score a candidate by the finish of the experiment's NEXT step placed on top of it.
  - Implementation: `Plan::first_successor` is the child (the last processing step looks ahead to measurement); score = least over the next class's instruments of `max(finish_est + trip, free there) + its own minutes`; plain EFT with no child. Live, not planned ahead (stated).
  - L2: `tests/it/textbook/placement/lookahead.rs`, both un-ignored and passing.

- [x] [x] **14. adaptive** (`priority/adaptive.rs`, native `Adaptive`): implemented as a stated simlab heuristic.
  - Definition: least `start_est + 1 x usage`, usage = busy minutes decayed with a half-life of 60 min (updated in `on_complete`).
  - L1: unit tests in `adaptive.rs` (the decay). L2: `tests/it/textbook/placement/adaptive.rs` (both un-ignored); `tests/it/sched/placement.rs` pins the usage term (alpha = 0 fails it).

- [x] [x] **15. momentum** (`priority/momentum.rs`, native `Momentum`): implemented as a stated simlab heuristic.
  - Definition: least `finish_est + 1 x rise / size`, rise = minutes of work added at the bench's class peers over the last 60 min, never negative (a falling bench pays nothing).
  - L1: unit tests in `momentum.rs` (the windowed series). L2: `tests/it/textbook/placement/momentum.rs` (both un-ignored); `tests/it/sched/placement.rs` pins that only a RISING bench pays (gamma = 0 fails it).

---

## Timing (11)

- [x] [x] **16. sjf** (`timing/length/sjf.rs, native `Keyed``): implemented to its definition.
  - Definition: shortest job (real total work) first.
  - Implementation: key = `ExpView::work_total` (instrument-minutes of the plan: steps, measurement, each plate's retrieval and return; a discarded plate adds no return), least first, at every instrument (the Store included) and at storage admission; ties FIFO; routing neutral (earliest start); preemption only between steps.
  - L2: `tests/it/textbook/length/sjf.rs`: all three un-ignored and passing; `a_deep_queue_runs_shortest_first_and_beats_fifo_mean_flow` had its FIFO-Store precondition corrected (sjf retrieves shortest first, order [1, 3, 5, 4, 2, 0]).

- [x] [x] **17. srtf** (`timing/length/remaining.rs, native `Remaining``): implemented to its definition.
  - Definition: preempt for the job with least remaining work.
  - Implementation: key = `ExpView::work_remaining` (planned minutes not yet served), least first, ties to the incumbent experiment then FIFO, at every instrument (the Store included) and at storage admission; ties FIFO; routing neutral (earliest start); preemption only between steps. Admission by total work.
  - L2: `tests/it/textbook/length/srtf.rs`, both tests un-ignored and passing.

- [x] [x] **18. edf** (`timing/deadline/edf.rs`, native `Keyed`): implemented to its definition.
  - Definition: the earliest-deadline ready job is served first at every instrument.
  - Implementation: key = the experiment's absolute deadline, least first, at every instrument (the Store included) and at storage admission; ties FIFO; routing neutral (earliest start). Preemption only between steps. Needs a deadline on every experiment: a file lacking one is refused by name.
  - L2: `tests/it/textbook/deadline/edf.rs`, all three tests un-ignored and passing; `Results.deadlines` (`tests/it/metrics/deadlines.rs`) counts the deadlines met.

- [x] [x] **19. llf** (`timing/deadline/llf.rs`, native `Llf`): implemented to its definition.
  - Definition: least laxity first, re-evaluated as remaining work shrinks.
  - Implementation: laxity = deadline - now - `path_remaining` (the longest chain of unfinished steps with hops, retrieval and return), least first at every instrument and at admission; ties to the incumbent experiment, then FIFO; a missing deadline is +infinity. Re-evaluated at each step boundary (preemption only between steps). Routing neutral.
  - L2: `tests/it/textbook/length/llf.rs`, both tests un-ignored and passing (the crossover and the infinite laxity); `engine/core/tests/pick.rs` pins the incumbent tie.

- [x] [x] **20. rms** (`timing/deadline/rms.rs`, native `Keyed`): implemented to its definition.
  - Definition: static priority by shorter period, for periodic tasks.
  - Implementation: key = the period of the experiment's task, least first at every instrument and at admission; one-shot (aperiodic) work has key +infinity, i.e. background; ties FIFO. Each generated stream is a task with its own id and period (`periodic.rs`, `periodic_period` to `periodic_period_max`); a file names tasks with `task` and `period`. A generated week with no recurring task is refused by the CLI, the server and the page's single run; a file with none is refused by name.
  - L2: `tests/it/textbook/deadline/rms.rs`, both tests un-ignored and passing; `tests/it/demand/periodic.rs` pins the per-stream tasks and periods.

- [x] [x] **21. dms** (`timing/deadline/dms.rs`, native `Keyed`): implemented to its definition.
  - Definition: static priority by shorter relative deadline, per task.
  - Implementation: key = the task's relative deadline D, least first at every instrument and at admission; a one-shot experiment is its own task (D = deadline - submit); a recurring task has one D, the tightest of its jobs (a generated stream draws it once and clamps it to its period). Ties FIFO; routing neutral; preemption only between steps.
  - L2: `tests/it/textbook/deadline/dms.rs`; `engine/core/tests/views.rs` pins the task's D.

- [x] [x] **22. ljf** (`timing/length/ljf.rs, native `Keyed``): implemented to its definition.
  - Definition: longest job first, with LPT placement.
  - Implementation: key = `work_total`, greatest first, at every instrument (the Store included) and at storage admission; ties FIFO; routing neutral (earliest start); preemption only between steps. With neutral routing this is longest-processing-time list scheduling.
  - L2: `tests/it/textbook/length/ljf.rs`, both tests un-ignored and passing.

- [x] [x] **23. lrtf** (`timing/length/remaining.rs, native `Remaining``): implemented to its definition.
  - Definition: preempt for the job with most remaining work.
  - Implementation: key = `work_remaining`, greatest first, ties to the incumbent then FIFO, at every instrument (the Store included) and at storage admission; ties FIFO; routing neutral (earliest start); preemption only between steps. Admission by greatest total work.
  - L2: `tests/it/textbook/length/lrtf.rs`, both tests un-ignored and passing.

- [x] [x] **24. hrrn** (`timing/hrrn.rs, native `Keyed``): implemented to its definition.
  - Definition: highest (wait + service) / service at each free instant.
  - Implementation: key = `(now - submit + W) / W`, W = `work_total`, greatest first, at every instrument (the Store included) and at storage admission; ties FIFO; routing neutral (earliest start); preemption only between steps. The wait runs from submission.
  - L2: `tests/it/textbook/length/hrrn.rs`, un-ignored and passing.

- [x] [x] **25. wfq** (`timing/wfq.rs`, native `Wfq`): implemented to its definition.
  - Definition: per-step finish tags on a virtual clock that advances with simulated time.
  - L1: `scheduler/tests/shares.rs` (the GPS clock). L2: `tests/it/textbook/share/wfq.rs`, all three un-ignored and passing. Stated: V is GPS time over the real queue's backlog, not the fluid reference's.

- [x] [x] **26. coffman** (`timing/length/coffman.rs`, native `Coffman`): implemented to its definition.
  - Definition: Coffman-Graham labelling and per-step list scheduling.
  - Implementation: tasks = plan steps; phase 1 labels the union of the DAGs in the system, sinks first, the next label to the lexicographically smallest decreasing list of successor labels; phase 2 serves the highest label at every instrument; storage admits the highest label of the first step; routing neutral. The order is kept per distinct future (`futures.rs`).
  - L1: `timing/length/cgtests.rs` (by-hand labels, and the futures order against the paper's phase 1 run over the whole union, under three arrival orders). L2: `tests/it/textbook/length/coffman.rs`, both un-ignored and passing.
  - Stated: identical futures share one label (FIFO breaks the tie); the labels see DAG shape only (unit tasks, identical processors).

---

## Advanced (4)

- [x] [x] **27. mct** (`advanced/mct.rs`, native `Routed` over `compose::eft`): implemented to its definition.
  - Definition: place on the instrument with minimum completion time (Braun et al. 2001, immediate mode).
  - Implementation: least `max(arrival, queue end) + the instrument's own minutes`; FIFO.
  - L2: `tests/it/textbook/placement/mct.rs`, all three un-ignored and passing. Stated identity: equals fcfs and balanced on identical instruments with equal trips.

- [x] [x] **28. heft** (`advanced/heft.rs`, native `Heft`): implemented to its definition.
  - Definition: upward rank, then earliest-finish placement.
  - Implementation: `rank_u` from the plan's minutes and the mean hop between classes (`paths::work::upward_ranks`), computed at arrival; the greatest rank served first at every instrument and at the gate; routing by earliest finish (`compose::eft`).
  - L1: `paths/tests/work.rs` (rank by hand, the max over branches, a discarded plate). L2: `tests/it/textbook/placement/heft.rs`, all four un-ignored and passing.

- [x] [x] **29. critical**: merged into heft in rebuild slice 10 (`critical.rs` deleted); a load-only alias, not in `names()`, that loads and runs heft with a note (`scheduler/registrytests.rs`). Its intent, the longest remaining path first, is heft's upward rank.

- [x] [x] **30. benchaware** (`advanced/benchaware.rs`, native `Routed`): implemented as a stated simlab heuristic.
  - Definition: least `finish_est + 1 x outstanding / size` over the bench's instruments of the step's class.
  - L2: `tests/it/textbook/placement/benchaware.rs` (both un-ignored); `tests/it/sched/placement.rs` pins the bench term (beta = 0 fails it).

---

## Priced (lab rules)

- [x] [x] **31. prw** (`priced/prw.rs`, native `Prw`): implemented to its definition.
  - Definition: serve the least key `K_j = sum_k price_k x R_jk`, `R_jk` the experiment's remaining planned minutes in pool k (a class, narrowed to a type where the lab states types), `price_k = 0.05 + W_k / max W`, `W_k` the mean over the pool's up instruments of the rest in service plus the minutes queued and on their way; ties first joined.
  - Implementation: prices measured at every pick (`priced/pools.rs`); the remaining split by step and storage from the plan's progress (`paths::work::step_remaining`/`ends_remaining`); routing neutral (earliest start). Stated: storage admits by least remaining work, unpriced (the gate has no lab state).
  - L1: `priced/tests.rs` (pools on typed and untyped labs, prices, the key by hand). L2: `tests/it/textbook/priced/prw.rs`: srtf's timetable exactly with one pool on a seeded week; the idle-pool experiment first on a hand-worked two-type case.

- [x] [x] **32. ewr** (`priced/ewr.rs`, native `Ewr`): implemented to its definition.
  - Definition: each entry weighs `1 / K_x` (prw's key); a ready step goes to the candidate of least `S_i + p + p x sum over J_i of K_e / K_x`, `S_i` its start under prw (travelling work and keys at most `K_e` ahead; larger keys that start before it arrives passed over; not before it arrives), `J_i` the larger-key entries it would precede; ties to the earliest start (`start_est`), then lowest id. Queues in prw's order.
  - Implementation: `priced/ewr.rs` `insertion` on the candidate's queue keyed at the routing instant (`RouteCtx::exps`). Stated: storage admits by least remaining work, unpriced, as prw.
  - L1: `priced/ewrtests.rs`: the insertion identity (cost / `K_e` = the rise in `sum w_x C_x`) against a plain simulation of the queue, over arrivals and keys. L2: `tests/it/textbook/priced/ewr.rs`: equal keys and minutes route as earliest start (prw's timetable exactly); a light step overtakes heavier work where earliest start would not, hand-worked.

- [x] [x] **33. ldr** (`priced/ldr.rs`, native `Ldr`): implemented to its definition.
  - Definition: route to the least `max(s'_e + p_e, G_e - l_e) + sum over the queue of d_x reach_x persist_x`; reach `sigma/d [psi((d - mu)/sigma) - psi(-mu/sigma)]`, `psi(z) = z Phi(z) + phi(z)`, `mu_x = G_x - (s_x + p_x + l_x)`, `sigma^2 = p_x u_x (gamma^2 + p_x lambda_x)`; persistence `exp(-lambda_x (s'_x - t))`, `lambda_x` the joins of the pool among its last 256 with key now below `K_x`, per minute per candidate; closed time not discounted; the rest in service from the realised over planned ratios above its elapsed share (planned remainder below eight). Queues in prw's order.
  - Implementation: `lasting.rs` (the starts with and without, the cost), `reach.rs` (normal functions, reach, rates, tails), `history.rs` (entries out, joins, ratios, service starts, from the commit hooks), `lookup.rs` (one routing's cached keys, tails, queues). Stated: storage admits as prw; a pinned entry's reach is 1; `gamma^2` is the mean of `(ratio - 1)^2` over the last 256 at the instrument's pool, 0 below eight.
  - L1: `priced/ldrtests.rs`: the cost with full shares is the rise in the sum of completion times; equal minutes give the work there; the reach against a numerical integral; the overtaking rate and its window on a synthetic history; starts in hours; tails. L2: `tests/it/textbook/priced/ldr.rs`: equal keys and minutes route as earliest start (prw's timetable exactly).


## Carriers (lab rules)

- [x] [x] **34. ucf** (`carrier/ucf.rs`, native `Ucf`): implemented to its definition.
  - Definition: when free units can take two or more waiting moves, take them in increasing `(delta, c, R_j)`, ties oldest: `delta` 0 if the move empties an instrument (a finished plate inside) at whose door a unit holds, else 1; `c = v + tau + max(0, A - t - v - tau)`, `v` the empty leg of the nearest free unit on shift whose kind serves both ends, `tau` the loaded leg, `A = t` for storage or a free stack place, else `t + r_d + 5 [blocked] + sum of p_x over the entries queued at d with R_x <= R_j + the minutes of moves on a unit's way to d asked for before this one`; `R` remaining planned work. Instrument order, admission and routing are srtf's.
  - Implementation: `carrier/ucf.rs` over `CarryCtx` and `LabState::carriers` (`carrier/units.rs`). Stated: the pickup estimate 5 is tuned; a group picked up in several places is costed from its farthest pickup; without carriers the engine never asks, and the rule is srtf.
  - L2: `tests/it/textbook/carrier/ucf.rs`: the move that empties a blocked instrument with a unit at its door goes first and releases the unit (hand-worked against srtf's oldest-first); a blocked destination costs the pickup estimate more (the cost read on the engine's own context, hand-worked); without carriers ucf's week is srtf's exactly.

- [x] [x] **35. car** (`carrier/car.rs`, `carrier/place.rs`, native `Car`): implemented to its definition.
  - Definition: route a ready step to the least `Gamma_i = S_i + p_ie + 30 [only a person can make the move] + z_i / 2`; `g_i` the earliest a unit whose kind serves the plates' places and `i` can reach the farthest plate (when next free: now, its trip's end, the end of the service at its holding door, its next opening; plus the empty leg); `S_i = max(g_i + tau_oi, start_est_i)`, no earlier than a unit serving `i`'s bench can reach `i` when a finished plate is inside; `z_i` from `S_i + p_ie` until a kind serving `i`'s bench and the plates' storage is at work. Placement: the bench of least planned work per instrument + 60 per step of the experiment whose type the bench lacks. Carrier order ucf; queues and admission srtf.
  - Implementation: `car.rs` (the cost; the plates' places from `on_enqueue`, their storage from `on_route`), `place.rs` (placement), `units.rs` (reach, shifts). Stated: the constants 30, 1/2, 60 are tuned; a plate already at the candidate needs no unit; without carriers `g` is now, no move is a person's and `z` is 0, so it routes by earliest finish.
  - L2: `tests/it/textbook/carrier/car.rs`: a person-only move is avoided when the arm's alternative finishes within 30 minutes and taken beyond (hand-worked against earliest start); placement keeps each experiment on the bench with its type, with or without carriers; without carriers it waits for a fast busy instrument where earliest start takes the slow idle one.

- [x] [x] **36. mixed** (`carrier/mixed.rs`, native `Mixed`): implemented to its definition (issue #148).
  - Definition: carrier order, admission and storage placement as car. An instrument with a hotel serves the waiting entry of least prw key `K_x`; any other (storage included) as car (srtf). When entry `e` is ready at `o` at `t`, each candidate `i`: if `i` has a hotel with a free place for `e`'s plates now (slots less finished plates less plates waiting in it, as ucf counts room), `Delta_i` = ewr's `S_i + p_ie + p_ie x sum over J_i of K_e / K_x` with the arrival `t + tau_i` replaced by `g_i + tau_oi` (`g_i` as car computes it); else `Delta_i = Gamma_i`, car's cost. Route to the least `Delta_i`; ties ewr's (earliest start, then lowest id) when every tied candidate is priced by ewr's cost, else car's (first in candidate order).
  - Implementation: `mixed.rs` holds car's own session (`car::Places`: its places, order, admission, carrier order, placement, `Places::cost` for `Gamma_i`, `car::arrival` for `g_i + tau_oi`) and prw's `PricedOrder` (`least_key`, the pools' prices); `priced::ewr_cost` is ewr's per-candidate cost with the arrival as a parameter (ewr passes `now + transit`); `ucf::has_room` the free place. Stated: plates routed to a hotel and still travelling take no place in it.
  - L2: `tests/it/textbook/carrier/mixed.rs`: a free-hotel instrument priced by ewr against a bare one by car, the arrival waiting for the person's shift, a hotel place free while its instrument works and a full hotel priced as bare (hand-worked). `mixedsame.rs`: with no hotel anywhere its seeded weeks (small lab with and without `stack = 0`, workcells with `stack = 0`) are car's timetable; with a free hotel place everywhere and carriers never binding they are those of ewr's routing with prw's dispatch at the hoteled instruments (a test-only composition of the shipped sessions).

---

## Progress: 35 rules native on the event core (32 named algorithms, 3 stated simlab heuristics); critical is merged into heft
