// The one click-to-explain control: a button that says whether its panel is open
// (`aria-expanded`), names the panel it controls, opens one panel at a time, and closes on
// Escape (focus back on its trigger) or a click outside.
import { it, expect, beforeEach } from "vitest";
import { infoButton, popover } from "../../../apps/render/widgets/popover.js";

// A click outside closes whatever a previous test left open.
beforeEach(() => {
  document.body.replaceChildren();
  document.body.click();
});

function mount(text = "What this means.") {
  const b = document.createElement("button");
  b.textContent = "45.4 h";
  const p = popover(b);
  p.set(text);
  document.body.appendChild(p.root);
  return p;
}

const esc = (): KeyboardEvent => {
  const e = new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true });
  document.body.dispatchEvent(e);
  return e;
};

it("is closed at rest, and its trigger says so and names its panel", () => {
  const p = mount();
  expect(p.panel.hidden).toBe(true);
  expect(p.trigger.getAttribute("aria-expanded")).toBe("false");
  expect(p.trigger.getAttribute("aria-controls")).toBe(p.panel.id);
  expect(document.getElementById(p.panel.id)).toBe(p.panel);
  expect(p.trigger.type).toBe("button");
});

it("toggles open and closed on click, with aria-expanded following", () => {
  const p = mount("Each of the week's 900 experiments took 2,723.0 minutes.");
  p.trigger.click();
  expect(p.panel.hidden).toBe(false);
  expect(p.trigger.getAttribute("aria-expanded")).toBe("true");
  expect(p.panel.textContent).toBe("Each of the week's 900 experiments took 2,723.0 minutes.");
  p.trigger.click();
  expect(p.panel.hidden).toBe(true);
  expect(p.trigger.getAttribute("aria-expanded")).toBe("false");
});

it("closes on Escape, puts focus back on its trigger, and marks the key handled", () => {
  const p = mount();
  p.trigger.click();
  document.body.focus();
  const e = esc();
  expect(p.isOpen()).toBe(false);
  expect(p.trigger.getAttribute("aria-expanded")).toBe("false");
  expect(document.activeElement).toBe(p.trigger);
  // So a page-level Escape (the drill-in's back) leaves this press alone.
  expect(e.defaultPrevented).toBe(true);
  // With nothing open, Escape is not this control's to handle.
  expect(esc().defaultPrevented).toBe(false);
});

it("opens one at a time, and closes on a click outside", () => {
  const a = mount("a");
  const b = mount("b");
  a.trigger.click();
  b.trigger.click();
  expect([a.isOpen(), b.isOpen()]).toEqual([false, true]);
  expect(a.trigger.getAttribute("aria-expanded")).toBe("false");
  b.panel.click();
  expect(b.isOpen()).toBe(true);
  document.body.click();
  expect(b.isOpen()).toBe(false);
});

it("gives the info button an accessible name and the same behaviour", () => {
  const info = infoButton("About this rule", { className: "pop-wide" });
  document.body.appendChild(info.root);
  expect(info.trigger.getAttribute("aria-label")).toBe("About this rule");
  expect(info.root.classList.contains("pop-wide")).toBe(true);
  info.trigger.click();
  expect(info.trigger.getAttribute("aria-expanded")).toBe("true");
});
