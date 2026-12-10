// Tooltip portal system - renders tooltips outside stacking contexts
// This solves the z-index trap where tooltips inside position:fixed panels can't escape

let tooltip: HTMLDivElement | null = null;
let currentLabel: HTMLElement | null = null;
let hideTimeout: number | null = null;

function createTooltip(): HTMLDivElement {
  const el = document.createElement("div");
  el.id = "tooltip-portal";
  el.style.cssText = `
    position: fixed;
    width: 240px;
    padding: 10px 12px;
    background: rgba(38, 42, 54, 0.98);
    border: 1px solid #3a3e52;
    border-radius: 6px;
    color: #e0e4f0;
    font-size: 11px;
    line-height: 1.5;
    z-index: 99999;
    white-space: normal;
    pointer-events: none;
    opacity: 0;
    transition: opacity 0.15s ease;
    box-shadow: 0 6px 20px rgba(0, 0, 0, 0.5);
  `;
  document.body.appendChild(el);
  return el;
}

function positionTooltip(label: HTMLElement, tooltipEl: HTMLDivElement): void {
  const rect = label.getBoundingClientRect();
  const left = rect.right + 12;
  const top = rect.top + rect.height / 2;

  tooltipEl.style.left = `${left}px`;
  tooltipEl.style.top = `${top}px`;
  tooltipEl.style.transform = "translateY(-50%)";
}

function showTooltip(label: HTMLElement): void {
  if (!tooltip) {
    tooltip = createTooltip();
  }

  const tipText = label.getAttribute("data-tip");
  if (!tipText) return;

  if (hideTimeout) {
    clearTimeout(hideTimeout);
    hideTimeout = null;
  }

  currentLabel = label;
  tooltip.textContent = tipText;
  positionTooltip(label, tooltip);

  // Delay appearance
  setTimeout(() => {
    if (tooltip && currentLabel === label) {
      tooltip.style.opacity = "1";
    }
  }, 400);
}

function hideTooltip(): void {
  if (!tooltip) return;

  tooltip.style.opacity = "0";
  currentLabel = null;

  // Clean up after fade
  hideTimeout = window.setTimeout(() => {
    if (tooltip && tooltip.style.opacity === "0") {
      tooltip.textContent = "";
    }
  }, 200);
}

export function initTooltips(): void {
  // Any element carrying data-tip, not just #panel labels: the render app's
  // param panel lives under #param-panel and its dist fields label with
  // <span>, so a #panel-scoped label-only selector missed every tab control.
  const labels = document.querySelectorAll<HTMLElement>("[data-tip]");

  labels.forEach((label) => {
    label.addEventListener("mouseenter", () => showTooltip(label));
    label.addEventListener("mouseleave", hideTooltip);
  });

  // Update position on scroll
  const panel = document.getElementById("panel");
  if (panel) {
    panel.addEventListener("scroll", () => {
      if (currentLabel && tooltip) {
        positionTooltip(currentLabel, tooltip);
      }
    });
  }
}
