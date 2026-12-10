// The spec column's failure line (issue #15): a button that opens the failure settings it states,
// writing straight to the params store, with the line repainted from the store.
import { it, expect, beforeEach } from "vitest";
import { mountFailLine } from "../../../apps/render/shell/failline.js";
import { failureSentence } from "../../../lib/settings/summary.js";
import { getValue, onStoreChange, resetStore, setLock } from "../../../lib/settings/store.js";

beforeEach(() => {
  resetStore();
  document.body.replaceChildren();
  document.body.click();
});

/** The line as index.html declares it, painted from the store as speccol.ts paints it. */
function mount() {
  const line = document.createElement("button");
  line.id = "fail-line";
  const section = document.createElement("section");
  section.appendChild(line);
  document.body.appendChild(section);
  const paint = () => (line.textContent = failureSentence());
  onStoreChange(paint);
  paint();
  const pop = mountFailLine(line);
  return { line, pop, section };
}

const field = (panel: HTMLElement, label: string): HTMLInputElement =>
  panel.querySelector<HTMLInputElement>(`input[aria-label="${label}"]`)!;

function type(input: HTMLInputElement, value: string): void {
  input.value = value;
  input.dispatchEvent(new Event("input", { bubbles: true }));
}

it("stays in its place, closed at rest, and opens its two settings on a click", () => {
  const { line, pop, section } = mount();
  expect(section.firstElementChild).toBe(pop.root);
  expect(line.textContent).toBe("2% fail, down an hour");
  expect(pop.panel.hidden).toBe(true);
  line.click();
  expect(pop.panel.hidden).toBe(false);
  expect(line.getAttribute("aria-expanded")).toBe("true");
  expect(field(pop.panel, "Steps that fail").value).toBe("0.02");
  expect(field(pop.panel, "Down time").value).toBe("60");
});

it("writes an edit to the store, within the registry's bounds, and the line follows", () => {
  const { line, pop } = mount();
  line.click();
  type(field(pop.panel, "Steps that fail"), "0.1");
  expect(getValue("fail_rate")).toBe(0.1);
  expect(line.textContent).toBe("10% fail, down an hour");
  type(field(pop.panel, "Steps that fail"), "3");
  expect(getValue("fail_rate")).toBe(1);
  type(field(pop.panel, "Down time"), "30");
  expect(getValue("downtime")).toBe(30);
  expect(pop.panel.hidden).toBe(false);
});

it("closes on Escape and gives focus back to the line", () => {
  const { line, pop } = mount();
  line.click();
  const input = field(pop.panel, "Steps that fail");
  input.focus();
  input.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
  expect(pop.panel.hidden).toBe(true);
  expect(document.activeElement).toBe(line);
});

it("disables its fields while a deployed fleet holds them", () => {
  const { pop } = mount();
  setLock("fleet", ["fail_rate", "downtime"], "Baked into the running fleet");
  expect(field(pop.panel, "Steps that fail").disabled).toBe(true);
  expect(field(pop.panel, "Down time").title).toBe("Baked into the running fleet");
});
