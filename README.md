# AgentMeter

AgentMeter is a macOS desktop app for tracking AI coding costs, turn speeds, local development servers and TCP traffic. It uses Svelte 5, Tauri 2 and Rust.

## Ports and remote connections

**Ports** lists recognized AI agents, development tools, remote clients and cloud storage clients. Filter by category, process, PID, port or IP. Select **Traffic** next to a peer to follow that connection. **Traffic** without a filter still includes other applications for bandwidth troubleshooting.

- **Agents** includes Codex, Claude, Cursor, Ollama and other recognized clients.
- **Dev tools** includes T3 Code, editors, language runtimes, containers and databases. A runtime name alone cannot identify the project.
- **VPS / SSH** matches remote clients such as SSH and SFTP, remote port 22 and exact server IPs saved in Network. These are hints. SSH can also connect to a computer on your LAN.
- **Cloud storage** matches recognized clients such as Google Drive, Dropbox, OneDrive and rclone. An HTTPS connection from a browser does not reveal the storage account.

While the app runs, it keeps up to 30 recently disconnected SSH and storage endpoints in memory for 30 minutes. Switching modes clears this history. This view uses local socket metadata and performs no remote probes. Only the separate Network server checks initiate SSH connections.

## Quick demo

From the project directory, run `bun install` and `bun run dev` to try simulated data in a browser. In the macOS app, click **Start demo**. All four views use simulated data in this mode. Stop removes a simulated process, server checks return sample reports, and demo settings stay separate from saved pins and hosts. The native idle notification service continues running in the background.

1. **Agents** shows combined TCP throughput and per-tool process activity. Expand a row to see PIDs and sockets. Open **Session audit** after a few seconds to compare transfer speeds or copy CSV.
2. **Ports** lets you pin a port, filter listeners and inspect the owning PID. Click **Traffic** beside port 4321.
3. **Traffic** shows incoming and outgoing rates. Moving dots indicate relative volume. Clear the port filter to see the busiest connections.
4. **Network** shows VPN tunnels, Tailscale peers and saved SSH hosts. Try **Check** on the sample server.

**Exit demo** returns to live data. Each mode change starts a fresh audit. To try real local traffic, run `python3 demo/traffic.py` and stop it with Ctrl+C.

## Cost estimates

On **Agents**, choose **Today** or **Last 7 days**. Both start at local midnight and include today. Expand a tool to inspect model totals and uncached input, cache read, cache write and output tokens. The estimate updates from local sessions, including activity before the app opened. Missing, deleted or malformed logs can leave gaps. Multiple sessions of one tool are combined.

Rates are standard USD API prices checked December 27, 2026 against [OpenAI GPT-6.3 Astra](https://developers.openai.com/api/docs/models/gpt-6.3-astra) and [Anthropic pricing](https://platform.claude.com/docs/en/about-claude/pricing). They are stored in `src-tauri/src/cost.rs`. Subscription fees, credits, tool charges, priority tiers and regional adjustments are excluded. Unknown models appear as unpriced. Codex cache writes use short retention. Claude writes use the reported retention split where available and otherwise assume five minutes.

## Measurements

The app samples macOS process names and CPU with ps, TCP counters with nettop and listening ports with lsof. Agent detection matches executable names and selected app helpers. Generic runtimes and unrecognized helpers can be missed. CPU is summed across processes and may exceed 100%. The Agents tab reads local Codex and Claude Code JSONL session files for usage metadata. The parser skips message bodies. Only aggregate measurements are passed to the view.

The audit groups by tool across the current session. Average speed divides observed bytes by sampled time, including quiet intervals. Peak is the highest combined sample. TCP active is the share of observed time with nonzero traffic. Short-lived sockets can be missed. Data includes background transfers. Output speed divides reported output tokens by elapsed turn time, including waiting and tool calls. Codex updates during a turn and reports first-token latency at completion when supplied. Claude Code reports completed turns. Each tool shows its latest reading across recently changed local sessions.

**Bandwidth check** compares non-loopback TCP, including LAN transfers. Inspect another process to view endpoints. A regular macOS app can receive a quit request. Stopping a listener terminates its whole process. Save work first. Other background processes are view-only. A traffic spike is a clue, not proof of congestion.

Live Stop sends SIGTERM to the confirmed process, which can close multiple ports. SSH reports require key access and a known host. The app checks for idle servers after ten minutes while running.

## Development

Install Bun, Rust and the macOS build tools. Run `bun install` and `bun run tauri dev` for live data. The standalone Vite frontend uses simulated data.

Run `bun run check`, `bun test` and `cargo test --manifest-path src-tauri/Cargo.toml`. Build with `bun run tauri build`.
