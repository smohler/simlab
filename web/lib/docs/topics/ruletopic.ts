// One scheduling rule's book entry. Its title is the name the Rules picker shows, its summary
// IS the rule's one-line label (lib/settings/schedulers.ts, the same line the picker and the
// command line show), so the book cannot claim more for a rule than the picker does. Its facts
// line says what it decides at the storage gate and at an instrument, and the value a settings
// file names it by.
import { ruleLabel, ruleName } from "../../settings/schedulers.js";
import type { TopicDoc } from "../types.js";

export function ruleTopic(name: string, decides: string, body: string[], see: string[]): TopicDoc {
  return {
    id: `sched-${name}`,
    title: ruleName(name),
    chapter: "schedulers",
    facts: `${decides} · Setting value: ${name}`,
    summary: ruleLabel(name),
    body,
    see,
  };
}
