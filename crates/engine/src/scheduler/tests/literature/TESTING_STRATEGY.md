# How the scheduling rules are tested

**One layer: the textbook property, through the full engine.** Each rule's acceptance tests
live in `tests/it/textbook/<group>/<rule>.rs`. A test runs a declared lab (TOML) on a declared
experiment file (JSON) through `engine::run`, exactly as `simlab --lab L --experiments E` does
(`tests/it/harness/`), and asserts on the timetable: who started when, on which instrument.

Every test:
- names the algorithm's source and the property it pins;
- works the expected outcome out by hand in its doc comment;
- asserts the scenario's preconditions first, so a failure is the property's;
- FAILED on the code before the fix. A test that passes on a rule that is not yet the
  algorithm proves nothing.

Every textbook test now runs un-ignored (`cargo test --test it textbook`). A rule is done when
its tests pass; a rule whose test fails again has regressed.

## What this replaced, and why

This file used to recommend a "Layer 1" of isolated calls: `scheduler.select_node(...)` with
hand-built inputs, asserted against the algorithm's rule. That layer, together with suites
asserting that the 30 rules give different numbers, passed for years while the 2026-11-28
audit found no rule implementing its algorithm in a real run: the engine books instrument
time ahead of the clock, so the calls those tests made never happen the way they were made,
and the inputs they handed in (service-time labels, a proxy) are not physical work.

Forbidden:
- asserting that rules differ, or a count of behavioural classes;
- calling a rule with a context no engine path builds, or a hook the engine never calls;
- recording today's output as the expected value;
- asserting an order driven by a drawn label that no instrument time depends on.

Status of each rule against its definition: `CHECKLIST.md`.
