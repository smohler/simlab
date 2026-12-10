// What a bug report must not carry out of the machine (issue #65): it goes to a PUBLIC issue
// page, and the host's own lines name folders, hosts and people. Each rule below replaces what
// would identify them and keeps what a reader needs to place the line:
//
// - an email address becomes `<email>`;
// - a URL keeps its scheme, and its host unless it is loopback (`<host>` otherwise); a foreign
//   URL's path keeps its last name only (`/…/issues`), since the rest may name an organisation;
// - a home folder (`/Users/<name>`, `/home/<name>`, `<drive>:\Users\<profile>`, a profile with
//   spaces included) becomes `~` wherever it stands: in backticks, in a `file://` URL, or at the
//   end of a line with nothing after it;
// - an absolute file path, Unix or Windows (`~/` included), keeps its last name only
//   (`…/netbridge`): the folders above it may be a person's or a project's name. The page's own
//   API paths (`/api/...`) are not files and stay;
// - an IPv4 or IPv6 address that is not loopback becomes `<ip>`;
// - a machine name (three or more dotted labels, or ending in a local-network suffix) becomes
//   `<host>`, while a file name such as `tauri.bundle.conf.json` stays.
// Moved out of `issue.ts`, where `redact` stripped only `/Users/x` and `/home/x`. The home rule
// runs before the last-name rule, so a path that ends at the home folder never keeps the user
// name as its last name (a review fix).

const LOOPBACK = new Set(["127.0.0.1", "localhost", "[::1]", "::1"]);
const LOCAL_SUFFIX = new Set(["local", "lan", "internal", "corp", "home", "localdomain"]);
const FILE_EXT = new Set([
  "json", "js", "ts", "mjs", "toml", "rs", "html", "css", "wasm", "txt", "log", "gz", "tar", "zip",
  "md", "yaml", "yml", "png", "svg", "ico", "woff2", "lock", "sh", "py", "csv", "dockerfile", "app", "plist",
]);

const EMAIL = /[\w.+-]+@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)+/g;
const WEB_URL = /\b([a-z][a-z0-9+.-]*):\/\/(\[[^\]\s]*\]|[^/\s:"'`?#]+)(:\d+)?(\/[^\s"'`)\]]*)?/gi;
const UNIX_HOME = /(?<![\w.~-])\/(?:Users|home)\/[^\s/"'`),\]]+/g;
const WINDOWS_HOME = /\b[A-Za-z]:\\Users\\(?:[^\\\n"'`]+(?=\\)|[^\s\\"'`]+)/gi;
const UNIX_PATH = /(^|[\s"'`(=:,[]|file:\/\/)(~\/[^\s"'`),\]]+|\/(?!\/)[^\s"'`),\]]*\/[^\s"'`),\]]*)/g;
const WINDOWS_PATH = /(?:\b[A-Za-z]:\\|\\\\|~\\)[^\s"'`]+/g;
const IPV4 = /\b(?!127\.)\d{1,3}(?:\.\d{1,3}){3}\b/g;
const DOTTED = /\b[A-Za-z0-9](?:[A-Za-z0-9-]*[A-Za-z0-9])?(?:\.[A-Za-z0-9](?:[A-Za-z0-9-]*[A-Za-z0-9])?)+\b/g;
const IPV6 = /(?<![\w:.%])(?=[0-9a-f:]*::|(?:[0-9a-f]{1,4}:){7})(?:[0-9a-f]{0,4}:){2,7}[0-9a-f]{0,4}(?:%[\w.]+)?(?![\w:])/gi;

function lastName(path: string, sep: string): string {
  const name = path.split(sep).filter(Boolean).pop() ?? "";
  return `…${sep}${name}`;
}

function unixPath(whole: string, before: string, path: string): string {
  return path.startsWith("/api/") ? whole : before + lastName(path, "/");
}

/** A URL with a foreign host taken out and its path cut to its last name; loopback stays whole. */
function url(whole: string, scheme: string, host: string, port = "", path = ""): string {
  if (LOOPBACK.has(host.toLowerCase())) return whole;
  const names = path.split(/[?#]/)[0].split("/").filter(Boolean);
  const rest = names.length > 1 ? `/…/${names[names.length - 1]}` : path.split(/[?#]/)[0];
  return `${scheme}://<host>${port}${rest}`;
}

function machine(name: string): string {
  const labels = name.toLowerCase().split(".");
  const tld = labels[labels.length - 1];
  if (/^\d+$/.test(tld) || FILE_EXT.has(tld)) return name;
  return LOCAL_SUFFIX.has(tld) || labels.length >= 3 ? "<host>" : name;
}

/** `text` with every email, foreign host, home folder, file path and non-loopback address taken out. */
export function redact(text: string): string {
  return text
    .replace(EMAIL, "<email>")
    .replace(WEB_URL, url)
    .replace(UNIX_HOME, "~")
    .replace(WINDOWS_HOME, "~")
    .replace(WINDOWS_PATH, (path) => lastName(path, "\\"))
    .replace(UNIX_PATH, unixPath)
    .replace(IPV6, (ip) => (ip === "::1" || ip === "::" ? ip : "<ip>"))
    .replace(IPV4, "<ip>")
    .replace(DOTTED, machine);
}
