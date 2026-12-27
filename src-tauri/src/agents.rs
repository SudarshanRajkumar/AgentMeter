use std::process::Command;

#[derive(serde::Serialize)]
pub struct Agent {
    pid: u32,
    name: &'static str,
    cpu: f32,
}

fn parse(line: &str) -> Option<Agent> {
    let mut fields = line.split_whitespace();
    let pid = fields.next()?.parse().ok()?;
    let cpu = fields.next()?.parse().ok()?;
    let path = fields.collect::<Vec<_>>().join(" ");
    let executable = path.rsplit('/').next()?;
    let name = match executable {
        "codex" | "Codex" => "Codex",
        "claude" => "Claude Code",
        "Claude" => "Claude",
        "Cursor" => "Cursor",
        "ollama" | "Ollama" => "Ollama",
        "opencode" => "OpenCode",
        "gemini" => "Gemini",
        "ChatGPT" => "ChatGPT",
        "copilot" => "Copilot",
        _ if executable.starts_with("codex-") && executable.ends_with("-apple-darwin") => "Codex",
        _ => ["Claude", "Cursor", "Codex"].into_iter().find(|app| {
            path.contains(&format!("/{app}.app/Contents/"))
                && executable.starts_with(&format!("{app} Helper"))
        })?,
    };
    Some(Agent { pid, name, cpu })
}

#[tauri::command(async)]
pub fn list_agents() -> Result<Vec<Agent>, String> {
    // comm excludes arguments, which may contain prompts or credentials.
    let output = Command::new("/bin/ps")
        .args(["-axww", "-o", "pid=,pcpu=,comm="])
        .env("LC_ALL", "C")
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err("Unable to read process activity".into());
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(parse)
        .collect())
}

#[test]
fn matches_executables_and_scoped_helpers() {
    let a = parse("  41  1.2 /Applications/Claude.app/Contents/MacOS/Claude Helper (Renderer)")
        .unwrap();
    assert_eq!((a.pid, a.cpu, a.name), (41, 1.2, "Claude"));
    assert_eq!(
        parse("43 0.0 /usr/local/bin/claude").unwrap().name,
        "Claude Code"
    );
    assert!(parse("42 2.0 /bin/CursorUIViewService").is_none());
    assert!(parse("43 0.0 /tmp/Claude Helper").is_none());
}
