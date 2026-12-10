// The one click-to-explain control on the page (user, 2026-11-29: an explanation is shown "only
// to someone that wants to click to learn more"). Every explanation the Lab view used to print
// at rest goes behind one of these: a number in the results strip, the ⓘ beside the rule
// picker, the Rules sheet's lede, the suggestion's reasoning, the "inputs supplied" chip.
//
// A disclosure, not a dialog: the trigger is a button carrying `aria-expanded` and
// `aria-controls`, the panel is plain text that follows it in the DOM, so reading order and tab
// order are the page's own and nothing traps focus. One panel is open at a time. Escape closes
// it and puts focus back on its trigger; a click anywhere outside closes it too.
//
// Escape is heard in the CAPTURE phase and the event is marked handled (`preventDefault`), so
// a page-level Escape (the bench drill-in's "back") can tell a press that only closed a
// popover from one meant for it.
//
// Placement is classes only (popover.css), never an inline style: below the trigger, or above
// it with `up` (the results strip sits at the bottom of the stage), and flipped to the
// trigger's right edge (`pop-end`) when the panel would run off the window.

export interface Popover {
  /** The trigger and its panel, positioned together; append this. */
  root: HTMLElement;
  trigger: HTMLButtonElement;
  panel: HTMLElement;
  /** Replace what the panel says. */
  set(content: string | Node[]): void;
  open(): void;
  close(): void;
  isOpen(): boolean;
}

export interface PopoverOptions {
  /** Open above the trigger rather than below it. */
  up?: boolean;
  /** A class for the root, beside `pop`. */
  className?: string;
}

let current: Popover | null = null;
let seq = 0;
let listening = false;

function onKey(e: KeyboardEvent): void {
  if (e.key !== "Escape" || !current) return;
  const was = current;
  was.close();
  was.trigger.focus();
  e.preventDefault();
  e.stopPropagation();
}

function onClick(e: MouseEvent): void {
  if (current && !current.root.contains(e.target as Node | null)) current.close();
}

function listen(): void {
  if (listening) return;
  listening = true;
  document.addEventListener("keydown", onKey, true);
  document.addEventListener("click", onClick);
}

/** Past the window's right edge, the panel hangs from the trigger's right edge instead. */
function place(root: HTMLElement, panel: HTMLElement): void {
  root.classList.remove("pop-end");
  root.classList.toggle("pop-end", panel.getBoundingClientRect().right > window.innerWidth - 8);
}

/** Make `trigger` open and close a panel of its own. */
export function popover(trigger: HTMLButtonElement, opts: PopoverOptions = {}): Popover {
  listen();
  const root = document.createElement("span");
  root.className = ["pop", opts.up ? "pop-up" : "", opts.className ?? ""].filter(Boolean).join(" ");
  const panel = document.createElement("div");
  panel.className = "pop-panel";
  panel.id = `pop-${++seq}`;
  panel.hidden = true;
  trigger.type = "button";
  trigger.setAttribute("aria-expanded", "false");
  trigger.setAttribute("aria-controls", panel.id);
  root.append(trigger, panel);
  const p: Popover = {
    root, trigger, panel,
    set: (content) => panel.replaceChildren(...(typeof content === "string" ? [text(content)] : content)),
    open: () => {
      if (current && current !== p) current.close();
      panel.hidden = false;
      trigger.setAttribute("aria-expanded", "true");
      current = p;
      place(root, panel);
    },
    close: () => {
      panel.hidden = true;
      trigger.setAttribute("aria-expanded", "false");
      if (current === p) current = null;
    },
    isOpen: () => !panel.hidden,
  };
  trigger.addEventListener("click", () => (p.isOpen() ? p.close() : p.open()));
  return p;
}

/** A paragraph of the panel's text. */
export function text(s: string, cls = "pop-text"): HTMLParagraphElement {
  const para = document.createElement("p");
  para.className = cls;
  para.textContent = s;
  return para;
}

/** The ⓘ button: a popover whose trigger is a small round "i", named for what it explains. */
export function infoButton(label: string, opts: PopoverOptions = {}): Popover {
  const b = document.createElement("button");
  b.className = "info-btn";
  b.setAttribute("aria-label", label);
  b.title = label;
  b.textContent = "i";
  return popover(b, opts);
}
