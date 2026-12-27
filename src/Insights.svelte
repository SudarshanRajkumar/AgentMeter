<script lang="ts">
  import type { Agent, Connection, Listener, Request } from "./data";
  import { size } from "./rates";
  import { ChevronDown } from "@lucide/svelte";
  type Reading = {
    tool: string;
    at: number;
    output: number;
    duration: number;
    complete: boolean;
    first: number | null;
    input: number;
    cached: number;
    context: number;
    window: number | null;
  };
  type Flow = Connection & { rateIn: number; rateOut: number };
  type App = { name: string; identity: string };
  let {
    invoke,
    tools,
    flows,
    listeners,
    watch,
  }: {
    invoke: Request;
    tools: Agent[];
    flows: Flow[];
    listeners: Listener[];
    watch: (l: Listener) => void;
  } = $props();
  type Cost = {
    tool: string;
    model: string;
    requests: number;
    input: number;
    reads: number;
    writes: number;
    output: number;
    usd: number | null;
  };
  let costs = $state<Cost[]>([]);
  let groups = $derived(
    [...new Set(costs.map((c) => c.tool))].map((tool) => ({
      tool,
      rows: costs.filter((c) => c.tool === tool),
    })),
  );
  let skipped = $state(0);
  let days = $state(1);
  let loaded = $state(false);
  function money(rows: Cost[]) {
    const priced = rows.filter((c) => c.usd !== null);
    if (!priced.length) return "Unpriced";
    const total = priced.reduce((n, c) => n + (c.usd ?? 0), 0);
    return (
      (total > 0 && total < 0.01 ? "<$0.01" : "$" + total.toFixed(2)) +
      (priced.length < rows.length ? " + unpriced" : "")
    );
  }
  let readings = $state<Reading[]>([]);
  let error = $state("");
  let now = $state(Date.now());
  $effect(() => {
    const period = days;
    loaded = false;
    let timer: ReturnType<typeof setTimeout>,
      done = false;
    async function update() {
      try {
        const midnight = new Date();
        midnight.setHours(0, 0, 0, 0);
        midnight.setDate(midnight.getDate() - period + 1);
        const report = await invoke<{
          readings: Reading[];
          costs: Cost[];
          skipped: number;
        }>("token_usage", { since: midnight.getTime() });
        if (done) return;
        readings = report.readings;
        costs = report.costs;
        skipped = report.skipped;
        loaded = true;
        error = "";
      } catch (e) {
        if (done) return;
        error = String(e);
      }
      now = Date.now();
      if (!done) timer = setTimeout(update, 2000);
    }
    update();
    return () => {
      done = true;
      clearTimeout(timer);
    };
  });
  let ids = $derived(new Set(tools.map((t) => t.pid)));
  let local = $derived(
    listeners.filter((l) => ids.has(l.pid) || l.port === 11434),
  );
  const wildcard = (s: string) => ["*", "0.0.0.0", "[::]", "::"].includes(s);
  let remote = $derived(
    flows.filter((f) => !/^(127\.|\[?::1[.\]]|localhost[:.])/.test(f.remote)),
  );
  let others = $derived.by(() => {
    const map = new Map<
      number,
      {
        pid: number;
        name: string;
        down: number;
        up: number;
        connections: Flow[];
      }
    >();
    for (const f of remote) {
      if (ids.has(f.pid)) continue;
      const row = map.get(f.pid) ?? {
        pid: f.pid,
        name: f.name,
        down: 0,
        up: 0,
        connections: [] as Flow[],
      };
      row.down += f.rateIn;
      row.up += f.rateOut;
      row.connections.push(f);
      map.set(f.pid, row);
    }
    return [...map.values()].sort((a, b) => b.down + b.up - a.down - a.up);
  });
  let ai = $derived(
    remote.reduce((n, f) => n + (ids.has(f.pid) ? f.rateIn + f.rateOut : 0), 0),
  );
  let otherRate = $derived(others.reduce((n, f) => n + f.down + f.up, 0));
  let selected = $state<{ pid: number; name: string } | null>(null);
  let current = $derived(
    others.find((o) => o.pid === selected?.pid && o.name === selected.name),
  );
  let listener = $derived(listeners.find((l) => l.pid === current?.pid));
  let app = $state<App | null>(null);
  let status = $state("");
  let busy = $state(false);
  async function inspect(pid: number, name: string) {
    selected = { pid, name };
    app = null;
    status = "";
    busy = true;
    try {
      app = await invoke<App | null>("desktop_app", { pid });
    } catch (e) {
      status = String(e);
    } finally {
      busy = false;
    }
  }
  async function closeOwner() {
    if (!current) return;
    busy = true;
    try {
      if (app) {
        const requested = await invoke<App | null>("desktop_app", {
          pid: current.pid,
          identity: app.identity,
        });
        if (!requested) throw new Error("App no longer available");
      } else if (listener) {
        await invoke("stop_listener", {
          pid: current.pid,
          port: listener.port,
        });
      } else return;
      status = "Close requested. Check the next samples.";
      selected = null;
    } catch (e) {
      status = String(e);
    } finally {
      busy = false;
    }
  }
