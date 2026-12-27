<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";

  type Connection = {
    pid: number;
    name: string;
    local: string;
    remote: string;
    local_port: number;
    bytes_in: number;
    bytes_out: number;
  };
  type Flow = Connection & { id: string; rateIn: number; rateOut: number };

  let { query, focus, clearFocus }: {
    query: string;
    focus: { pid: number; port: number } | null;
    clearFocus: () => void;
  } = $props();

  let flows = $state<Flow[]>([]);
  let error = $state("");
  let previous = new Map<string, { bytes_in: number; bytes_out: number; at: number }>();

  let shown = $derived(
    flows
      .filter((f) => !focus || (f.pid === focus.pid && f.local_port === focus.port))
      .filter((f) =>
        `${f.name} ${f.pid} ${f.local} ${f.remote}`.toLowerCase().includes(query.trim().toLowerCase()),
      )
      .sort((a, b) => b.rateIn + b.rateOut - (a.rateIn + a.rateOut) || a.id.localeCompare(b.id))
      .slice(0, 40),
  );
  let totalIn = $derived(shown.reduce((sum, f) => sum + f.rateIn, 0));
  let totalOut = $derived(shown.reduce((sum, f) => sum + f.rateOut, 0));

  async function sample() {
    try {
      const rows = await invoke<Connection[]>("list_connections");
      const at = performance.now();
      const next: typeof previous = new Map();
      flows = rows.map((c) => {
        const id = `${c.pid}|${c.local}|${c.remote}`;
        const before = previous.get(id);
        const seconds = before ? (at - before.at) / 1000 : 0;
        next.set(id, { bytes_in: c.bytes_in, bytes_out: c.bytes_out, at });
        const rate = (now: number, then: number) => (seconds > 0 ? Math.max(0, now - then) / seconds : 0);
        return {
          ...c,
          id,
          rateIn: before ? rate(c.bytes_in, before.bytes_in) : 0,
          rateOut: before ? rate(c.bytes_out, before.bytes_out) : 0,
        };
      });
      previous = next;
      error = "";
    } catch (e) {
      error = String(e);
    }
  }

  // More traffic draws more dots, on a log scale so small requests stay visible.
  const dots = (rate: number) => (rate > 0 ? Math.min(8, Math.ceil(Math.log10(rate + 1) * 1.5)) : 0);

  function size(rate: number) {
    if (rate < 1024) return `${Math.round(rate)} B/s`;
    if (rate < 1024 * 1024) return `${(rate / 1024).toFixed(1)} KB/s`;
    return `${(rate / 1024 / 1024).toFixed(1)} MB/s`;
  }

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

<p class="totals">
  <span class="in">← {size(totalIn)} in</span>
  <span class="out">{size(totalOut)} out →</span>
  {#if focus}<button onclick={clearFocus}>Port {focus.port} only ✕</button>{/if}
</p>
{#if error}<p class="out">{error}</p>{/if}

{#each shown as f (f.id)}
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
    <div class="ends"><span class="in">← {size(f.rateIn)}</span><span class="out">{size(f.rateOut)} →</span></div>
  </article>
{:else}
  <p>No open TCP connections here.</p>
{/each}

<style>
  .totals, .ends { display: flex; justify-content: space-between; align-items: center; gap: 8px; }
  .in { color: #1a9e6a; }
  .out { color: #d9822b; }
  article { padding: 10px 0; border-bottom: 1px solid #8884; }
  article.quiet { opacity: 0.5; }
  code { font-size: 11px; overflow-wrap: anywhere; }
  .lane { position: relative; height: 8px; margin: 3px 0; border-radius: 4px; background: #8882; overflow: hidden; }
  i { position: absolute; top: 1px; width: 6px; height: 6px; border-radius: 3px; background: currentColor; animation: send 1.2s linear infinite; }
  .lane.in i { animation-name: receive; }
  @keyframes send { from { left: 0; } to { left: 100%; } }
  @keyframes receive { from { left: 100%; } to { left: 0; } }
  @media (prefers-reduced-motion: reduce) { i { animation: none; position: static; display: inline-block; margin: 1px 3px; } }
</style>
