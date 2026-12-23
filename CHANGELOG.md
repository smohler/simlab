# Changelog

Notable changes to simlab, newest first. The log starts at the first public release; the
history before it is in git. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) (while the
version carries a pre-release label such as `-alpha.1`, the next one may change the experiment-file
or lab-manifest formats, and says so here).

## [Unreleased]

The first public release, to be tagged `v1.0.0-alpha.1`.

### Added

- The MIT licence, a NOTICE for bundled third-party files, and `cargo deny` over the
  dependency licences.
- CI on every pull request (tests, clippy, `cargo deny`), with the slow coverage checks
  nightly; the quality gate names any check it skipped.
- A static build of the web page that runs entirely in the browser, deployed to GitHub
  Pages.
- `docs/ARCHITECTURE.md`, `docs/TESTING.md`, `CONTRIBUTING.md`, a code of conduct, and
  issue and pull-request templates.
- `simlab --version`. The version is the workspace's, and the desktop app's About box shows
  the same one.
- An installed app or CLI, which has no source checkout, says by name what needs one:
  `--fidelity cloud` (bringing a fleet up), `--deploy` and `--detach` are refused naming
  `git clone` and `SIMLAB_ROOT`, the app offers no Deploy or Logs panel, and `server` will
  not start outside a checkout.
- The `simlab` CLI inside the desktop app (`simlab.app/Contents/MacOS/simlab`), linked to
  the OR-tools the app carries. The app is built for Apple silicon, macOS 15 or later.
- A release workflow: a `v*` tag builds the app, signs it with the project's Developer ID,
  notarizes and staples it, verifies it, and publishes the zip, its SHA-256 and this
  changelog's section as a GitHub release.
- The desktop app's bundle identifier, `io.github.smohler.simlab`, which names its data
  directory (`~/Library/Application Support/io.github.smohler.simlab`).
- Lab file: workcells (`[[zone]]` with `copies` and `batches`), carrier kinds (`[[carrier]]`,
  robots or people, with benches and shifts) and a `stack` per instrument. A lab without
  carriers runs exactly as before; with them, moves wait for a carrier, and the results
  report late deliveries, holding at doors and plates blocked inside an instrument.
- Experiment file: a step's `duration` as a range or a distribution, and plates discarded
  after their last step. A lab with no measurement station runs work that measures nothing.
- `--day-batch`: a generated day submitted as one batch, with its makespan.
- `--load` names the window its arrivals were drawn over, shows the busiest type and the
  short ones at each load, and scales a file of fixed submit times.
- Staffed hours: new experiments start only while people are in; one already under way
  finishes overnight. Sizing to due times reports the wait for people.
- Time to result (submission to finish) in every summary; `--compare schedulers` ranks on it.
- Rules `prw`, `ewr`, `ldr`, `ucf` and `car`; any rule as a day planned in advance
  (`planned:<rule>`), or planned again at each failure (`replanned:<rule>`); a timetable
  saved and loaded as JSON.
- A day as a planning problem with its checker, and a CP-SAT planner (`cpsat` feature,
  OR-tools). The desktop app carries OR-tools inside it.
- Planned days by CP-SAT (`planned:cpsat`, `replanned:cpsat`, with `--plan-objective` and
  `--plan-budget`) in the command line and the desktop app, never the web page; `--save-plan`
  and `--follow-plan`; and a planned day's plan beside what happened (mean time to result,
  makespan, re-plans) in the summary and on the results strip. The page's settings choose the
  planner and the repair.
- The page's Start view: begin from the experiment, draw it as plate lanes, switch
  experiments on and off, say whether there is a lab, and answer "Show my week" and "What if
  instruments fail?" on the lab itself.

- Lab file: `[lab] measure = ["Plate reader", ...]`, the instrument types that measure a
  generated experiment, of any processing class. Each measurement goes to one instrument of
  those types, so each type measures in proportion to its instruments; a type the lab does not
  hold is refused by name. Without it a generated experiment is measured at any Single/Long
  instrument, as before. The page's Lab sheet sets it with a "Measured at" row, and an
  experiment file names its own measurement's class with `measure_kind`.
- A fourth `class_mix` weight, for Single/Short steps: the weights are Single/Long,
  Multi/Short, Multi/Long, Single/Short. Three weights read the fourth as 0, the default, and a
  mix with it at 0 is written as three. `--class-mix` takes 3 or 4 values, and `--sweep` takes
  `mix_single_short`.
- A sixth `node_type_ratios` share, Single/Short, after Storage, Single/Long, Multi/Short,
  Multi/Long and Trash. Five shares read the sixth as 0, the default, so the random layout holds
  no Single/Short instrument unless it is given a share. `--node-ratios` takes 5 or 6 values,
  and `--sweep` takes `single_short`.
- `storage_time`, storage's own time (default 5 minutes), apart from `single_short_time`, which
  now times Single/Short processing only. A parameters file without `storage_time` times storage
  by its `single_short_time`, the time the two shared, so it runs as it did.
- Rule `mixed`, for labs where some instruments have a plate hotel and others none: a ready
  step is priced by `ewr`'s cost where the hotel has a free place (the arrival when a carrier
  can bring it, as `car` computes it) and by `car`'s cost elsewhere; an instrument with a hotel
  serves in `prw`'s order; carrier order, admission and storage placement are `car`'s. With no
  hotel anywhere it is `car`.

### Changed

- Storage is its own capacity, `capacity = "storage"`, and Single/Short is a processing class
  like Single/Long, Multi/Short and Multi/Long (a single-plate reader), no longer storage. An
  instrument's class is capacity × duration; storage and trash take no `duration`, and `holds`
  is storage's alone. Results name storage's row `Storage` and trash's `Trash`.
- An experiment file's step `kind` is a class name: `Single/Short`, `Single/Long`,
  `Multi/Short`, `Multi/Long`, `Storage` or `Trash`, in any case. Export writes class names.
- The shipped labs and the page's example work are reclassed by how each instrument takes
  plates: liquid handlers are Multi/Long, plate washers Single/Long and single-plate readers
  Single/Short, and `labs/large.toml`'s fluorescence readers are a Multi/Long "Stacker reader".
  `labs/small.toml` gains a Multi/Short centrifuge (14 instruments). The three labs name their
  measuring types with `[lab] measure`.
- `labs/large.toml`'s storage "Plate Stacker N/S-1..4" are renamed "Plate hotel N/S-1..4", so
  the name no longer reads as the "Stacker reader" type.
- The page's Work editor offers all four processing classes for a step and for its
  measurement.
- `simlab -t` and every `--plot` write to the current directory instead of `~/Downloads`.
- `--bench` writes its reports to the checkout's `docs/benchmarks`, and outside a checkout
  to the current directory, instead of making `docs/benchmarks` wherever it runs.
- A params file naming a rule this build lacks is refused, as `--scheduler` refuses it, instead
  of running fcfs; so are the server's runs and the page's.

### Removed

- Lab files of the earlier class model, whose store was a `single`/`short` instrument, are
  refused by name ("the lab has no storage instrument"), never reinterpreted. There is no
  migration: state the store as `capacity = "storage"`.
- The old step kinds `liquid`, `liquidfast`, `liquidslow`, `incubate` and `measure` are refused
  in an experiment file and by the fleet, whose devices register under class names; the refusal
  names the classes to use.

[1.0.0-alpha.1]: https://github.com/smohler/simlab/releases/tag/v1.0.0-alpha.1
