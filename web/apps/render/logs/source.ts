// What a log source IS (S-172). Two of them — the host's own output and a finished run's
// container archive — and they are PEERS rather than two views of one thing: different route,
// different lifetime, different question answered. This is the seam that keeps `index.ts` from
// knowing either one.

export interface Source {
  /** Selector value and the `data-source` written on the button. */
  key: "cli" | "cloud";
  /** What the toggle says. */
  label: string;
  /** What the action button says while this source is selected. */
  action: string;
  /** The paragraph under the toggle: which process's lines these are, and when they exist. */
  note: string;
  /** True for the archive: it needs a fleet to have run, so Local mode hides it. The host's
   *  own lines do NOT — which is why this flag lives on the source and not on the panel. */
  fleetOnly: boolean;
  /** Poll while selected. The host source tails; the archive answers about a finished run and
   *  re-reading it every second would ask Postgres the same question forever. */
  live: boolean;
  /** One read. Rejects with the message to show verbatim. */
  load(): Promise<void>;
  /** Forget any cursor, so re-selecting a source re-reads rather than resuming. */
  reset(): void;
}