</script>

<section class="panel spend">
  <div class="summary">
    Estimated API cost
    <select aria-label="Cost period" bind:value={days}>
      <option value={1}>Today</option><option value={7}>Last 7 days</option>
    </select>
    <b>{loaded && costs.length ? money(costs) : "—"}</b>
  </div>
  {#if error}<p role="alert">{error}</p>{/if}
  {#if loaded}
    {#each groups as { tool, rows } (tool)}
      <details>
        <summary class="summary">
          <ChevronDown size={14} />{tool}<small>
            {rows.reduce((n, c) => n + c.requests, 0).toLocaleString()} requests
          </small><code>{money(rows)}</code>
        </summary>
        {#each rows as c}
          <div class="model">
            <strong>{c.model || "Unknown model"}</strong><code>
              {money([c])}
            </code>
          </div>
          <p>
            {c.input.toLocaleString()} uncached input · {c.reads.toLocaleString()}
            cache reads · {c.writes.toLocaleString()} cache writes · {c.output.toLocaleString()}
            output tokens
          </p>
        {/each}
      </details>
    {:else}<p>No local token usage recorded for this period.</p>{/each}
    {#if skipped}<p>{skipped} session files could not be read.</p>{/if}
  {/if}
</section>
<p>
  Standard USD token rates for local Codex and Claude Code logs. Subscription
  charges, tools and discounts are excluded.
</p>
<div class="panel metrics">
  <div class="summary">Output speed <small>Latest turn per tool</small></div>
  {#each readings as r}
    <div class="reading">
      <div>
        <strong>{r.tool}</strong><small>
          {r.complete
            ? "Completed"
            : now - r.at < 60000
              ? "In progress"
              : "Last sample"} · {new Date(r.at).toLocaleString()}
        </small>
      </div>
      <div>
        <code>
          {r.output.toLocaleString()} tokens / {(r.duration / 1000).toFixed(1)}s
        </code>
        {#if r.first != null}<small>
            First token {(r.first / 1000).toFixed(2)}s
          </small>{/if}
      </div>
      <b>{((r.output * 1000) / r.duration).toFixed(1)} tok/s</b>
    </div>
    {#if r.window && r.input}
      <div class="usage">
        Last request · {Math.round((100 * r.context) / r.window)}% of context
        used · {Math.round((100 * r.cached) / r.input)}% of input cached
        {#if r.context / r.window > 0.8}
          · Consider starting a fresh thread with a short summary.{/if}
      </div>
    {/if}
  {:else}
    <p>{error || "Waiting for local Codex or Claude Code usage events."}</p>
  {/each}
</div>
<p>
  Turn averages include tool calls and waiting. Codex updates at usage events.
  Claude Code updates after a turn.
</p>
<details class="panel diagnosis">
  <summary class="summary">
    Bandwidth check <small>
      AI {size(ai)} · Other {size(otherRate)}
    </small><ChevronDown size={15} />
  </summary>
  <div class="body">
    <p>
      Non-loopback TCP, including LAN traffic. Compare upload and download with
      your connection limits. A busy process alone doesn’t prove congestion.
    </p>
    {#if local.length}
      <h4>AI listeners</h4>
      {#each local as l}
        <div class="line">
          <span>{l.name} · {l.address}:{l.port}</span><button
            onclick={() => watch(l)}
          >
            Traffic
          </button>
        </div>
        {#if wildcard(l.address)}<p>
            Listening on all interfaces. Bind to 127.0.0.1 if only local clients
            need access.
          </p>{/if}
      {/each}
    {/if}
    <h4>Other processes · busiest first</h4>
    {#if selected}
      <div class="review">
        <strong>{selected.name} · PID {selected.pid}</strong>
        {#if current}
          {#each current.connections.slice(0, 5) as c}<code>
              {c.local} → {c.remote}
            </code>{/each}
          {#if !busy && (app || listener)}
            <p>
              This closes the entire {app ? app.name : selected.name} process and
              its connections. Save work first.
            </p>
            <button class="danger" onclick={closeOwner}>
              {app ? "Request quit" : "Stop listener on " + listener?.port}
            </button>
          {:else if !busy}<p>
              No regular desktop app or listener found. Pause the transfer in
              its owning application.
            </p>{/if}
        {:else}<p>Connection ended.</p>{/if}
        <button
          disabled={busy}
          onclick={() => {
            selected = null;
            status = "";
          }}
        >
          Cancel
        </button>
      </div>
    {/if}
    {#if status}<p role="status">{status}</p>{/if}
    {#each others.slice(0, 8) as row (row.pid)}
      <div class="line">
        <span>{row.name} <small>PID {row.pid}</small></span><code>
          ↓ {size(row.down)}
        </code><code>↑ {size(row.up)}</code><button
          disabled={busy}
          onclick={() => inspect(row.pid, row.name)}
        >
          Inspect
        </button>
      </div>
    {:else}<p>No other remote TCP connections detected.</p>{/each}
  </div>
</details>

<style>
  .spend > .summary {
    background: var(--panel);
  }
  .spend select {
    margin-left: auto;
    color: var(--text);
    border: 1px solid var(--line);
    border-radius: 5px;
    padding: 4px 6px;
    background: var(--bg);
    font: inherit;
    font-size: 12px;
  }
  .spend b,
  .spend code {
    min-width: 72px;
    text-align: right;
    font: 600 14px var(--mono);
  }
  .spend details {
    border-top: 1px solid var(--line);
  }
  .spend summary:hover {
    background: var(--panel);
  }
  .spend p {
    margin: 4px 16px 14px;
  }
  .model {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 8px 16px 0;
    font-size: 13px;
  }
  .model code {
    font-weight: 400;
    font-size: 12px;
  }

  .summary,
  .reading,
  .line {
    display: flex;
    align-items: center;
    gap: 14px;
    font-weight: 550;
    padding: 12px 16px;
  }
  .summary small {
    margin-left: auto;
    font-weight: 400;
  }
  .metrics .summary,
  .review {
    background: var(--panel);
  }
  .reading,
  .line,
  .body {
    border-top: 1px solid var(--line);
  }
  .reading div:first-child,
  .line span {
    flex: 1;
    overflow-wrap: anywhere;
  }
  .reading small,
  .review code {
    display: block;
    margin-top: 4px;
    font-weight: 400;
    overflow-wrap: anywhere;
  }
  .reading b {
    font: 600 15px var(--mono);
    min-width: 108px;
    text-align: right;
  }
  .usage,
  p {
    font-size: 12px;
    color: var(--muted);
    line-height: 1.5;
  }
  .usage {
    padding: 0 16px 12px;
  }
  .metrics p {
    padding-inline: 16px;
  }
  .diagnosis {
    margin: 14px 0;
  }
  summary {
    cursor: pointer;
    list-style: none;
  }
  summary::-webkit-details-marker {
    display: none;
  }
  .body {
    padding: 0 16px 12px;
  }
  .line {
    padding: 9px 0;
    font-weight: 400;
  }
  .line code {
    min-width: 100px;
    text-align: right;
  }
  .review {
    padding: 12px;
    margin-bottom: 10px;
  }
  .review button {
    display: inline-flex;
    margin-right: 8px;
  }
  h4 {
    margin: 16px 0 8px;
  }
  @media (max-width: 650px) {
    .line,
    .reading,
    .summary {
      flex-wrap: wrap;
      gap: 7px;
    }
    .line code {
      min-width: 0;
      font-size: 11px;
    }
    .reading div:nth-child(2) {
      order: 3;
      width: 100%;
    }
    .summary small {
      font-size: 11px;
    }
  }
</style>
