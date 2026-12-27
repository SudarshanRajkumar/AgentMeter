use crate::cost::{Charge, Cost, Counts, Ledger};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs,
    io::{BufRead, BufReader, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::{LazyLock, Mutex},
    time::SystemTime,
};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

// Deserialize only telemetry fields. Prompt and response bodies are ignored.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Event {
    timestamp: String,
    r#type: String,
    subtype: String,
    payload: Option<Payload>,
    message: Option<Message>,
    #[serde(rename = "durationMs")]
    duration: Option<u64>,
    #[serde(rename = "isSidechain")]
    side: bool,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Payload {
    model: Option<String>,
    r#type: String,
    info: Option<Info>,
    duration_ms: Option<u64>,
    time_to_first_token_ms: Option<u64>,
}
#[derive(Deserialize)]
struct Info {
    total_token_usage: Counts,
    last_token_usage: Counts,
    model_context_window: Option<u64>,
}
#[derive(Deserialize)]
struct Message {
    #[serde(default)]
    model: String,
    id: String,
    usage: Counts,
}

#[derive(Default, Serialize, Clone, Debug)]
pub struct Reading {
    tool: &'static str,
    at: i64,
    output: u64,
    duration: u64,
    first: Option<u64>,
    complete: bool,
    input: u64,
    cached: u64,
    context: u64,
    window: Option<u64>,
}
#[derive(Default)]
struct Session {
    offset: u64,
    model: String,
    charges: Vec<Charge>,
    claude: HashMap<String, Charge>,
    previous_counts: Option<(u64, u64)>,
    baseline: Option<u64>,
    total: Option<u64>,
    start: Option<i64>,
    messages: HashMap<String, u64>,
    reading: Option<Reading>,
}
impl Session {
    fn record(&mut self, e: Event) {
        let Ok(t) = OffsetDateTime::parse(&e.timestamp, &Rfc3339) else {
            return;
        };
        let at = (t.unix_timestamp_nanos() / 1_000_000) as i64;
        if e.r#type == "turn_context" {
            self.model = e.payload.and_then(|p| p.model).unwrap_or_default();
        } else if e.r#type == "event_msg" {
            let Some(p) = e.payload else { return };
            match p.r#type.as_str() {
                "task_started" => {
                    self.start = Some(at);
                    self.baseline = self.total;
                }
                "token_count" => {
                    let Some(info) = p.info else { return };
                    let last = info.last_token_usage;
                    let total = info.total_token_usage.output_tokens;
                    let key = (info.total_token_usage.input_tokens, total);
                    if self.previous_counts.replace(key) != Some(key) && key != (0, 0) {
                        self.charges.push(Charge {
                            at,
                            model: self.model.clone(),
                            usage: last.clone(),
                        });
                    }
                    let prior = self.total.replace(total);
                    let Some(start) = self.start else { return };
                    if prior == Some(total) || at <= start {
                        return;
                    }
                    let base = *self
                        .baseline
                        .get_or_insert(total.saturating_sub(last.output_tokens));
                    let output = total.saturating_sub(base);
                    if output == 0 {
                        return;
                    }
                    self.reading = Some(Reading {
                        tool: "Codex",
                        at,
                        output,
                        duration: (at - start) as u64,
                        input: last.input_tokens,
                        cached: last.cached_input_tokens,
                        context: last.total_tokens,
                        window: info.model_context_window,
                        ..Default::default()
                    });
                }
                "task_complete" => {
                    if let (Some(start), Some(r)) = (self.start.take(), self.reading.as_mut()) {
                        if r.at > start {
                            r.duration = p.duration_ms.filter(|d| *d > 0).unwrap_or(r.duration);
                            r.at = at;
                            r.first = p.time_to_first_token_ms;
                            r.complete = true;
                        }
                    }
                }
                "turn_aborted" => self.start = None,
                _ => (),
            }
        } else if e.r#type == "assistant" {
            if let Some(m) = e.message {
                if m.model != "<synthetic>"
                    && self
                        .claude
                        .get(&m.id)
                        .is_none_or(|c| c.usage.output_tokens <= m.usage.output_tokens)
                {
                    self.claude.insert(
                        m.id.clone(),
                        Charge {
                            at,
                            model: m.model,
                            usage: m.usage.clone(),
                        },
                    );
                }
                if e.side {
                    return;
                }
                let n = self.messages.entry(m.id).or_default();
                *n = (*n).max(m.usage.output_tokens);
            }
        } else if e.r#type == "system" && e.subtype == "turn_duration" {
            let output = self.messages.values().sum();
            self.messages.clear();
            if let Some(duration) = e.duration.filter(|d| *d > 0 && output > 0) {
                self.reading = Some(Reading {
                    tool: "Claude Code",
                    at,
                    output,
                    duration,
                    complete: true,
                    ..Default::default()
                });
            }
        }
    }
    fn update(&mut self, path: &Path) -> std::io::Result<()> {
        let mut f = fs::File::open(path)?;
        let len = f.metadata()?.len();
        if len < self.offset {
            *self = Self::default()
        }
        if len == self.offset {
            return Ok(());
        }
        f.seek(SeekFrom::Start(self.offset))?;
        let mut reader = BufReader::new(f);
        let mut buf = Vec::new();
        loop {
            buf.clear();
            let n = reader.read_until(b'\n', &mut buf)?;
            if !buf.ends_with(b"\n") {
                break;
            }
            self.offset += n as u64;
            if let Ok(event) = serde_json::from_slice(&buf) {
                self.record(event);
            }
        }
        Ok(())
    }
}
fn files(dir: &Path, depth: usize, out: &mut Vec<(SystemTime, PathBuf)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if kind.is_dir() && depth > 0 {
            files(&path, depth - 1, out)
        } else if kind.is_file() && path.extension().is_some_and(|s| s == "jsonl") {
            if let Ok(at) = entry.metadata().and_then(|m| m.modified()) {
                out.push((at, path))
            }
        }
    }
}
static CACHE: LazyLock<Mutex<HashMap<PathBuf, Session>>> = LazyLock::new(Default::default);

