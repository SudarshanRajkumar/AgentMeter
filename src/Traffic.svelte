<script lang="ts">
  import type { Listener, Request, Agent, Connection } from "./data";
  import { demoHistory } from "./data";
  import { onMount, untrack } from "svelte";
  import Agents from "./Agents.svelte";
  import { advance, type Audit } from "./audit";
  import { size } from "./rates";

  import type { Flow, Focus } from "./ports";

  let {
    onSample,
    listeners,
    watch,
    invoke,
    view,
    demo,
    query,
    focus,
    clearFocus,
  }: {
    onSample: (flows: Flow[], tools: Agent[]) => void;
    listeners: Listener[];
    watch: (l: Listener) => void;
    invoke: Request;
    view: string;
    demo: boolean;
    query: string;
    focus: Focus | null;
    clearFocus: () => void;
  } = $props();

  let audit = $state<Audit>({});
  let last = 0;
  let tools = $state<Agent[]>([]);
  let history = $state<Record<string, number[]>>(
    untrack(() => demo) ? demoHistory() : {},
  );
  let samples = $state(0);
  let flows = $state<Flow[]>([]);
  let error = $state("");
  let previous = new Map<
    string,
    { bytes_in: number; bytes_out: number; at: number }
  >();

  let shown = $derived(
    flows
      .filter(
        (f) =>
          !focus ||
          (f.pid === focus.pid &&
            f.local_port === focus.port &&
            (!focus.remote || f.remote === focus.remote)),
      )
      .filter((f) =>
        `${f.name} ${f.pid} ${f.local} ${f.remote}`
          .toLowerCase()
          .includes(query.trim().toLowerCase()),
      )
      .sort(
        (a, b) =>
          b.rateIn + b.rateOut - (a.rateIn + a.rateOut) ||
          a.id.localeCompare(b.id),
      ),
  );
  let totalIn = $derived(shown.reduce((sum, f) => sum + f.rateIn, 0));
  let totalOut = $derived(shown.reduce((sum, f) => sum + f.rateOut, 0));

  async function sample() {
    try {
      const [rows, processes] = await Promise.all([
        invoke<Connection[]>("list_connections"),
        invoke<Agent[]>("list_agents"),
      ]);
      const at = performance.now();
      const next: typeof previous = new Map();
      flows = rows.map((c) => {
        const id = `${c.pid}|${c.local}|${c.remote}`;
        const before = previous.get(id);
        const seconds = before ? (at - before.at) / 1000 : 0;
        next.set(id, { bytes_in: c.bytes_in, bytes_out: c.bytes_out, at });
        const rate = (now: number, then: number) =>
          seconds > 0 ? Math.max(0, now - then) / seconds : 0;
        return {
          ...c,
          id,
          rateIn: before ? rate(c.bytes_in, before.bytes_in) : 0,
          rateOut: before ? rate(c.bytes_out, before.bytes_out) : 0,
        };
      });
      if (last) {
        const totals = new Map(processes.map((p) => [p.name, 0]));
        const names = new Map(processes.map((p) => [p.pid, p.name]));
        for (const flow of flows) {
          const name = names.get(flow.pid);
          if (name)
            totals.set(name, totals.get(name)! + flow.rateIn + flow.rateOut);
        }
        audit = advance(audit, totals, tools, (at - last) / 1000);
        history = Object.fromEntries(
          [...totals].map(([name, rate]) => [
            name,
            [...(history[name] ?? []).slice(-44), rate],
          ]),
        );
      }
      last = at;
      onSample(flows, processes);
      tools = processes;
      samples++;
      previous = next;
      error = "";
    } catch (e) {
      previous.clear();
      last = 0;
      error = String(e);
    }
  }

  // More traffic draws more dots, on a log scale so small requests stay visible.
  const dots = (rate: number) =>
    rate > 0 ? Math.min(8, Math.ceil(Math.log10(rate + 1) * 1.5)) : 0;

  onMount(() => {
    let timer: ReturnType<typeof setTimeout>;
    let stopped = false;
    const loop = async () => {
      await sample();
      if (!stopped) timer = setTimeout(loop, 1000);
    };
    loop();
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  });
</script>

{#if view === "Ports" && error}<p class="bad" role="alert">
    Connection sample failed · {error}
  </p>{/if}
{#if view === "Agents" || view === "Traffic"}
  {#if error}<p class="bad" role="alert">{error}</p>{/if}
  {#if view === "Agents"}
    <Agents
      {invoke}
      {listeners}
      {watch}
      {demo}
      {audit}
      {tools}
      {flows}
      {history}
      {samples}
    />
  {:else}
    <p class="totals">
      <span class="in">← {size(totalIn)} in</span>
      <span class="out">{size(totalOut)} out →</span>
      {#if focus}<button onclick={clearFocus}>
          {focus.remote
            ? "Peer " + focus.remote
            : "Port " + focus.port + " only"} ✕
        </button>{/if}
    </p>
    {#if shown.length > 40}<small>
        Showing the 40 busiest of {shown.length} connections
      </small>{/if}

    {#each shown.slice(0, 40) as f (f.id)}
      <article class={{ quiet: !f.rateIn && !f.rateOut }}>
        <header><strong>{f.name}</strong> <small>PID {f.pid}</small></header>
        <div class="ends"><code>{f.local}</code><code>{f.remote}</code></div>
        <div class="lane out">
          {#each { length: dots(f.rateOut) } as _, i}
            <i style="animation-delay: {(-i * 1.2) / dots(f.rateOut)}s"></i>
          {/each}
        </div>
        <div class="lane in">
          {#each { length: dots(f.rateIn) } as _, i}
            <i style="animation-delay: {(-i * 1.2) / dots(f.rateIn)}s"></i>
          {/each}
        </div>
        <div class="ends">
          <span class="in">← {size(f.rateIn)}</span><span class="out">
            {size(f.rateOut)} →
          </span>
        </div>
      </article>
    {:else}
      <p>No open TCP connections here.</p>
    {/each}
  {/if}
{/if}

<style>
  .totals,
  .ends {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
  }
  .in {
    color: var(--text);
  }
  .out {
    color: var(--muted);
  }
  article {
    padding: 14px 0;
    border-top: 1px solid var(--line);
  }
  article.quiet {
    opacity: 0.75;
  }
  code {
    font-size: 12px;
    overflow-wrap: anywhere;
  }
  .lane {
    position: relative;
    height: 6px;
    margin: 3px 0;
    border-radius: 4px;
    background: #8882;
    overflow: hidden;
  }
  i {
    position: absolute;
    top: 1px;
    width: 4px;
    height: 4px;
    border-radius: 3px;
    background: currentColor;
    animation: send 1.2s linear infinite;
  }
  .lane.in i {
    animation-name: receive;
  }
  @keyframes send {
    from {
      left: 0;
    }
    to {
      left: 100%;
    }
  }
  @keyframes receive {
    from {
      left: 100%;
    }
    to {
      left: 0;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    i {
      animation: none;
      position: static;
      display: inline-block;
      margin: 1px 3px;
    }
  }
</style>
