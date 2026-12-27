import type { Agent } from "./data";
export type Entry = {
  seconds: number;
  bytes: number;
  peak: number;
  busy: number;
};
export type Audit = Record<string, Entry>;

export function advance(
  audit: Audit,
  totals: Map<string, number>,
  prior: Agent[],
  seconds: number,
) {
  const result = { ...audit };
  for (const [name, rate] of totals) {
    if (!prior.some((p) => p.name === name)) continue;
    const old = result[name] ?? { seconds: 0, bytes: 0, peak: 0, busy: 0 };
    result[name] = {
      seconds: old.seconds + seconds,
      bytes: old.bytes + rate * seconds,
      peak: Math.max(old.peak, rate),
      busy: old.busy + (rate > 0 ? seconds : 0),
    };
  }
  return result;
}

export function csv(audit: Audit, demo: boolean) {
  return [
    "source,tool,observed_seconds,active_tcp_seconds,total_bytes,avg_bytes_per_second,peak_bytes_per_second",
    ...Object.entries(audit).map(([name, a]) =>
      [
        demo ? "simulated" : "live",
        name,
        a.seconds.toFixed(2),
        a.busy.toFixed(2),
        Math.round(a.bytes),
        Math.round(a.bytes / a.seconds),
        Math.round(a.peak),
      ].join(","),
    ),
  ].join("\n");
}
