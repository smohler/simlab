// The rule picker shows the rule that runs. critical was merged into heft (rebuild slice 10), so it
// is in no group; a params.json naming it loads as heft, and the picker shows heft.
import { it, expect, beforeEach } from "vitest";
import { bindRulePicker } from "../../../apps/render/widgets/rulepicker.js";
import { loadParamsFile } from "../../../lib/settings/params.js";
import { SCHEDULER_NAMES, ruleLabel } from "../../../lib/settings/schedulers.js";
import { getValue, resetStore, setValue } from "../../../lib/settings/store.js";

beforeEach(() => resetStore());

const values = (sel: HTMLSelectElement): string[] => [...sel.options].map((o) => o.value);

it("offers the 29 rules and no alias while the store holds an offered rule", () => {
  const sel = bindRulePicker();
  expect(values(sel)).toEqual(SCHEDULER_NAMES);
  expect(sel.value).toBe(getValue("scheduler_type"));
});

it("shows critical as heft, the rule it was merged into", () => {
  const sel = bindRulePicker();
  loadParamsFile('{ "scheduler_type": "critical" }');
  expect(values(sel)).toEqual(SCHEDULER_NAMES);
  expect(sel.value).toBe("heft");
  expect(sel.options[sel.selectedIndex].title).toBe(ruleLabel("heft"));
  setValue("scheduler_type", "fcfs");
  expect(sel.value).toBe("fcfs");
});
