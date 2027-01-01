//! Composer groups belong to a provider, even when several gateways serve the same maker.

use std::cmp::Ordering;

use crate::{Model, Pickers};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ProviderFilter {
    Provider(String),
    Family { provider: String, label: String },
}

impl ProviderFilter {
    pub(crate) fn bytes(&self) -> usize {
        match self {
            Self::Provider(id) => id.capacity(),
            Self::Family { provider, label } => provider.capacity() + label.capacity(),
        }
    }
}

pub(crate) fn maker(pk: &Pickers, m: &Model) -> Option<&'static str> {
    // Gateway IDs can carry a prefix, and a gateway can assign a different catalog family
    // to every release. Resolve the downstream model before falling back to that metadata.
    let family = pk.catalog.models.family(&m.key);
    opencode_ui::provider_mark::downstream_maker(m.id())
        .or_else(|| opencode_ui::provider_mark::downstream_maker(&m.name))
        .or_else(|| crate::presets::maker_of(m.id(), family))
        .or_else(|| crate::provider_box::family(m.id()))
        .or_else(|| (m.provider() == "claude-agent").then_some("anthropic"))
}

pub(crate) fn label<'a>(pk: &'a Pickers, m: &'a Model) -> &'a str {
    match maker(pk, m) {
        Some("openai") => "OpenAI",
        Some("deepseek") => "DeepSeek",
        Some("anthropic") => "Claude",
        Some("google") => "Google",
        Some("moonshotai") => "Kimi",
        Some("xai") => "Grok",
        Some("alibaba") => "Qwen",
        Some("zhipuai") => "GLM",
        Some("meta") => "Llama",
        Some("minimax") => "MiniMax",
        Some("mistral") => "Mistral",
        Some("doubao") => "Doubao",
        Some("cohere") => "Cohere",
        Some("perplexity") => "Perplexity",
        Some(other) => other,
        None => {
            let name = pk.catalog.models.family(&m.key).map(str::trim).filter(|s| !s.is_empty()).unwrap_or(&m.name);
            let prefix = name.split_once(|c: char| c.is_ascii_digit()).map_or(name, |(s, _)| s)
                .trim_end_matches([' ', '-', '_', '.']);
            if prefix.is_empty() { name } else { prefix }
        }
    }
}

pub(crate) fn pref_key(provider: &str, label: &str) -> String {
    [provider, ":", &label.to_ascii_lowercase()].concat()
}

/// Numeric comparison keeps V3.10 above V3.9 even when the names have different prefixes.
fn version(m: &Model) -> impl Iterator<Item = u32> + '_ {
    let id = m.id().rsplit('/').next().unwrap_or(m.id());
    let digits = |c: char| c.is_ascii_digit();
    // The displayed version is more reliable than a gateway's numeric route prefix.
    let name = if m.name.contains(digits) { &m.name } else { id };
    name.trim_start_matches(|c| !digits(c)).split(|c| !digits(c) && c != '.')
        .next().unwrap_or_default().split('.').filter_map(|v| v.parse().ok())
}

pub(crate) fn highest_first(a: &Model, b: &Model) -> Ordering {
    let tier = |m: &Model| {
        let mut rank = 1;
        for word in m.id().split(|c: char| !c.is_ascii_alphanumeric()) {
            if word.eq_ignore_ascii_case("pro") { rank = 2; }
            if ["mini", "nano", "lite", "flash"].iter().any(|v| word.eq_ignore_ascii_case(v)) { return 0; }
        }
        rank
    };
    b.latest().cmp(&a.latest())
        .then_with(|| version(b).cmp(version(a)))
        .then_with(|| tier(b).cmp(&tier(a)))
        .then_with(|| crate::order::newest_first(a, b))
        .then_with(|| a.id().cmp(b.id()))
}
