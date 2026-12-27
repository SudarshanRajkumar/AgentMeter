mod cost;
mod agents;
mod network;
mod quit;
mod usage;

use std::collections::{HashMap, HashSet};
use std::process::Command;
use std::time::{Duration, Instant};

const IDLE_LIMIT_SECS: u64 = 10 * 60;
const POLL: Duration = Duration::from_secs(5);

#[derive(serde::Serialize, Debug, PartialEq, Clone)]
struct Listener {
    port: u16,
    pid: u32,
    name: String,
    address: String,
}

/// Parses `lsof -F pcn`: one field per line, tagged by its first character.
fn parse(output: &str) -> Vec<Listener> {
    let (mut pid, mut name) = (0, String::new());
    let mut found: Vec<Listener> = Vec::new();
    for line in output.lines() {
        let mut chars = line.chars();
        let tag = chars.next();
        let value = chars.as_str();
        match tag {
            Some('p') => {
                pid = value.parse().unwrap_or(0);
                name.clear();
            }
            Some('c') => name = value.to_string(),
            Some('n') => {
                let Some((address, port)) = value.rsplit_once(':') else {
                    continue;
                };
                let Ok(port) = port.parse() else { continue };
                // IPv4 and IPv6 sockets of one server collapse into one row.
                if pid > 1 && !found.iter().any(|l| l.pid == pid && l.port == port) {
                    found.push(Listener {
                        port,
                        pid,
                        name: name.clone(),
                        address: address.to_string(),
                    });
                }
            }
            _ => {}
        }
    }
    found.sort_by_key(|l| (l.port, l.pid));
    found
}

/// (pid, local port) of every connected socket in `lsof -F pn` output.
fn parse_busy(output: &str) -> HashSet<(u32, u16)> {
    let mut pid = 0;
    let mut busy = HashSet::new();
    for line in output.lines() {
        if let Some(value) = line.strip_prefix('p') {
            pid = value.parse().unwrap_or(0);
        } else if let Some((local, _)) = line.strip_prefix('n').and_then(|v| v.split_once("->")) {
            if let Some(port) = local.rsplit_once(':').and_then(|(_, p)| p.parse().ok()) {
                busy.insert((pid, port));
            }
        }
    }
    busy
}

/// (pid, port) -> when it was last seen busy or first seen, and whether we already notified.
type IdleState = HashMap<(u32, u16), (Instant, bool)>;

/// Returns the listeners that have just crossed the idle limit, once per idle stretch.
fn newly_idle(
    state: &mut IdleState,
    listeners: &[Listener],
    busy: &HashSet<(u32, u16)>,
    now: Instant,
    limit: Duration,
) -> Vec<Listener> {
    state.retain(|key, _| listeners.iter().any(|l| (l.pid, l.port) == *key));
    let mut idle = Vec::new();
    for l in listeners {
        let key = (l.pid, l.port);
        let entry = state.entry(key).or_insert((now, false));
        if busy.contains(&key) {
            *entry = (now, false);
        } else if !entry.1 && now.duration_since(entry.0) >= limit {
            entry.1 = true;
            idle.push(l.clone());
        }
    }
    idle
}

