<img src="crates/desktop/icons/icon.png" alt="simlab icon" width="96">

# simlab

[![CI](https://github.com/smohler/simlab/actions/workflows/ci.yml/badge.svg)](https://github.com/smohler/simlab/actions/workflows/ci.yml)
[![Licence: MIT](https://img.shields.io/badge/licence-MIT-blue.svg)](LICENSE)

simlab simulates a week in an automated laboratory. Experiments arrive, robots carry their plates between instruments, instruments fail, and queues build up. You bring a lab and the work it has to do (or let simlab draw both), and it tells you what happens: how long results take, where plates wait, and how busy each instrument is.

A simulated week runs in well under a second, so you can ask the same question of many labs, loads and scheduling rules.

**[Try it in your browser](https://smohler.github.io/simlab/)**: the web page, running entirely on your machine with nothing to install.

![The Lab view: five benches of instruments, a plate carried between two of them, the week's utilization by class and hour, and the week's results in one strip of numbers](docs/images/lab-view.png)

## What you can ask it

- **How long do results take?** Time from submission to result, waiting, and how busy each instrument is over the week.
- **What lab do I need?** Labs of every size running the same week, growing the kind of instrument the work was short of.
- **How much can my lab do?** Your lab with fewer and more experiments a week.
- **Which scheduling rule is fastest?** 35 rules on the same lab and the same work.
- **What if instruments fail?** The same week with more failures, and how the work reroutes.
- **Mixed or specialized benches?** The question simlab was built for: does spreading instrument types across benches make a lab more resilient to failures?

simlab measures; it does not grade. There are no pass marks. You read the figures and decide.

## Get started

[mise](https://mise.jdx.dev) installs the pinned tools (Rust with its wasm target, just, bun, qlty, wasm-pack).

```bash
git clone https://github.com/smohler/simlab.git
cd simlab
mise install
```

Without mise, install Rust, [just](https://just.systems) and [bun](https://bun.sh) yourself, then the WebAssembly target and wasm-pack, which the web page and the desktop app need (the engine runs in the page as WebAssembly):

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-pack --version 0.13.1
```

`mise.toml` lists the exact versions CI uses.

Then pick a way in. All three run the same engine.

```bash
just run::web        # the web page, at http://localhost:3030
just run::app        # the desktop app, macOS only (just update::app installs it in /Applications)
just run::sim        # one default week in the terminal; takes any simlab flag
```

**On the page**, the Start view asks what your lab runs (one experiment many times, a few different ones, or something different every time) and then lists the questions above. Each opens where it is answered: the Lab view (your lab, live, with the week's results under it), the Work sheet (your experiments), or Compare (sizing, load, levers, failures, layouts). Click any number to see what it means.

**On the command line**, `just build::cli` puts the binary at `target/release/simlab`, and `simlab --help` lists every flag.

**Shipped builds** have the CP-SAT planner, which needs [OR-tools](https://developers.google.com/optimization) installed when they are built (`brew install or-tools`, or `ORTOOLS_PREFIX` naming another installation): `just update::cli` and `just build::app` / `just update::app`. The app carries OR-tools inside it, so the installed app needs none, and it carries the CLI too, at `simlab.app/Contents/MacOS/simlab`, linked to the same libraries. The app is built for Apple silicon only. Everything else (`just build`, `just run`, `just test`, `just check`) builds without it.

The server on :3030 serves the page and its API together. Don't also run `npx serve`: the page would load, but every API call would fail.

## Your own lab and your own work

Without either, simlab draws a lab from its parameters (benches × instruments per bench) and 900 random experiments. Both can be stated instead.

**A lab** is a TOML file, bench by bench and instrument by instrument. [`labs/small.toml`](labs/small.toml) documents the format, and [`labs/workcells.toml`](labs/workcells.toml) one process on N identical workcells. On the page, click any instrument to edit it, or import and export the same file.

A lab says which instrument types measure a generated experiment, under `[lab]`:

```toml
[lab]
name = "Small Screening Lab"
measure = ["Plate reader", "Imager"]
```

Each generated experiment's measurement then goes to one instrument of those types, whatever its class: a Single/Short plate reader reads one plate at a time, a Multi/Long stacker reader all of an experiment's plates together. Each type measures in proportion to how many instruments of it the lab has. Without `measure`, a generated experiment is measured at any Single/Long instrument, an incubator included; the random layout always measures there. An experiment file names its own measurement (`measure_type`, and `measure_kind` for a class other than Single/Long), so `measure` changes only generated work.

A lab file written for simlab's earlier class model, whose store was a `single`/`short` instrument, is refused by name, not reinterpreted: state the store as `capacity = "storage"`.

**The work** is a JSON file of experiments:

```json
{
  "experiments": [
    {
      "name": "assay",
      "count": 200,
      "samples": 2,
      "due_in": 240,
      "steps": [
        { "kind": "Multi/Long",  "samples": [0, 1], "deps": [], "duration": 15 },
        { "kind": "Single/Long", "samples": [0, 1], "deps": [0], "duration": 30 }
      ]
    }
  ]
}
```

That is 200 two-plate assays over the run's duration (`sim_duration`: a week unless the parameters say otherwise), each due four hours after it arrives: a step on both plates together (Multi/Long, such as a liquid handler's deck), then a long one on each plate (Single/Long, such as an incubator), and then each plate is measured. A step's `kind` is a class name: `Single/Short`, `Single/Long`, `Multi/Short`, `Multi/Long`, `Storage` or `Trash`. The old instrument words (`liquid`, `liquidfast`, `liquidslow`, `incubate`, `measure`) are refused. Results are reported per `name`.

```bash
simlab --lab labs/small.toml --experiments week.json                   # how this lab handles this work
simlab --size-lab --experiments week.json --until on-time              # the smallest lab that meets every due time
simlab --load --lab labs/small.toml --experiments week.json            # this lab at a quarter to four times the work
```

Long-lived work is supported too: steps released on a schedule (`release_at`), steps that expire if not started in time (`expires`), repeats (`repeat`), work that spawns more work (`spawns`), and per-instrument opening hours, setup, batching, breakdowns and operators in the lab file. Stating none of them changes nothing.

## How it works

**The lab** is benches of instruments. An instrument's class is its capacity (one plate at a time, or all of a step's plates together) times its duration (short or long): four processing classes. Storage and trash are the two capacities that work on no plate and take no duration:

| Class | Default minutes | Typical instruments |
|---|---|---|
| Storage | 5 (`storage_time`) | plate hotels: where every plate starts and ends; every lab needs one (`capacity = "storage"`) |
| Single/Short | 5 (`single_short_time`) | a single-plate reader |
| Single/Long | 30 (`single_long_time`) | an incubator, a washer, a thermal cycler, an imager |
| Multi/Short | 15 (`multi_short_time`) | a short centrifuge spin, an acoustic dispenser |
| Multi/Long | 45 (`multi_long_time`) | a liquid handler, a stacker reader, a long centrifuge spin |
| Trash | none | disposal; every lab needs one |

The class says how an instrument takes plates, not what it does. An instrument may also name its type (Washer, Incubator, Plate reader), a pool within its class, and a step may ask for one; its name (Cytomat 3) is only a label. Measuring is a role, not a class: the lab names the types that measure (`[lab] measure`, above). Moving a plate takes 0.5 minutes within a bench and 2 between benches by default.

The random layout lays out storage, Single/Long, Multi/Short, Multi/Long and trash by the shares in `node_type_ratios`; a sixth share gives it Single/Short instruments, and is 0 by default. Each processing step of a generated experiment takes a class weighted by `class_mix`: Single/Long, Multi/Short, Multi/Long and Single/Short, by default 1, 1, 1 and 0. A weight on a class the lab lacks is refused by name.

**The work.** Each experiment's plates are retrieved from storage, processed in one or more steps, some measured, and then returned or thrown away. A generated experiment's whole plan is drawn when it arrives, so no scheduling rule can change how much work there is.

**Queues** form at each instrument. When a step is ready, the rule routes it to an instrument; when an instrument frees up, the rule picks whom it serves next. A running step is never interrupted.

**Failures** strike processing steps with probability `fail_rate` (2%). The instrument is down for `downtime` (60 minutes), and the failed step and everything waiting there are routed again.

## Reading a result

Part of the default week's output (seed 42):

```
Experiments:     900
Completed:       900
Rerouted:        20 (2.2%)
Deadlines:       864 of 900 met, 36 missed (worst by 32.3 min)
Avg time:        69.3 min
Avg complexity:  3.8 visits/exp
Exec efficiency: 95.1%
Facility util:   5.8%
```

- **Exec efficiency**: once an experiment has started, the share of its time spent on instruments rather than travelling or waiting.
- **Facility util**: how busy the instruments were.
- **Avg complexity**: instrument visits per experiment, the main driver of exec efficiency.

The two percentages pull against each other: more instruments shorten waits but leave more of them idle. The default lab is deliberately lightly loaded; load it to see the trade-off.

## Command line

```bash
simlab -s 123 -v                                    # another seed, verbose
simlab --seeds 10                                   # ten seeds: each figure's mean and range
simlab -t                                           # write simlab_params.json to this folder
simlab -p params.json --scheduler edf               # your parameters, one rule
simlab --compare schedulers fcfs,sjf,edf            # rules side by side
simlab --day-batch                                  # every experiment submitted at once, when the lab opens; prints the makespan
simlab --day-batch --scheduler planned:srtf         # the day planned with srtf, then that plan followed through failures
simlab --day-batch --scheduler replanned:srtf       # the same, the rest of the day planned again at each failure
simlab --day-batch --scheduler planned-nd:srtf      # followed non-delay: no instrument idles while a plate waits
simlab --day-batch --scheduler planned:cpsat --plan-objective makespan --plan-budget 10   # planned by CP-SAT (shipped builds)
simlab --day-batch --scheduler planned:srtf --save-plan day.json   # plan once, then follow it again:
simlab --day-batch --follow-plan day.json -p other-failures.json   # the same day under other failures
simlab --experiments week.json --schedule out.json  # the timetable, step by step
simlab --size-lab --experiments week.json --pick 8  # the 8-instrument lab, as a file for --lab
simlab --kind Imager --size-lab --lab my.toml --experiments week.json   # imagers per bench
simlab --sweep dist_balance=11                      # mixed to specialized benches, in 11 steps
simlab --sweep fail_rate=0.01:0.10:0.03             # any parameter, min:max:step
```

### Scheduling rules

The default is `fcfs`. 32 rules are the algorithm their name says; `adaptive`, `benchaware` and `momentum` are simlab's own heuristics and say so.

| Group | Rules |
|---|---|
| Basic | `random` `fcfs` `lcfs` `roundrobin` `balanced` `shortestqueue` |
| Priority and shares | `priority` `multilevel` `mlfq` `lottery` `stride` `cfs` `lookahead` `adaptive` `momentum` |
| Time and deadlines | `edf` `dms` `rms` `llf` `sjf` `ljf` `srtf` `lrtf` `hrrn` `wfq` `coffman` `prw` |
| Placement | `heft` `mct` `benchaware` `ewr` `ldr` |
| Carriers | `ucf` `car` `mixed` |

Any rule can also plan the day in advance: `planned:<rule>` (e.g. `planned:srtf`) runs the rule on the day with no failures, records the timetable it made (each instrument's order of work, where each step goes, the order of admission), then runs the day following that timetable. A failure keeps the work at its instrument until the repair, and everything after it shifts right in the same order (right-shift repair). `replanned:<rule>` repairs differently: at each failure the rest of the day is planned again, by the rule's own run from that instant with no further failures. `reinserted:<rule>` changes only the failed instrument's work (insertion repair): each of its steps not yet started is inserted again, on that instrument or another of its type, where it least increases the weighted completion times of the sequence it joins (projected with planned minutes, each experiment weighed as `ewr` weighs it), and the rest of the plan stays as it was. `planned-nd:<rule>` and `reinserted-nd:<rule>` follow those two plans NON-DELAY: an instrument never stays idle while a plate waits in its queue. It serves the step its plan serves next if it is there; else a step the plan does not give it; else, of those waiting, the one its plan comes to first. Routing, admission order and the repair are the plan's, and with no failures each is the rule's own day.

In place of a rule the day can be planned by CP-SAT (OR-tools' constraint solver): `planned:cpsat`, `replanned:cpsat`, `reinserted:cpsat`, `planned-nd:cpsat` and `reinserted-nd:cpsat`. `--plan-objective` says what it minimises (`time-to-result`, the default: the total of every experiment's time to result; or `makespan`) and `--plan-budget` how long it searches each time it plans, in CP-SAT's deterministic time (about a second each on one worker, so one budget gives one plan on any machine; the solver's own setup is not counted, and a large day takes far longer than its budget). The params file says the same as `plan_objective` and `plan_budget`. `--save-plan FILE` writes the day's plan before following it; `--follow-plan FILE` follows a saved plan instead of planning again, refused unless it is a plan of that run's day (its lab, work and seed). A planned day prints its plan beside what happened: the plan's mean time to result and makespan, the run's, and how many times the day was planned again.

**Where each planner is.** A rule's simulation plans everywhere: the command line, the desktop app and the web page. CP-SAT plans in the command line and the desktop app built with it (`just update::cli`, `just build::cli-cpsat`, the shipped app), and never on the web page: the page's engine is WebAssembly, and OR-tools has no build for it. A build without CP-SAT refuses `planned:cpsat` by name, saying how to get it.

A rule that ranks on something the work doesn't say (a deadline for `edf`, tickets for `lottery`) switches it on for generated work and says so under "Inputs supplied"; an experiments file without it is refused by name. At the default load the queues are short and most rules score alike. The page's Help view describes each rule.

## Running on containers

A run can also be executed by a local fleet of containers instead of in-process. It uses Docker and Floci (an AWS emulator) and needs the AWS CLI, but no AWS account.

```bash
cargo build -p bridge              # once: the program that drives the fleet
just run::sim --deploy up          # start the fleet, and leave it up
just run::sim --fidelity cloud     # run on it
just run::sim --deploy down        # take it down again
```

The page's Deploy panel does the same. The fleet uses port 8000.

The fleet is built and driven from a source checkout (`git clone https://github.com/smohler/simlab`): run these from inside one, or set `SIMLAB_ROOT` to it. An installed simlab (the app, or its CLI) has none, so it refuses `--fidelity cloud`, `--deploy` and `--detach` by name and offers no Deploy or Logs panel.

### What the fleet exposes

The fleet is a local emulator for development, not a deployment. Nothing in it has a login, and it is meant to run on a machine you trust:

- **Floci runs as root with the Docker socket mounted** (`-u root -v /var/run/docker.sock:...`), because it starts the k3s and postgres containers itself. Anything that controls Floci controls the machine's Docker.
- **The k3s API is published on `0.0.0.0:6500`**, by Floci, not by simlab, so it is reachable from the local network. It still requires the cluster's client certificates. Run the fleet on a network you trust, or firewall that port.
- simlab's own publishes are on loopback only: Floci's AWS API on `127.0.0.1:4566` and the queue relay on `127.0.0.1:8000`. Floci also publishes its image registry on `127.0.0.1:5100`. The RDS postgres publishes no port on the host; its endpoint is an address on Docker's bridge network.
- **The queue server (`net/server`) and the state service (`net/database`, port 9090 inside the cluster) have no authentication.** Anything that reaches them can submit, read and change a run.
- The credentials in the code are emulator dummies, not secrets: the AWS keys `test`/`test` that every local AWS emulator accepts, and the postgres password `simlab-local` for a database that dies with the fleet.
- The fleet's images (`deploy/`) run as an unprivileged user, uid 10001.

## Where it is headed

The command line, the desktop app and the web page are presentation layers over one engine, and none owns the simulation. They differ in whom they serve: the command line serves agents, the desktop app engineers designing a lab, the web page people running a lab of their own.

The long-term goal is a real lab behind them: instruments as containers, a distributed database, commands to networked devices, and live telemetry in place of simulated results. **That is far off.** Today the fleet's devices only wait out each step's duration, nothing connects to a real instrument, and the server has no login and listens on this machine only.

## Security model

simlab is a tool for one person on their own machine. The server has no login and serves loopback only: it refuses to start on a public address unless `SIMLAB_ALLOW_HOSTS` names the hosts it should answer to, and it turns away requests addressed to any other host. The browser demo has no server at all. The container fleet is a local emulator, not a deployment; [What the fleet exposes](#what-the-fleet-exposes) says what it opens on your machine.

## Development

| Command | Does |
|---|---|
| `just build` | CLI, server and web page (`::app` for the desktop app, `::clean`) |
| `just test` | Rust and web tests (`::cli`, `::bench`, `::prof`) |
| `just check` | full static analysis (`::done` for pass or fail only) |
| `just run` | one default run (`::web`, `::app`, `::stop`) |
| `just update` | rebuild and put live |

| Path | Holds |
|---|---|
| `crates/` | the engine: `model` (lab, parameters), `workload` (arrivals, plans, the experiment file), `engine` (events, rules), `analysis` (sizing, reports), `desktop`, and helpers |
| `src/` | the CLI, the server, and the code that drives the fleet |
| `wasm/`, `web/` | the browser build and the page |
| `net/`, `deploy/` | the container fleet and its images |
| `labs/` | example labs |
| `tests/it/` | integration tests, including a hand-worked textbook scenario for every rule |

[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) has the architecture and the design decisions, and [docs/TESTING.md](docs/TESTING.md) how it is tested. [CONTRIBUTING.md](CONTRIBUTING.md) says how to set up and send a change; [CHANGELOG.md](CHANGELOG.md) lists what changed in each release. Known gaps are [GitHub issues](https://github.com/smohler/simlab/issues).

## Reporting a bug

Use **Report a bug** in the header of the page or the app, or open an [issue](https://github.com/smohler/simlab/issues/new/choose) from its template. The button opens a prefilled GitHub issue with your recent actions and the run's state, which you can read before submitting.

## License

simlab is released under the MIT License; see [LICENSE](LICENSE). Copyright (c) 2026 smohler. The bundled IBM Plex Mono font is under the SIL Open Font License ([NOTICE](NOTICE) lists it and the origin of everything else).
