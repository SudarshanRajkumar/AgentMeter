<script lang="ts">
  import type { Request } from "./data";
  import { untrack } from "svelte";
  let { invoke, demo }: { invoke: Request; demo: boolean } = $props();
  import { onMount } from "svelte";

  type Tunnel = {
    name: string;
    address: string;
    bytes_in: number;
    bytes_out: number;
  };
  type Peer = {
    HostName?: string;
    OS?: string;
    Online?: boolean;
    TailscaleIPs?: string[];
  };
  type Tailnet = {
    BackendState?: string;
    Self?: Peer;
    Peer?: Record<string, Peer>;
  };
  type Report = { text: string; ok: boolean; busy: boolean };

  let tunnels = $state<Tunnel[]>([]);
  let tunnelError = $state("");
  let tailnet = $state<Tailnet | null>(null);
  let tailscaleMessage = $state("Checking…");
  let hosts = $state<string[]>(
    untrack(() => demo)
      ? ["dev@build-server"]
      : JSON.parse(localStorage.getItem("servers") ?? "[]"),
  );
  let host = $state("");
  let reports = $state<Record<string, Report>>({});

  let peers = $derived(
    tailnet
      ? [tailnet.Self, ...Object.values(tailnet.Peer ?? {})].filter((p) => !!p)
      : [],
  );

  async function refresh() {
    try {
      tunnels = await invoke<Tunnel[]>("list_tunnels");
      tunnelError = "";
    } catch (e) {
      tunnelError = String(e);
    }
    try {
      const json = await invoke<string | null>("tailscale_status");
      tailnet = json ? JSON.parse(json) : null;
      tailscaleMessage = json ? "" : "Tailscale is not installed.";
    } catch (e) {
      tailnet = null;
      tailscaleMessage = String(e);
    }
  }

  const save = () =>
    !demo && localStorage.setItem("servers", JSON.stringify(hosts));

  async function check(name: string) {
    reports[name] = { text: "Connecting…", ok: true, busy: true };
    try {
      reports[name] = {
        text: await invoke<string>("server_report", { host: name }),
        ok: true,
        busy: false,
      };
    } catch (e) {
      reports[name] = { text: String(e), ok: false, busy: false };
    }
  }

  function add(event: SubmitEvent) {
    event.preventDefault();
    const name = host.trim();
    if (!name || hosts.includes(name)) return;
    hosts.push(name);
    host = "";
    save();
    check(name);
  }

  function remove(name: string) {
    hosts = hosts.filter((h) => h !== name);
    delete reports[name];
    save();
  }

  const size = (bytes: number) =>
    bytes < 1024 * 1024
      ? `${(bytes / 1024).toFixed(0)} KB`
      : `${(bytes / 1024 / 1024).toFixed(1)} MB`;

  onMount(() => {
    refresh();
    const timer = setInterval(refresh, 5000);
    return () => clearInterval(timer);
  });
</script>

<h2>VPN tunnels</h2>
{#if tunnelError}<p class="bad">{tunnelError}</p>{/if}
{#each tunnels as t (t.name + t.address)}
  <p>
    <strong>{t.name}</strong>
    {t.address}<small>{size(t.bytes_in)} in · {size(t.bytes_out)} out</small>
  </p>
{:else}
  <p>No VPN tunnel is connected.</p>
{/each}

<h2>Tailscale</h2>
{#if tailscaleMessage}
  <p>{tailscaleMessage}</p>
{:else}
  <p>State: {tailnet?.BackendState}</p>
  {#each peers as p}
    <p>
      <span class={p.Online ? "good" : "bad"}>●</span>
      <strong>{p.HostName}</strong>
      {p.TailscaleIPs?.[0]}
      <small>{p.OS} · {p.Online ? "online" : "offline"}</small>
    </p>
  {/each}
{/if}

<h2>Servers (VPS)</h2>
<form onsubmit={add}>
  <input
    aria-label="Server"
    placeholder={demo ? "Simulated user@host" : "user@host (needs an SSH key)"}
    bind:value={host}
  />
  <button>Add</button>
</form>
{#each hosts as name (name)}
  <p>
    <span
      class={reports[name] && !reports[name].busy
        ? reports[name].ok
          ? "good"
          : "bad"
        : ""}
    >
      ●
    </span>
    <strong>{name}</strong>
    <button disabled={reports[name]?.busy} onclick={() => check(name)}>
      Check
    </button>
    <button onclick={() => remove(name)}>Remove</button>
  </p>
  {#if reports[name]}<pre>{reports[name].text}</pre>{/if}
{/each}

<style>
  p {
    margin: 0;
    border-bottom: 1px solid var(--line);
    padding: 12px 4px;
    overflow-wrap: anywhere;
  }
  button {
    display: inline-flex;
    margin-left: 5px;
  }
  h2 {
    font-size: 15px;
    margin: 24px 0 8px;
  }
  small {
    display: block;
    margin-top: 4px;
  }
  form {
    display: flex;
    gap: 8px;
  }
  input {
    flex: 1;
    padding: 8px;
  }
  pre {
    font-size: 11px;
    overflow: auto;
    background: #8881;
    padding: 8px;
    border-radius: 4px;
  }
  .good {
    color: var(--text);
  }
  .bad {
    color: var(--red);
  }
</style>