fn lsof(args: &[&str]) -> Option<String> {
    let output = Command::new("/usr/sbin/lsof").args(args).output().ok()?;
    if !output.status.success() && output.stdout.is_empty() && !output.stderr.is_empty() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// macOS services run from "/", servers you start run from a folder.
fn started_from_a_folder(pid: u32) -> bool {
    lsof(&["-a", "-p", &pid.to_string(), "-d", "cwd", "-Fn"])
        .is_some_and(|out| out.lines().any(|l| l.starts_with('n') && l != "n/"))
}

fn notify(l: &Listener, limit: Duration) {
    let message = format!(
        "Port {} ({}) has had no connections for {} min.",
        l.port,
        l.name,
        limit.as_secs() / 60
    );
    // The text is passed as an argument, never spliced into the script.
    let shown = Command::new("/usr/bin/osascript")
        .args(["-e", "on run argv"])
        .args([
            "-e",
            "display notification (item 1 of argv) with title \"AgentMeter\"",
        ])
        .args(["-e", "end run"])
        .arg(message)
        .status();
    if !shown.is_ok_and(|s| s.success()) {
        eprintln!("Could not show a notification for port {}", l.port);
    }
}

/// Runs in Rust so it keeps counting while the window is minimised.
fn watch_idle(limit: Duration) {
    let mut state = IdleState::new();
    loop {
        // A failed probe skips this round rather than counting it as idle.
        if let (Ok(listeners), Some(connected)) = (
            list_listeners(),
            lsof(&["-nP", "-iTCP", "-sTCP:ESTABLISHED", "-Fpn"]),
        ) {
            let busy = parse_busy(&connected);
            for l in newly_idle(&mut state, &listeners, &busy, Instant::now(), limit) {
                if started_from_a_folder(l.pid) {
                    notify(&l, limit);
                }
            }
        }
        std::thread::sleep(POLL);
    }
}

#[derive(serde::Serialize, Debug, PartialEq)]
struct Connection {
    pid: u32,
    name: String,
    local: String,
    remote: String,
    local_port: u16,
    bytes_in: u64,
    bytes_out: u64,
}

/// Parses `nettop -J bytes_in,bytes_out`: a "name.pid" row, then one row per socket.
fn parse_traffic(output: &str) -> Vec<Connection> {
    let (mut pid, mut name) = (0, String::new());
    let mut found = Vec::new();
    for line in output.lines() {
        let mut fields = line.trim_end_matches(',').rsplitn(3, ',');
        let (Some(out), Some(inn), Some(head)) = (fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        let (Ok(bytes_out), Ok(bytes_in)) = (out.parse(), inn.parse()) else {
            continue;
        };
        if let Some((proto, (local, remote))) = head
            .split_once(' ')
            .and_then(|(proto, rest)| Some((proto, rest.split_once("<->")?)))
        {
            // nettop writes IPv6 ports as "address.port".
            let separator = if proto.ends_with('6') { '.' } else { ':' };
            let Some(local_port) = local
                .rsplit_once(separator)
                .and_then(|(_, p)| p.parse().ok())
            else {
                continue;
            };
            found.push(Connection {
                pid,
                name: name.clone(),
                local: local.to_string(),
                remote: remote.to_string(),
                local_port,
                bytes_in,
                bytes_out,
            });
        } else if let Some((process, id)) = head.rsplit_once('.') {
            pid = id.parse().unwrap_or(0);
            name = process.to_string();
        }
    }
    found
}

#[tauri::command(async)]
fn list_connections() -> Result<Vec<Connection>, String> {
    let output = Command::new("/usr/bin/nettop")
        .args([
            "-L",
            "1",
            "-x",
            "-n",
            "-m",
            "tcp",
            "-J",
            "bytes_in,bytes_out",
        ])
        .output()
        .map_err(|e| format!("Could not run nettop: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    Ok(parse_traffic(&String::from_utf8_lossy(&output.stdout)))
}

#[tauri::command(async)]
fn list_listeners() -> Result<Vec<Listener>, String> {
    let output = Command::new("/usr/sbin/lsof")
        .args(["+c", "0", "-nP", "-iTCP", "-sTCP:LISTEN", "-Fpcn"])
        .output()
        .map_err(|e| format!("Could not run lsof: {e}"))?;
    // lsof exits 1 when nothing matches, so only treat stderr-only runs as failures.
    if !output.status.success() && output.stdout.is_empty() && !output.stderr.is_empty() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    Ok(parse(&String::from_utf8_lossy(&output.stdout)))
}

#[tauri::command(async)]
fn stop_listener(pid: u32, port: u16) -> Result<(), String> {
    // Re-check just before signalling, so a stale row cannot hit a reused PID.
    let still_there = list_listeners()?
        .iter()
        .any(|l| l.pid == pid && l.port == port);
    if !still_there || pid == std::process::id() {
        return Err(format!(
            "PID {pid} is not a stoppable listener on port {port}"
        ));
    }
    let status = Command::new("/bin/kill")
        .args(["-TERM", &pid.to_string()])
        .status()
        .map_err(|e| format!("Could not run kill: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("Not allowed to stop PID {pid}"))
    }
}

fn main() {
    // PORT_KILLER_IDLE_SECS shortens the wait for testing and demos.
    let limit = std::env::var("PORT_KILLER_IDLE_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(IDLE_LIMIT_SECS);
    std::thread::spawn(move || watch_idle(Duration::from_secs(limit)));

    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            list_listeners,
            agents::list_agents,
            usage::token_usage,
            quit::desktop_app,
            list_connections,
            stop_listener,
            network::list_tunnels,
            network::tailscale_status,
            network::server_report
        ])
        .run(tauri::generate_context!())
        .expect("failed to run AgentMeter");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_dual_stack_sockets_and_sorts_by_port() {
        let rows =
            parse("p20\ncnode\nf1\nn*:5173\nf2\nn[::1]:5173\np10\ncPython\nn127.0.0.1:8888\n");
        let got: Vec<_> = rows
            .iter()
            .map(|l| (l.port, l.pid, l.name.as_str()))
            .collect();
        assert_eq!(got, [(5173, 20, "node"), (8888, 10, "Python")]);
    }

    #[test]
    fn reads_the_local_port_of_connections() {
        let busy = parse_busy("p20\nn127.0.0.1:3000->127.0.0.1:5555\nn[::1]:8888->[::1]:6000\n");
        assert_eq!(busy, HashSet::from([(20, 3000), (20, 8888)]));
    }

    #[test]
    fn notifies_once_per_idle_stretch() {
        let listeners = parse("p20\ncnode\nn*:3000\n");
        let (quiet, busy) = (HashSet::new(), HashSet::from([(20, 3000)]));
        let mut state = IdleState::new();
        let start = Instant::now();
        let mut at = |secs, busy: &HashSet<(u32, u16)>| {
            let now = start + Duration::from_secs(secs);
            newly_idle(&mut state, &listeners, busy, now, Duration::from_secs(600)).len()
        };
        assert_eq!(at(0, &quiet), 0);
        assert_eq!(at(599, &quiet), 0);
        assert_eq!(at(600, &quiet), 1);
        assert_eq!(at(900, &quiet), 0);
        assert_eq!(at(901, &busy), 0);
        assert_eq!(at(1500, &quiet), 0);
        assert_eq!(at(1501, &quiet), 1);
    }

    #[test]
    fn reads_connection_traffic_for_both_ip_versions() {
        let rows = parse_traffic(
            ",bytes_in,bytes_out,\nnode.20,35,7,\ntcp4 127.0.0.1:3000<->127.0.0.1:5555,25,7,\ntcp4 127.0.0.1:3000<->*:*,,,\ntcp6 ::1.8080<->::1.6000,10,0,\n",
        );
        let got: Vec<_> = rows
            .iter()
            .map(|c| (c.pid, c.local_port, c.bytes_in, c.bytes_out))
            .collect();
        assert_eq!(got, [(20, 3000, 25, 7), (20, 8080, 10, 0)]);
    }

    #[test]
    fn skips_unparseable_addresses() {
        assert!(parse("p20\ncnode\nnnoport\nn*:*\n").is_empty());
    }
}

#[test]
#[ignore = "requires a running Codex client with TCP activity"]
fn live_agent_connection() {
    let tools = agents::list_agents().unwrap();
    let connections = list_connections().unwrap();
    let rows = serde_json::to_value(tools).unwrap();
    let matches = connections
        .iter()
        .filter(|c| {
            rows.as_array()
                .unwrap()
                .iter()
                .any(|r| r["name"] == "Codex" && r["pid"] == c.pid)
        })
        .count();
    println!("Matched {matches} live Codex sockets");
    assert!(matches > 0);
}
