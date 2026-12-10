// What a report says about the page at the moment it is opened. A part of the page that knows
// something worth reporting offers it here (`offerFacts`); one that throws is reported as having
// thrown, because a broken page is exactly when a report is written.
declare const SIMLAB_COMMIT: string | undefined;

type Facts = () => [string, string][];
const sources: Facts[] = [];

export function offerFacts(fn: Facts): void {
  sources.push(fn);
}

/** The commit the page was built from (`just build::web` defines it). */
function build(): string {
  return typeof SIMLAB_COMMIT === "undefined" ? "unknown" : SIMLAB_COMMIT;
}

function own(): [string, string][] {
  const desktop = (window as { simlabDesktop?: boolean }).simlabDesktop === true;
  return [
    ["build", build()],
    ["running in", desktop ? "the desktop app" : "a browser"],
    ["browser engine", navigator.userAgent],
    ["window", `${window.innerWidth} x ${window.innerHeight}`],
    ["view", `${document.body.dataset.view ?? "?"}${document.body.classList.contains("sheet-open") ? `, ${document.getElementById("sheet-title")?.textContent} sheet open` : ""}`],
  ];
}

function read(fn: Facts): [string, string][] {
  try {
    return fn();
  } catch (e) {
    return [["state unreadable", String(e)]];
  }
}

export function facts(): [string, string][] {
  return [own, ...sources].flatMap(read);
}
