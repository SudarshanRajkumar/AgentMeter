<script lang="ts">
  import {
    Activity,
    Cable,
    Network as Nodes,
    Cpu,
    Search,
    Gauge,
    Play,
    Monitor,
    Pin,
    X,
    ArrowRight,
  } from "@lucide/svelte";
  import { onMount, untrack } from "svelte";
  import Traffic from "./Traffic.svelte";
  import Network from "./Network.svelte";
  import { client, desktop, type Listener } from "./data";

  let { demo, toggle }: { demo: boolean; toggle: () => void } = $props();
  const invoke = client(untrack(() => demo));
  const tabs = [
    { name: "Ports", icon: Cable },
    { name: "Traffic", icon: Activity },
    { name: "Agents", icon: Cpu },
    { name: "Network", icon: Nodes },
  ];
  let view = $state("Agents");
  let listeners = $state<Listener[]>([]);
  let query = $state("");
  let error = $state("");
  let actionError = $state("");
  let confirming = $state("");
  let focus = $state<Listener | null>(null);
  let pins = $state<number[]>(
    untrack(() => demo)
      ? [4321]
      : JSON.parse(localStorage.getItem("pinnedPorts") || "[]"),
  );
  const key = (l: Listener) => l.pid + ":" + l.port;
  let shown = $derived(
    listeners
      .filter((l) =>
        [l.port, l.name, l.pid, l.address]
          .join(" ")
          .toLowerCase()
          .includes(query.trim().toLowerCase()),
      )
      .sort(
        (a, b) =>
          Number(pins.includes(b.port)) - Number(pins.includes(a.port)) ||
          a.port - b.port,
      ),
  );

  function navigate(name: string, target: Listener | null = null) {
    view = name;
    focus = target;
    query = confirming = actionError = "";
  }
  function pin(port: number) {
    pins = pins.includes(port)
      ? pins.filter((p) => p !== port)
      : [...pins, port];
    if (!demo) localStorage.setItem("pinnedPorts", JSON.stringify(pins));
  }
  async function refresh() {
    try {
      listeners = await invoke<Listener[]>("list_listeners");
      error = "";
      if (!listeners.some((l) => key(l) === confirming)) confirming = "";
    } catch (e) {
      error = String(e);
    }
  }
  async function stop(l: Listener) {
    confirming = actionError = "";
    try {
      await invoke("stop_listener", { pid: l.pid, port: l.port });
      await refresh();
    } catch (e) {
      actionError = String(e);
    }
  }
  onMount(() => {
    refresh();
    const timer = setInterval(refresh, 2000);
    return () => clearInterval(timer);
  });
</script>

<div class="shell">
  <aside>
    <div class="top">
      <div class="brand">
        <Gauge size={20} strokeWidth={2.5} />AgentMeter
      </div>
      <span class="mode">{demo ? "Simulated data" : "This Mac"}</span>
      {#if desktop}
        <button class="switch" onclick={toggle}>
          {#if demo}<Monitor size={16} />Exit demo{:else}<Play size={15} />Start
            demo{/if}
        </button>
      {/if}
    </div>
    <nav>
      {#each tabs as tab}
        <button
          class={{ active: view === tab.name }}
          aria-pressed={view === tab.name}
          onclick={() => navigate(tab.name)}
        >
          <tab.icon size={17} />{tab.name}
          {#if tab.name === "Ports"}<small>{listeners.length}</small>{/if}
        </button>
      {/each}
    </nav>
  </aside>
  <main>
    <div class="heading">
      <h1>
        {view === "Agents"
          ? "Agent activity"
          : view === "Ports"
            ? "Listening ports"
            : view === "Traffic"
              ? "TCP traffic"
              : "Network"}
      </h1>
      {#if view === "Ports" || view === "Traffic"}
        <label>
          <Search size={16} /><input
            type="search"
            placeholder="Search ports or processes"
            aria-label="Filter results"
            bind:value={query}
            oninput={() => (confirming = "")}
          />
        </label>
      {/if}
    </div>
    {#if view === "Network"}
      <Network {invoke} {demo} />
    {:else if view === "Ports"}
      {#if error || actionError}<p class="bad" role="alert">
          {error || actionError}
        </p>{/if}

      <div class="panel">
        <div class="row columns">
          <span></span><span>Port</span><span>Process</span><span class="pid">
            PID
          </span><span class="address">Address</span><span class="actions">
            {shown.length} listeners
          </span>
        </div>
        {#each shown as l (key(l))}
          <div class="row">
            <button
              class={{ pin: true, pinned: pins.includes(l.port) }}
              aria-pressed={pins.includes(l.port)}
              aria-label={"Pin port " + l.port}
              onclick={() => pin(l.port)}
            >
              <Pin size={14} />
            </button>
            <code class="port">{l.port}</code>
            <div class="process">
              <strong>{l.name}</strong><small>PID {l.pid} · {l.address}</small>
            </div>
            <code class="pid">{l.pid}</code><code class="address">
              {l.address}
            </code>
            <div class="actions">
              {#if confirming === key(l)}
                <button class="danger" onclick={() => stop(l)}>
                  Stop PID {l.pid}?
                </button>
                <button aria-label="Cancel" onclick={() => (confirming = "")}>
                  <X size={14} />
                </button>
              {:else}
                <button onclick={() => navigate("Traffic", l)}>
                  Traffic <ArrowRight size={13} />
                </button>
                <button class="danger" onclick={() => (confirming = key(l))}>
                  Stop
                </button>
              {/if}
            </div>
          </div>
        {:else}
          <p class="empty">
            {query ? "No matching ports." : "No listening ports detected."}
          </p>
        {/each}
      </div>
    {/if}
    <Traffic
      {listeners}
      watch={(l) => navigate("Traffic", l)}
      {invoke}
      {demo}
      {view}
      {query}
      {focus}
      clearFocus={() => (focus = null)}
    />
  </main>
</div>
