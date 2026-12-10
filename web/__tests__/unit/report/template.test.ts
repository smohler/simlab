// The repository's bug template has the shape of the report the page's button writes (#73),
// so a report typed by hand from the command line reads like one the page prefilled.
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { expect, it } from "vitest";
import { body } from "../../../lib/bugreport/issue.js";

const TEMPLATE = resolve(__dirname, "../../../../.github/ISSUE_TEMPLATE/bug_report.md");
const headings = (text: string) => text.split("\n").filter((l) => l.startsWith("### "));

it("names the page's report sections in the page's order, with its bug label", () => {
  const page = body({ title: "t", said: "s", facts: [["view", "lab"]], trail: [], host: ["up"] });
  const template = readFileSync(TEMPLATE, "utf8");
  expect(headings(template)).toEqual(headings(page));
  expect(template).toMatch(/^labels: bug$/m);
});

it("keeps every hint outside a code block, where markdown hides it", () => {
  const template = readFileSync(TEMPLATE, "utf8");
  const fenced = template.split("```").filter((_, i) => i % 2 === 1);
  expect(fenced.filter((block) => block.includes("<!--"))).toEqual([]);
});
