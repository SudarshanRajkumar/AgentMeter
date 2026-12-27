import type { Agent, Connection, Listener } from "./data";

export const categories = [
  "Agents",
  "Dev tools",
  "VPS / SSH",
  "Cloud storage",
] as const;
export type Category = (typeof categories)[number];
export type Flow = Connection & { id: string; rateIn: number; rateOut: number };
export type Focus = { pid: number; port: number; remote?: string };

const agents =
  /^(codex|claude|cursor|copilot|chatgpt|ollama|gemini|opencode|aider|lm studio|llama-server|windsurf|goose|continue|claude code)(?:$|[ ._-])/i;
const dev =
  /^(t3 code|code|vs code|visual studio code|zed|jetbrains|idea|pycharm|webstorm|xcode|android studio|sublime text|node(?:js)?|bun|deno|vite|next-server|npm|pnpm|yarn|python[\d.]*|uvicorn|gunicorn|jupyter|java|ruby|rails|php|go|cargo|rust-analyzer|dotnet|postgres(?:ql)?|mysqld?|mariadbd|mongod|redis-server|docker|com\.docker|kubectl|kubelet|ngrok|cloudflared|git|gcloud|terraform|gradle|adb|webpack|tsx|flask|rustc|supabase|vercel|wrangler|colima)(?:$|[ ._(-])/i;
const storage =
  /^(dropbox|onedrive|google drive|googledrivefs|drivefs|bird|icloud drive|iclouddrive|rclone|s3cmd|s5cmd|azcopy|gsutil|backblaze|nextcloud|syncthing|box drive|boxfileprovider|cyberduck|mountain duck|transmit|megasync|proton drive)(?:$|[ ._-])/i;
const server =
  /^(ssh|sftp|scp|sshfs|mosh-client|termius|tailscale ssh|remote desktop|screen sharing)(?:$|[ ._-])/i;

export function category(name: string, agent = false): Category | null {
  if (agent || agents.test(name)) return "Agents";
  if (storage.test(name)) return "Cloud storage";
  if (server.test(name)) return "VPS / SSH";
  return dev.test(name) ? "Dev tools" : null;
}

// macOS nettop separates an IPv6 port with a dot, IPv4 with a colon.
export function endpoint(value: string) {
  const index =
    value.startsWith("[") || value.split(":").length === 2
      ? value.lastIndexOf(":")
      : value.lastIndexOf(".");
  if (index < 1) return null;
  const host = value.slice(0, index).replace(/^\[|\]$/g, "");
  const port = Number(value.slice(index + 1));
  if (!port || port > 65535 || !Number.isInteger(port)) return null;
  return { host, port };
}

export function connections(
  flows: Flow[],
  tools: Agent[],
  listeners: Listener[],
  servers: string[],
) {
  const ids = new Set(tools.map((t) => t.pid));
  const local = new Set(listeners.map((l) => l.pid + ":" + l.port));
  return flows.flatMap((f) => {
    const dest = endpoint(f.remote);
    if (
      !dest ||
      /^(127\.|::1$|::ffff:127\.|0\.0\.0\.0$|::$|localhost$)/i.test(dest.host)
    )
      return [];
    const incoming = local.has(f.pid + ":" + f.local_port);
    const saved = servers.find(
      (s) => s.split("@").pop()?.toLowerCase() === dest.host.toLowerCase(),
    );
    const ssh = dest.port === 22 && !incoming;
    const group = saved || ssh ? "VPS / SSH" : category(f.name, ids.has(f.pid));
    if (!group) return [];
    const reason = saved
      ? "Saved server IP"
      : ssh
        ? "SSH port"
        : group === "Cloud storage"
          ? "Storage client"
          : group === "VPS / SSH"
            ? "Remote client"
            : group;
    return [{ ...f, group, reason, host: dest.host, port: dest.port }];
  });
}
export type Remote = ReturnType<typeof connections>[number];
