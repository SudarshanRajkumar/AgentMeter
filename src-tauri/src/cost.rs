// Standard API prices in USD per million tokens. See README for sources and date.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
#[derive(Default, Deserialize, Clone)]
#[serde(default)]
pub struct Cache {
    ephemeral_1h_input_tokens: u64,
}
#[derive(Default, Deserialize, Clone)]
#[serde(default)]
pub struct Counts {
    pub output_tokens: u64,
    pub input_tokens: u64,
    pub cached_input_tokens: u64,
    pub total_tokens: u64,
    pub cache_write_input_tokens: u64,
    cache_read_input_tokens: u64,
    cache_creation_input_tokens: u64,
    cache_creation: Option<Cache>,
}
#[derive(Default, Serialize, Debug)]
pub struct Cost {
    pub tool: &'static str,
    pub model: String,
    pub requests: u64,
    pub input: u64,
    pub reads: u64,
    pub writes: u64,
    pub output: u64,
    pub usd: Option<f64>,
}
pub struct Charge {
    pub at: i64,
    pub model: String,
    pub usage: Counts,
}
pub type Ledger = BTreeMap<(&'static str, String), Cost>;
impl Charge {
    pub fn add(&self, tool: &'static str, ledger: &mut Ledger) {
        let u = &self.usage;
        let (input, reads, writes) = if tool == "Codex" {
            (
                u.input_tokens
                    .saturating_sub(u.cached_input_tokens + u.cache_write_input_tokens),
                u.cached_input_tokens,
                u.cache_write_input_tokens,
            )
        } else {
            (
                u.input_tokens,
                u.cache_read_input_tokens,
                u.cache_creation_input_tokens,
            )
        };
        let total = input + reads + writes;
        if total == 0 && u.output_tokens == 0 {
            return;
        }
        let hour = u
            .cache_creation
            .as_ref()
            .map_or(0, |c| c.ephemeral_1h_input_tokens.min(writes));
        let row = ledger
            .entry((tool, self.model.clone()))
            .or_insert_with(|| Cost {
                tool,
                model: self.model.clone(),
                usd: Some(0.),
                ..Default::default()
            });
        row.requests += 1;
        row.input += input;
        row.reads += reads;
        row.writes += writes;
        row.output += u.output_tokens;
        // Input, cache read, short write, long write, output. Tier applies per request.
        let (i, r, w, h, o) = match self.model.as_str() {
            "gpt-6.3-astra" if total > 272000 => (16., 0.8, 20., 40., 60.),
            "gpt-6.3-astra" => (8., 0.4, 10., 20., 40.),
            "claude-sonnet-5-6" | "claude-sonnet-5-5" => (2., 0.1, 2.5, 4., 10.),
            "claude-opus-5-6" => (4., 0.2, 5., 8., 20.),
            "claude-haiku-5-5" if total > 100000 => (0.5, 0.05, 0.625, 1., 2.5),
            "claude-haiku-5-5" => (0.1, 0.01, 0.125, 0.2, 0.5),
            _ => {
                row.usd = None;
                return;
            }
        };
        row.usd = Some(
            row.usd.unwrap_or_default()
                + (input as f64 * i
                    + reads as f64 * r
                    + (writes - hour) as f64 * w
                    + hour as f64 * h
                    + u.output_tokens as f64 * o)
                    / 1_000_000.,
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn price(tool: &'static str, model: &str, usage: Counts) -> Option<f64> {
        let mut ledger = Ledger::new();
        Charge {
            at: 0,
            model: model.into(),
            usage,
        }
        .add(tool, &mut ledger);
        ledger.into_values().next().unwrap().usd
    }
    #[test]
    fn codex_cache_is_part_of_input() {
        let u = Counts {
            input_tokens: 10000,
            cached_input_tokens: 8000,
            output_tokens: 1000,
            ..Default::default()
        };
        assert_eq!(price("Codex", "unknown", u.clone()), None);
        assert_eq!(price("Codex", "gpt-6.3-astra", u), Some(0.0592));
    }
    #[test]
    fn claude_writes_have_separate_rates() {
        let u = Counts {
            input_tokens: 1000,
            cache_read_input_tokens: 1000,
            cache_creation_input_tokens: 2000,
            cache_creation: Some(Cache {
                ephemeral_1h_input_tokens: 1000,
            }),
            ..Default::default()
        };
        assert_eq!(price("Claude Code", "claude-sonnet-5-6", u), Some(0.0086));
    }
}
