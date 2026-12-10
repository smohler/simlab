// The report as GitHub takes it: the link always fits, what does not fit is said, the newest
// lines survive, and no home folder leaves the machine.
import { expect, it } from "vitest";
import { LINK_MAX, NEW_ISSUE, body, issueLink, type Report } from "../../../lib/bugreport/issue.js";
import { redact } from "../../../lib/bugreport/redact.js";

const did = (n: number) => Array.from({ length: n }, (_, i) => ({ at: "10:00:00", kind: "did" as const, text: `press button "${i}" & more` }));
const report = (over: Partial<Report> = {}): Report => ({
  title: "Lost run", said: "Deploy ate it", facts: [["view", "lab"]], trail: did(2), host: ["fleet: up"], ...over,
});
const sent = (url: string) => new URL(url).searchParams;

it("prefills the title, the bug label and the whole report when it fits", () => {
  const url = issueLink(report());
  expect(url.startsWith(`${NEW_ISSUE}?`)).toBe(true);
  expect(sent(url).get("title")).toBe("Lost run");
  expect(sent(url).get("labels")).toBe("bug");
  expect(sent(url).get("body")).toBe(body(report()));
});

it("drops the oldest lines to fit and says how many", () => {
  const url = issueLink(report({ trail: did(400) }));
  expect(url.length).toBeLessThanOrEqual(LINK_MAX);
  const text = sent(url).get("body")!;
  expect(text).toContain('press button "399"');
  expect(text).not.toContain('press button "0"');
  expect(text).toMatch(/\(\d+ older lines left out\)/);
});

it("still fits when what the person wrote does not, without splitting a character", () => {
  const url = issueLink(report({ said: "🧪".repeat(5000) }));
  expect(url.length).toBeLessThanOrEqual(LINK_MAX);
  expect(sent(url).get("body")).toContain("cut to fit a link");
  expect(sent(url).get("body")).not.toContain("\uFFFD");
});

it("has a title when none was given, and fits a title of any length", () => {
  expect(sent(issueLink(report({ title: "  " }))).get("title")).toBe("Bug report");
  expect(issueLink(report({ title: "🧪".repeat(900) })).length).toBeLessThanOrEqual(LINK_MAX);
});

it("removes home folders and cannot be broken out of its code block", () => {
  const text = body(report({ host: ["no bridge at /Users/ada/simlab/target", "``` @someone"] }));
  expect(text).toContain("…/target");
  expect(text).not.toContain("ada");
  expect(text).not.toContain("simlab/");
  expect(text.match(/```/g)).toHaveLength(6);
  expect(redact("/home/ada/x C:\\Users\\ada\\y")).toBe("…/x …\\y");
});

// Issue #65: each of these left the machine before the fix, which stripped only the home folder.
it("removes any folder, email, foreign host and address, and keeps what places the line", () => {
  const cases: [string, string][] = [
    ["archive at /opt/acme-project/target/fleet/archive/w1", "archive at …/w1"],
    ["read ~/acme-project/labs/a.toml: missing", "read …/a.toml: missing"],
    ["D:\\work\\acme\\lab.toml and \\\\share\\acme\\x", "…\\lab.toml and …\\x"],
    ["from ada.lovelace@example.org", "from <email>"],
    ["error sending request for url (http://db.acme.internal:5432/tasks)", "error sending request for url (http://<host>:5432/tasks)"],
    ["connect 192.168.4.20:8000 refused", "connect <ip>:8000 refused"],
    ["on lab-pc.corp.example.com and adas-mac.local", "on <host> and <host>"],
  ];
  for (const [line, safe] of cases) expect(redact(line)).toBe(safe);
});

it("keeps the page's own API paths, loopback, file names and figures", () => {
  const line = "POST /api/simulate -> 500 in 1.0 s at http://127.0.0.1:3030/api/console: tauri.bundle.conf.json v2.11.6 Single/Long";
  expect(redact(line)).toBe(line);
});

// Review of issue #65: each of these kept a user, project or organisation name before the fix.
it("removes a home folder wherever it stands, and a foreign URL's path and IPv6 address", () => {
  const cases: [string, string][] = [
    ["/Users/ada", "~"],
    ["dir /Users/ada/ gone", "dir ~/ gone"],
    ["see `/Users/ada/acme/x.toml`", "see `…/x.toml`"],
    ["open file:///Users/ada/acme/x", "open file://…/x"],
    ["C:\\Users\\Ada Lovelace\\acme\\x.toml", "…\\x.toml"],
    ["C:\\Users\\ada", "~"],
    ["see https://github.com/acme-org/repo/issues?q=1", "see https://<host>/…/issues"],
    ["via 2001:db8::5 and fe80::1%en0", "via <ip> and <ip>"],
  ];
  for (const [line, safe] of cases) expect(redact(line)).toBe(safe);
});

it("keeps IPv6 loopback, clock times and Rust paths", () => {
  const line = "at 10:00:00 [::1]:3030 and ::1 in simlab::graph";
  expect(redact(line)).toBe(line);
});
