// The few element builders the Lab and Import sheets share: an element with a class and text,
// a button that reads as a link, and an outlined button.
export function el<K extends keyof HTMLElementTagNameMap>(tag: K, cls: string, text = ""): HTMLElementTagNameMap[K] {
  const e = document.createElement(tag);
  e.className = cls;
  if (text) e.textContent = text;
  return e;
}

function clickable(cls: string, text: string, act: () => void): HTMLButtonElement {
  const b = el("button", cls, text);
  b.type = "button";
  b.addEventListener("click", act);
  return b;
}

/** A button that reads as a link: an action inside a sentence or a sheet's header. */
export function textButton(text: string, act: () => void): HTMLButtonElement {
  return clickable("link", text, act);
}

/** An outlined button; `primary` fills it, for the one action a panel exists for. */
export function button(text: string, act: () => void, primary = false): HTMLButtonElement {
  return clickable(primary ? "btn btn-primary" : "btn btn-compact", text, act);
}