#[derive(Serialize, Debug)]
pub struct Report {
    readings: Vec<Reading>,
    costs: Vec<Cost>,
    skipped: usize,
}
#[tauri::command(async)]
pub fn token_usage(since: i64) -> Result<Report, String> {
    let mut ledger = Ledger::new();
    let mut seen = std::collections::HashSet::new();
    let mut skipped = 0;
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or("Home folder unavailable")?;
    let mut cache = CACHE.lock().map_err(|_| "Telemetry unavailable")?;
    let mut result = vec![];
    let mut keep = vec![];
    for (folder, depth) in [(".codex/sessions", 3), (".claude/projects", 3)] {
        let mut candidates = vec![];
        files(&home.join(folder), depth, &mut candidates);
        candidates.sort_unstable_by(|a, b| b.0.cmp(&a.0));
        let mut latest: Option<Reading> = None;
        for (index, (modified, path)) in candidates.into_iter().enumerate() {
            let stamp = modified
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as i64;
            if index >= 3 && stamp < since {
                break;
            }
            let session = cache.entry(path.clone()).or_default();
            if session.update(&path).is_err() {
                skipped += 1;
                continue;
            }
            for charge in session.charges.iter().filter(|c| c.at >= since) {
                charge.add("Codex", &mut ledger)
            }
            for (id, charge) in &session.claude {
                if charge.at >= since && seen.insert(id.clone()) {
                    charge.add("Claude Code", &mut ledger)
                }
            }
            keep.push(path);
            if let Some(r) = &session.reading {
                if latest.as_ref().is_none_or(|old| r.at > old.at) {
                    latest = Some(r.clone())
                }
            }
        }
        result.extend(latest);
    }
    cache.retain(|k, _| keep.contains(k));
    Ok(Report {
        readings: result,
        costs: ledger.into_values().collect(),
        skipped,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn push(s: &mut Session, second: u8, mut e: serde_json::Value) {
        e["timestamp"] = format!("2026-12-27T10:00:{second:02}.000Z").into();
        s.record(serde_json::from_value(e).unwrap());
    }
    #[test]
    fn codex_counts_deltas_and_finalizes_time() {
        use serde_json::json;
        let mut s = Session::default();
        for (sec, p) in [
            (0, json!({"type":"task_started"})),
            (
                2,
                json!({"type":"token_count","info":{"last_token_usage":{"output_tokens":20},"total_token_usage":{"output_tokens":120}}}),
            ),
            (
                3,
                json!({"type":"token_count","info":{"last_token_usage":{"output_tokens":10},"total_token_usage":{"output_tokens":130}}}),
            ),
            (
                4,
                json!({"type":"task_complete","duration_ms":3999,"time_to_first_token_ms":200}),
            ),
        ] {
            push(&mut s, sec, json!({"type":"event_msg","payload":p}));
        }
        let r = s.reading.unwrap();
        assert_eq!((r.output, r.duration, r.first), (30, 3999, Some(200)));
    }
    #[test]
    fn claude_deduplicates_blocks() {
        use serde_json::json;
        let mut s = Session::default();
        for n in [20, 20, 24] {
            push(
                &mut s,
                1,
                json!({"type":"assistant","message":{"id":"a","usage":{"output_tokens":n}}}),
            );
        }
        push(
            &mut s,
            3,
            json!({"type":"system","subtype":"turn_duration","durationMs":3000}),
        );
        assert_eq!(s.reading.unwrap().output, 24);
    }
    #[test]
    #[ignore = "requires local session telemetry"]
    fn local_readings() {
        let rows = token_usage(0).unwrap();
        println!("{rows:?}");
        assert!(rows
            .costs
            .iter()
            .any(|c| c.tool == "Codex" && c.usd.unwrap_or_default() > 0.));
        assert!(rows
            .readings
            .iter()
            .any(|r| r.tool == "Codex" && r.output > 0));
    }
}
