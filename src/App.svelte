<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import Traffic from "./Traffic.svelte";
  import Network from "./Network.svelte";

  type Listener = { port: number; pid: number; name: string; address: string };

  let listeners = $state<Listener[]>([]);
  let query = $state("");
  let error = $state("");
  let confirming = $state("");
  let view = $state<"ports" | "traffic" | "network">("ports");
  let focus = $state<{ pid: number; port: number } | null>(null);

  function watch(l: Listener) {
    focus = { pid: l.pid, port: l.port };
    query = "";
    view = "traffic";
  }

  const key = (l: Listener) => `${l.pid}:${l.port}`;
  let shown = $derived(
    listeners.filter((l) =>
      `${l.port} ${l.name} ${l.pid}`.toLowerCase().includes(query.trim().toLowerCase()),
    ),
  );

  async function refresh() {
    try {
      listeners = await invoke<Listener[]>("list_listeners");
    } catch (e) {
      error = String(e);
    }
  }

  async function stop(l: Listener) {
    confirming = "";
    error = "";
    try {
      await invoke("stop_listener", { pid: l.pid, port: l.port });
    } catch (e) {
      error = String(e);
    }
    setTimeout(refresh, 300);
  }

  onMount(() => {
    refresh();
    const timer = setInterval(refresh, 2000);
    return () => clearInterval(timer);
  });
</script>

<main>
  <nav>
    <button class={{ active: view === "ports" }} onclick={() => (view = "ports")}>Ports</button>
    <button class={{ active: view === "traffic" }} onclick={() => { focus = null; view = "traffic"; }}>Traffic</button>
    <button class={{ active: view === "network" }} onclick={() => (view = "network")}>Network</button>
  </nav>
  {#if view !== "network"}
    <input placeholder="Filter by port, name or PID" bind:value={query} />
  {/if}
  {#if error}<p class="error">{error}</p>{/if}
  {#if view === "network"}
    <Network />
  {:else if view === "traffic"}
    <Traffic {query} {focus} clearFocus={() => (focus = null)} />
  {:else}
  <ul>
    {#each shown as l (key(l))}
      <li>
        <strong>{l.port}</strong>
        <span>{l.name}<small>PID {l.pid} · {l.address}</small></span>
        {#if confirming === key(l)}
          <button class="danger" onclick={() => stop(l)}>Confirm</button>
          <button onclick={() => (confirming = "")}>Cancel</button>
        {:else}
          <button onclick={() => watch(l)}>Traffic</button>
          <button onclick={() => (confirming = key(l))}>Stop</button>
        {/if}
      </li>
    {:else}
      <li>No matching ports.</li>
    {/each}
  </ul>
  {/if}
</main>

<style>
  :global(body) { margin: 0; font: 14px system-ui; color-scheme: light dark; }
  main { padding: 16px; }
  input { width: 100%; box-sizing: border-box; padding: 8px; }
  ul { list-style: none; padding: 0; }
  li { display: flex; align-items: center; gap: 12px; padding: 8px 0; border-bottom: 1px solid #8884; }
  strong { width: 56px; font-variant-numeric: tabular-nums; }
  span { flex: 1; }
  small { display: block; opacity: 0.6; }
  nav { display: flex; gap: 8px; margin-bottom: 10px; }
  .active { font-weight: 700; }
  .danger { color: #d33; }
  .error { color: #d33; }
</style>
