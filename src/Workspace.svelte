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
  import {
    category,
    categories,
    connections,
    type Category,
    type Focus,
    type Flow,
    type Remote,
  } from "./ports";
  import { size } from "./rates";
  import { client, desktop, type Agent, type Listener } from "./data";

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
  let focus = $state<Focus | null>(null);
  let filter = $state<Category | "All">("All");
  let agents = $state<Agent[]>([]);
  let peers = $state<Remote[]>([]);
  let recent = $state<(Remote & { seen: number })[]>([]);
  let agentIds = $derived(new Set(agents.map((a) => a.pid)));
  let relevant = $derived(
    listeners.filter((l) => category(l.name, agentIds.has(l.pid))),
  );
  const matches = (row: Remote) =>
    (filter === "All" || row.group === filter) &&
    [row.group, row.reason, row.pid, row.name, row.local, row.remote]
      .join(" ")
      .toLowerCase()
      .includes(query.trim().toLowerCase());
  let active = $derived(peers.filter(matches));
  let past = $derived(recent.filter(matches));
  function onSample(flows: Flow[], tools: Agent[]) {
    agents = tools;
    const servers: string[] = demo
      ? ["dev@203.0.113.10"]
      : JSON.parse(localStorage.getItem("servers") ?? "[]");
    const next = connections(flows, tools, listeners, servers);
    const now = Date.now();
    const id = (r: Remote) => r.name + "|" + r.remote;
    const seen = new Set(next.map(id));
    const ended = [...peers.map((r) => ({ ...r, seen: now })), ...recent];
    recent = ended
      .filter((r) => {
        if (
          !["Cloud storage", "VPS / SSH"].includes(r.group) ||
          seen.has(id(r)) ||
          now - r.seen > 1800000
        )
          return false;
        seen.add(id(r));
        return true;
      })
      .slice(0, 30);
    peers = next.sort(
      (a, b) => a.name.localeCompare(b.name) || a.id.localeCompare(b.id),
    );
  }
  let pins = $state<number[]>(
    untrack(() => demo)
      ? [4321]
      : JSON.parse(localStorage.getItem("pinnedPorts") || "[]"),
  );
  const key = (l: Listener) => l.pid + ":" + l.port;
  let shown = $derived(
    relevant
      .filter(
        (l) =>
          filter === "All" || category(l.name, agentIds.has(l.pid)) === filter,
      )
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

  function navigate(name: string, target: Focus | null = null) {
    view = name;
    if (name === "Ports") filter = "All";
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
          {#if tab.name === "Ports"}<small>{relevant.length}</small>{/if}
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
            ? "Ports & connections"
            : view === "Traffic"
              ? "TCP traffic"
              : "Network"}
      </h1>
      {#if view === "Ports" || view === "Traffic"}
        <label>
          <Search size={16} /><input
            type="search"
            placeholder="Search process, port or IP"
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

      <div class="filters">
        {#each ["All" as const, ...categories] as option}
          <button
            aria-pressed={filter === option}
            onclick={() => {
              filter = option;
              confirming = "";
            }}
          >
            {option}
          </button>
        {/each}
      </div>
      {#if shown.length || filter === "All" || filter === "Dev tools" || filter === "Agents"}
        <h2>Local listeners</h2>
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
                <strong>{l.name}</strong><small>
                  PID {l.pid} · {l.address}
                </small>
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
              {query
                ? "No matching ports."
                : "No matching agent or development listeners."}
            </p>
          {/each}
        </div>
      {/if}
      <h2>Remote connections <small>{active.length} active</small></h2>
      <div class="panel">
        {#each active as row (row.id)}
          <div class="peer">
            <div>
              <strong>{row.name}</strong><small>
                {row.reason} · PID {row.pid}
              </small>
            </div>
            <div>
              <code>{row.host}</code><small>
                Remote port {row.port} · Local {row.local_port}
              </small>
            </div>
            <div>
              <code>↓ {size(row.rateIn)}</code><small>
                ↑ {size(row.rateOut)}
              </small>
            </div>
            <button
              onclick={() =>
                navigate("Traffic", {
                  pid: row.pid,
                  port: row.local_port,
                  remote: row.remote,
                })}
            >
              Traffic <ArrowRight size={13} />
            </button>
          </div>
        {:else}
          <p class="empty">No matching remote TCP connections.</p>
        {/each}
      </div>
      <p class="hint">
        VPS and storage matches use client names, SSH port 22 or an IP saved in
        Network. A match doesn’t verify the provider or account.
      </p>
      {#if past.length}
        <h2>
          Recently disconnected <small>SSH and storage · last 30 minutes</small>
        </h2>
        <div class="panel">
          {#each past as row}
            <div class="peer past">
              <strong>{row.name}</strong><code>{row.remote}</code><small>
                {new Date(row.seen).toLocaleTimeString()}
              </small>
            </div>
          {/each}
        </div>
      {/if}
    {/if}
    <Traffic
      {onSample}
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

<style>
  .filters {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    margin: 4px 0 20px;
  }
  .filters button {
    color: var(--muted);
    background: none;
    border-color: transparent;
  }
  .filters [aria-pressed="true"],
  .filters button:hover {
    color: var(--text);
    border-color: var(--line);
    background: var(--panel);
  }
  h2 {
    font-size: 15px;
    font-weight: 550;
    margin: 22px 0 10px;
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  h2 small,
  .hint {
    font-size: 12px;
    color: var(--muted);
    font-weight: 400;
    line-height: 1.5;
  }
  .peer {
    display: grid;
    grid-template-columns: 1fr 1.35fr 108px 88px;
    align-items: center;
    gap: 12px;
    padding: 12px 16px;
    overflow-wrap: anywhere;
  }
  .peer + .peer {
    border-top: 1px solid var(--line);
  }
  .peer small {
    display: block;
    margin-top: 4px;
  }
  .peer strong {
    font-weight: 550;
  }
  .past {
    grid-template-columns: 1fr 2fr auto;
  }
  @media (max-width: 720px) {
    .filters {
      gap: 3px;
    }
    .filters button {
      padding: 6px;
      font-size: 12px;
    }
    .peer {
      grid-template-columns: 1fr 1fr;
      gap: 10px;
    }
    .peer button {
      justify-self: end;
    }
    .past {
      grid-template-columns: 1fr 1fr auto;
    }
  }
</style>
