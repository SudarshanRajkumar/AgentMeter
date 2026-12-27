import { invoke, isTauri } from "@tauri-apps/api/core";

export const desktop = isTauri();
export type Listener = {
  port: number;
  pid: number;
  name: string;
  address: string;
};
export type Agent = { name: string; pid: number; cpu: number };
export type Connection = {
  pid: number;
  name: string;
  local: string;
  remote: string;
  local_port: number;
  bytes_in: number;
  bytes_out: number;
};
export type Request = typeof invoke;

function wave(i: number, at = performance.now()) {
  const t = at / 1000;
  const burst = Math.sin(t * (0.59 + i * 0.11) + i * 2);
  const variation = Math.cos(t * 2.3 + i) + Math.sin(t * 1.31 + i * 3);
  return Math.max(0, 0.36 + burst * 0.42 + variation * 0.16) ** 2;
}
export function demoHistory() {
  const now = performance.now();
  return Object.fromEntries(
    ["Codex", "Claude Code", "Ollama"].map((name, i) => [
      name,
      Array.from(
        { length: 45 },
        (_, j) =>
          ((wave(i, now - (44 - j) * 1000) * 320000) / (i + 1)) *
          (i % 2 ? 2.7 : 1.24),
      ),
    ]),
  );
}

export function client(demo: boolean): Request {
  if (!demo) return invoke;
  const services = [
    "node",
    "Python",
    "vite",
    "postgres",
    "redis-server",
    "Docker",
    "Ollama",
  ];
  let ports = [3000, 4321, 5173, 5432, 6379, 8080, 11434].map((port, i) => ({
    port,
    pid: 2401 + i,
    name: services[i],
    address: i % 3 ? "127.0.0.1" : "*",
  }));
  const agents = ["Codex", "Claude Code", "Ollama"].map((name, i) => ({
    name,
    pid: i === 2 ? 2407 : 6810 + i,
    port: [52301, 52302, 11434][i],
  }));
  const counts = new Map<number, number>();

  function sample(command: string, args: any) {
    const tools = agents.filter(
      (a) => a.pid !== 2407 || ports.some((p) => p.pid === a.pid),
    );
    switch (command) {
      case "token_usage": {
        const days = args.since < Date.now() - 86400000 ? 7 : 1;
        return {
          skipped: 0,
          costs: [
            {
              tool: "Codex",
              model: "gpt-6.3-astra",
              requests: 35,
              input: 85000,
              reads: 720000,
              writes: 0,
              output: 24000,
              usd: 1.928,
            },
            {
              tool: "Claude Code",
              model: "claude-sonnet-5-6",
              requests: 26,
              input: 32000,
              reads: 350000,
              writes: 30000,
              output: 12500,
              usd: 0.299,
            },
          ].map((c) => ({
            ...c,
            requests: c.requests * days,
            input: c.input * days,
            reads: c.reads * days,
            writes: c.writes * days,
            output: c.output * days,
            usd: c.usd * days,
          })),
          readings: [
            {
              tool: "Codex",
              at: Date.now(),
              output: 1620,
              duration: 36000,
              complete: false,
              input: 12000,
              cached: 9600,
              context: 13620,
              window: 128000,
            },
            {
              tool: "Claude Code",
              at: Date.now() - 95000,
              output: 760,
              duration: 20000,
              complete: true,
            },
          ],
        };
      }
      case "desktop_app":
        return null;
      case "list_listeners":
        return ports;
      case "stop_listener":
        ports = ports.filter((p) => p.pid !== args.pid);
        return;
      case "list_agents":
        return tools.map((a, i) => ({ ...a, cpu: wave(i) * [17, 23, 128][i] }));
      case "list_connections":
        return [
          ...tools,
          ...ports.filter((p) => p.pid !== 2407),
          { name: "ssh", pid: 8100, port: 54021 },
          { name: "Google Drive", pid: 8101, port: 54023 },
        ].map(({ name, pid, port }, i) => {
          const bytes_in =
            (counts.get(pid) ?? 0) + Math.floor((wave(i) * 320000) / (i + 1));
          counts.set(pid, bytes_in);
          return {
            name,
            pid,
            local_port: port,
            local: "127.0.0.1:" + port,
            remote:
              pid === 8100
                ? "203.0.113.10:22"
                : pid === 8101
                  ? "198.51.100.8:443"
                  : i < 2 || pid === 2401 || pid === 2402
                    ? "192.0.2." + (i + 1) + ":443"
                    : "127.0.0.1:" + (59000 + i),
            bytes_in,
            bytes_out: Math.floor(bytes_in * (i % 2 ? 1.7 : 0.24)),
          };
        });
      case "list_tunnels":
        return [
          {
            name: "utun4",
            address: "10.8.0.2",
            bytes_in: 34561024,
            bytes_out: 8251000,
          },
        ];
      case "tailscale_status":
        return JSON.stringify({
          BackendState: "Running",
          Peer: ["studio-mac", "build-server", "travel-laptop"].map(
            (HostName, i) => ({
              HostName,
              Online: i !== 2,
              OS: i === 1 ? "Linux" : "macOS",
              TailscaleIPs: ["100.64.0." + (i + 1)],
            }),
          ),
        });
      case "server_report":
        return (
          "Simulated report • " +
          args.host +
          "\nUptime 14 days   Load 0.21   Disk 38% used"
        );
      default:
        throw new Error("Unsupported demo command");
    }
  }
  return async <T>(command: string, args?: unknown) =>
    sample(command, args) as T;
}
