<script lang="ts">
  import {
    ChevronRight,
    ChevronDown,
    ArrowDown,
    ArrowUp,
  } from "@lucide/svelte";
  import Insights from "./Insights.svelte";
  import type { Agent, Connection, Listener, Request } from "./data";
  import { size } from "./rates";
  import { csv, type Audit } from "./audit";
  let copied = $state("");

  async function copy() {
    try {
      await navigator.clipboard.writeText(csv(audit, demo));
      copied = "Copied";
    } catch {
      copied = "Clipboard unavailable";
    }
    setTimeout(() => (copied = ""), 2500);
  }
  let {
    invoke,
    listeners,
    watch,
    demo,
    audit,
    tools,
    flows,
    history,
    samples,
  }: {
    invoke: Request;
    listeners: Listener[];
    watch: (l: Listener) => void;
    demo: boolean;
    audit: Audit;
    tools: Agent[];
    flows: (Connection & { rateIn: number; rateOut: number })[];
    history: Record<string, number[]>;
    samples: number;
  } = $props();

  let groups = $derived(
    [...new Set(tools.map((t) => t.name))].sort().map((name) => {
      const processes = tools.filter((t) => t.name === name);
      const ids = new Set(processes.map((p) => p.pid));
      const sockets = flows.filter((f) => ids.has(f.pid));
      return {
        name,
        processes,
        sockets,
        cpu: processes.reduce((n, p) => n + p.cpu, 0),
        down: sockets.reduce((n, f) => n + f.rateIn, 0),
        up: sockets.reduce((n, f) => n + f.rateOut, 0),
        series: history[name] ?? [],
      };
    }),
  );
  let series = $derived(
    Array.from(
      { length: Math.max(0, ...groups.map((g) => g.series.length)) },
      (_, i) => groups.reduce((n, g) => n + (g.series.at(-1 - i) ?? 0), 0),
    ).reverse(),
  );
  let peak = $derived(Math.max(1, ...series));
  let down = $derived(groups.reduce((n, g) => n + g.down, 0));
  let up = $derived(groups.reduce((n, g) => n + g.up, 0));
  function line(values: number[], max: number) {
    return values
      .map(
        (v, i) => (45 - values.length + i) * 10 + "," + (100 - (98 * v) / max),
      )
      .join(" ");
  }
</script>

