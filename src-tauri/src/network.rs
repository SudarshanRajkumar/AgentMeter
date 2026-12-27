//! Read-only views of Tailscale, VPN interfaces and remote servers.

use std::path::Path;
use std::process::Command;

#[derive(serde::Serialize, Debug, PartialEq)]
pub struct Tunnel {
    name: String,
    address: String,
    bytes_in: u64,
    bytes_out: u64,
}

fn run(program: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| format!("Could not run {program}: {e}"))?;
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if message.is_empty() {
            format!("{program} failed")
        } else {
            message
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Tunnel interfaces that are up and have an IPv4 address, which is what a connected VPN looks like.
fn parse_tunnels(ifconfig: &str, netstat: &str) -> Vec<Tunnel> {
    let mut current: Option<&str> = None;
    let mut tunnels = Vec::new();
    for line in ifconfig.lines() {
        if !line.starts_with(char::is_whitespace) {
            current = line
                .split_once(": ")
                .filter(|(name, flags)| {
                    ["utun", "ppp", "ipsec", "tun", "tap"]
                        .iter()
                        .any(|p| name.starts_with(p))
                        && flags.contains("<UP,")
                })
                .map(|(name, _)| name);
        } else if let (Some(name), Some(rest)) = (current, line.trim().strip_prefix("inet ")) {
            let address = rest.split_whitespace().next().unwrap_or("").to_string();
            // The <Link#> row ends: Ipkts Ierrs Ibytes Opkts Oerrs Obytes Coll
            let counters: Vec<&str> = netstat
                .lines()
                .map(|l| l.split_whitespace().collect::<Vec<_>>())
                .find(|f| f.first() == Some(&name) && f.len() >= 9 && f[2].starts_with("<Link"))
                .unwrap_or_default();
            let from_end = |n: usize| {
                counters
                    .len()
                    .checked_sub(n)
                    .and_then(|i| counters[i].parse().ok())
                    .unwrap_or(0)
            };
            tunnels.push(Tunnel {
                name: name.to_string(),
                address,
                bytes_in: from_end(5),
                bytes_out: from_end(2),
            });
        }
    }
    tunnels
}

#[tauri::command(async)]
pub fn list_tunnels() -> Result<Vec<Tunnel>, String> {
    Ok(parse_tunnels(
        &run("/sbin/ifconfig", &[])?,
        &run("/usr/sbin/netstat", &["-ibn"])?,
    ))
}

/// Raw `tailscale status --json`, or `None` when Tailscale is not installed.
#[tauri::command(async)]
pub fn tailscale_status() -> Result<Option<String>, String> {
    let program = [
        "/Applications/Tailscale.app/Contents/MacOS/Tailscale",
        "/opt/homebrew/bin/tailscale",
        "/usr/local/bin/tailscale",
    ]
    .into_iter()
    .find(|p| Path::new(p).exists());
    program.map(|p| run(p, &["status", "--json"])).transpose()
}

/// Only a plain `host` or `user@host`, so input can never be read as an ssh option.
fn valid_host(host: &str) -> bool {
    !host.is_empty()
        && !host.starts_with('-')
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-@:".contains(c))
}

const REMOTE_REPORT: &str = "echo '== uptime'; uptime; echo '== disk'; df -h /; \
    echo '== listening ports'; ss -tlnp 2>/dev/null || netstat -tln";

/// Uses the SSH keys already set up on this Mac. It never asks for or stores a password.
#[tauri::command(async)]
pub fn server_report(host: String) -> Result<String, String> {
    if !valid_host(&host) {
        return Err("Enter a host such as user@example.com".into());
    }
    run(
        "/usr/bin/ssh",
        &[
            "-o",
            "BatchMode=yes",
            "-o",
            "ConnectTimeout=5",
            "-o",
            "ServerAliveInterval=5",
            "-o",
            "ServerAliveCountMax=2",
            "--",
            &host,
            REMOTE_REPORT,
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_only_connected_tunnels_with_their_counters() {
        let ifconfig = "en0: flags=8863<UP,BROADCAST> mtu 1500\n\tinet 10.0.0.2\nutun0: flags=8051<UP,POINTOPOINT> mtu 1380\n\tinet6 fe80::1\nutun3: flags=8051<UP,POINTOPOINT> mtu 1280\n\tinet 100.64.0.1 --> 100.64.0.1\n";
        let netstat = "utun3 1280 <Link#20> 5 0 1000 6 0 2000 0\n";
        assert_eq!(
            parse_tunnels(ifconfig, netstat),
            [Tunnel {
                name: "utun3".into(),
                address: "100.64.0.1".into(),
                bytes_in: 1000,
                bytes_out: 2000
            }]
        );
    }

    #[test]
    fn rejects_hosts_that_could_become_ssh_options_or_commands() {
        assert!(valid_host("deploy@203.0.113.7"));
        for bad in ["", "-oProxyCommand=x", "host;rm", "a b", "$(id)"] {
            assert!(!valid_host(bad), "{bad}");
        }
    }
}
