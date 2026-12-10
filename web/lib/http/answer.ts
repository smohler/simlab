// How the page reads a server's answer, for every /api/* call (#79). The routes' own refusals
// are plain text (`Custom<String>`); anything else, such as Rocket's HTML error page for a 413,
// a proxy's, or a static host's whole 404 page, is said as its status, never shown as markup.
// Moved here from apps/render/state.ts, where only the run used it; behavior-preserving there.

function statusLine(res: Response): string {
  return `the server answered ${res.status}${res.statusText ? ` ${res.statusText}` : ""}`;
}

/** What a failed answer says: its plain-text body, else its status line. */
export function refusalText(res: Response): Promise<string> {
  const plain = (res.headers.get("content-type") ?? "").startsWith("text/plain");
  return (plain ? res.text() : Promise.resolve("")).then((text) => text.trim() || statusLine(res));
}

/** The answer's JSON, or an Error saying why there is none. A host that answers 200 with a
 *  page of its own (an SPA fallback) is said as its status, not as a JSON syntax error. */
export function answerJson<T>(res: Response): Promise<T> {
  if (res.ok) return res.json().catch(() => {
    throw new Error(`${statusLine(res)} with no JSON`);
  }) as Promise<T>;
  return refusalText(res).then((why) => {
    throw new Error(why);
  });
}