<Insights {invoke} {tools} {flows} {listeners} {watch} />
<div class="chart">
  <div class="legend">
    <div>
      <small>Combined TCP</small><strong>
        {samples < 2 ? "—" : size(down + up)}
      </strong>
    </div>
    <div>
      <small><ArrowDown size={13} /> Received</small><code>{size(down)}</code>
    </div>
    <div><small><ArrowUp size={13} /> Sent</small><code>{size(up)}</code></div>
  </div>
  <div class="plot">
    <svg
      viewBox="0 0 440 100"
      preserveAspectRatio="none"
      role="img"
      aria-label="Combined TCP transfer rate over the last 45 samples"
    >
      <defs>
        <linearGradient id="area" x2="0" y2="1">
          <stop stop-color="white" stop-opacity=".16" /><stop
            offset="1"
            stop-color="white"
            stop-opacity=".01"
          />
        </linearGradient>
      </defs>
      {#each [0, 25, 50, 75, 100] as y}
        <path
          d={"M0 " + y + "H440"}
          stroke="#30363d"
          vector-effect="non-scaling-stroke"
          stroke-dasharray={y === 100 ? "none" : "3 4"}
        />
      {/each}
      {#if series.length}
        <polygon
          points={(45 - series.length) * 10 +
            ",100 " +
            line(series, peak) +
            " 440,100"}
          fill="url(#area)"
        />
        <polyline
          points={line(series, peak)}
          stroke="currentColor"
          stroke-width="1.7"
          fill="none"
          vector-effect="non-scaling-stroke"
          stroke-linejoin="round"
        />
      {/if}
    </svg>
    {#if series.length}<span
        class="point"
        style:bottom={(98 * series[series.length - 1]) / peak + "%"}
      ></span>{/if}
    <div class="axis">
      <span>{size(peak)}</span><span>{size(peak / 2)}</span><span>0 B/s</span>
    </div>
  </div>
  <div class="time"><span>Last 45 samples</span><span>Now</span></div>
</div>
<div class="panel tools">
  <div class="grid titles">
    <span>Tool</span><span class="spark">Activity</span><span>CPU</span><span>
      Received
    </span><span>Sent</span><span class="tcp">TCP</span>
  </div>
  {#each groups as g (g.name)}
    <details>
      <summary class="grid">
        <strong><ChevronRight size={14} />{g.name}</strong>
        <svg
          class="spark"
          viewBox="0 0 440 100"
          preserveAspectRatio="none"
          role="img"
          aria-label={g.name + " relative activity"}
        >
          <polyline
            points={line(g.series, Math.max(1, ...g.series))}
            stroke="#b1bac4"
            stroke-width="1.3"
            fill="none"
            vector-effect="non-scaling-stroke"
          />
        </svg>
        <span>{g.cpu.toFixed(1)}%</span>
        <span>{size(g.down)}</span><span>{size(g.up)}</span><span class="tcp">
          {g.sockets.length}
        </span>
      </summary>
      <div class="info">
        PIDs {g.processes.map((p) => p.pid).join(", ")} · CPU summed across processes
        {#each g.sockets as f}<code>
            {f.local} → {f.remote} · {size(f.rateIn + f.rateOut)}
          </code>{/each}
      </div>
    </details>
  {:else}
    <p class="empty">
      {samples
        ? "No recognized AI tools running. Start Codex, Claude Code or Ollama."
        : "Reading processes…"}
    </p>
  {/each}
</div>
<p class="note">
  Rates include background traffic. Each sparkline uses its own scale.
</p>
<details class="panel audit">
  <summary>Session audit <ChevronDown size={16} /></summary>
  <div class="info">
    <div class="scroll">
      <table>
        <thead>
          <tr>
            <th>Tool</th><th>Observed</th><th>TCP active</th><th>Total</th><th>
              Average
            </th><th>Peak</th>
          </tr>
        </thead>
        <tbody>
          {#each Object.entries(audit) as [name, a]}
            <tr>
              <td>{name}</td><td>{Math.floor(a.seconds)}s</td><td>
                {Math.round((a.busy / a.seconds) * 100)}%
              </td><td>{(a.bytes / 1048576).toFixed(2)} MB</td><td>
                {size(a.bytes / a.seconds)}
              </td><td>{size(a.peak)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    <p>
      Combined incoming and outgoing TCP since launch or mode change. Short
      connections can be missed. Copy before leaving this mode.
    </p>
    <button disabled={!Object.keys(audit).length} onclick={copy}>
      {copied || "Copy CSV"}
    </button>
  </div>
</details>

<style>
  .chart {
    margin: 0 0 23px;
  }
  .legend,
  .legend small,
  .time,
  .grid strong,
  .audit summary {
    display: flex;
    align-items: center;
  }
  .legend {
    gap: 32px;
    align-items: flex-end;
  }
  .legend div:first-child {
    margin-right: auto;
  }
  .legend small {
    gap: 3px;
    font-size: 12px;
    margin-bottom: 6px;
  }
  .legend code {
    font-size: 14px;
    display: block;
    line-height: 24px;
  }
  .legend strong {
    display: block;
    font: 500 25px/26px var(--mono);
    letter-spacing: -1px;
  }
  .plot {
    height: 112px;
    margin: 22px 94px 9px 0;
    position: relative;
  }
  .plot svg {
    width: 100%;
    height: 100%;
    overflow: visible;
  }
  .point {
    position: absolute;
    right: -3px;
    transform: translateY(50%);
    background: white;
    border-radius: 50%;
    width: 6px;
    height: 6px;
    box-shadow: 0 0 0 4px #ffffff19;
  }
  .axis,
  .time {
    font: 11px var(--mono);
    color: var(--muted);
    justify-content: space-between;
  }
  .axis {
    display: flex;
    position: absolute;
    left: calc(100% + 12px);
    top: -6px;
    bottom: -6px;
    flex-direction: column;
    white-space: nowrap;
  }
  .time {
    margin-right: 94px;
  }
  .grid {
    display: grid;
    grid-template-columns: 1.4fr 1fr 0.65fr 1fr 1fr 0.4fr;
    align-items: center;
    gap: 12px;
    text-align: right;
    padding: 12px 16px;
    font: 12px var(--mono);
  }
  .titles {
    background: var(--panel);
    color: #b1bac4;
    font: 500 12px system-ui;
    padding-block: 10px;
  }
  .titles span:first-child,
  .titles .spark {
    text-align: left;
  }
  .grid strong {
    gap: 8px;
    font: 550 14px system-ui;
    text-align: left;
  }
  .grid :global(strong svg) {
    color: var(--muted);
  }
  details[open] .grid :global(strong svg) {
    transform: rotate(90deg);
  }
  .tools details {
    border-top: 1px solid var(--line);
  }
  summary {
    cursor: pointer;
    list-style: none;
  }
  summary::-webkit-details-marker {
    display: none;
  }
  summary:hover,
  details[open] summary {
    background: var(--panel);
  }
  svg.spark {
    width: 100%;
    height: 23px;
  }
  .note,
  .info {
    font-size: 12px;
    color: var(--muted);
    line-height: 1.5;
  }
  .note {
    margin: 10px 0 18px;
  }
  .info {
    border-top: 1px solid var(--line);
    padding: 14px 16px;
    overflow-wrap: anywhere;
  }
  .info code {
    display: block;
    margin-top: 6px;
  }
  .audit summary {
    justify-content: space-between;
    gap: 10px;
    font-weight: 550;
  }
  .audit summary {
    padding: 13px 16px;
  }
  .scroll {
    overflow: auto;
  }
  table {
    width: 100%;
    text-align: left;
    white-space: nowrap;
  }
  td,
  th {
    padding: 7px 6px;
    border-bottom: 1px solid var(--line);
  }
  td {
    color: var(--text);
  }
  @media (max-width: 700px) {
    .grid {
      grid-template-columns: 1.25fr 0.6fr 1fr 1fr;
      gap: 5px;
      padding: 11px 8px;
      font-size: 11px;
    }
    .grid strong {
      font-size: 13px;
      gap: 3px;
    }
    .spark,
    .tcp {
      display: none;
    }
    .legend {
      gap: 14px;
    }
    .legend strong {
      font-size: 19px;
    }
    .legend code {
      font-size: 12px;
    }
  }
</style>
