//! The model button's provider glyph (⌘⇧K › Composer chrome › Provider icon): bare, or in a
//! 20 pt whisper squircle box. A provider without a glyph shows its initial.

use opencode_ui::palette::Pal;
use rune::{Color, El, TextStyle, el, icon, text};

/// Match the model before the provider: a gateway can serve many unrelated families.
pub fn family(model: &str) -> Option<&'static str> {
    let id = model.to_ascii_lowercase();
    if id.contains("doubao") || id.contains("豆包") { return Some("doubao"); }
    if id.contains("千问") { return Some("alibaba"); }
    if id.contains("智谱") { return Some("zhipuai"); }
    if id.contains("gemma") { return Some("gemma"); }
    opencode_ui::provider_mark::downstream_maker(model)
}

// 48 px RGBA8 versions of @lobehub/icons-static-png 2.13.0 (assets/brands/LICENSE).
pub fn brand(p: &Pal, provider: &str, model: &str, size: f32) -> Option<El> {
    if p.forced { return None; }
    macro_rules! logo {
        ($name:literal) => {{
            thread_local! {
                static PIXELS: rune::Pixels = rune::Pixels::from_rgba(48,48,
                    include_bytes!(concat!("../assets/brands/", $name, ".rgba")).to_vec());
            }
            PIXELS.with(|px| el().size(size, size).pixels(px))
        }};
    }
    let maker = family(model).unwrap_or(provider);
    Some(match maker {
        "anthropic" | "claude-agent" | "claude" => logo!("claude"),
        "google" if model.is_empty() => logo!("google"),
        "google" | "gemini" => logo!("gemini"),
        "gemma" => logo!("gemma"),
        "openai" if p.dark => logo!("openai-dark"),
        "openai" => logo!("openai"),
        "deepseek" => logo!("deepseek"),
        "doubao" => logo!("doubao"),
        "moonshotai" | "kimi" if p.dark => logo!("kimi-dark"),
        "moonshotai" | "kimi" => logo!("kimi"),
        "alibaba" | "qwen" => logo!("qwen"),
        "zhipuai" | "zai" | "zhipu" => logo!("zhipu"),
        "xai" | "grok" if p.dark => logo!("grok-dark"),
        "xai" | "grok" => logo!("grok"),
        "minimax" => logo!("minimax"),
        "mistral" => logo!("mistral"),
        "meta" => logo!("meta"),
        "nvidia" => logo!("nvidia"),
        "stepfun" => logo!("stepfun"),
        "tencent" => logo!("hunyuan"),
        "github-copilot" => logo!("copilot"),
        "cohere" => logo!("cohere"),
        "azure" => logo!("azure"),
        _ => return None,
    })
}

/// The box: 20 pt, a quarter of that for its corners (`project-icon` `RADIUS`), the glyph 13.
pub const BOX: f32 = 20.0;
const RADIUS: f32 = BOX * 0.25;
const GLYPH: f32 = 13.0;
/// A bare glyph's size, as the provider marks elsewhere.
pub const BARE: f32 = 16.0;
/// The initial standing in for a missing glyph.
const INITIAL: TextStyle = TextStyle::new(11.0, 600.0).lh(14.0);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look {
    /// No glyph (today).
    None,
    /// The glyph alone.
    Bare,
    Whisper,
}

impl Look {
    /// The Provider icon knob's choice.
    pub fn from_knob(v: f32) -> Self {
        match v.round() as u8 {
            1 => Look::Bare,
            2 => Look::Whisper,
            _ => Look::None,
        }
    }

    pub fn boxed(self) -> bool {
        !matches!(self, Look::None | Look::Bare)
    }
}

fn w(a: f32) -> Color {
    Color::WHITE.alpha(a)
}

fn b(a: f32) -> Color {
    Color::BLACK.alpha(a)
}

/// K2's letter ink (`keycap.rs` `letter_ink`): white 80% dark, black 66% light.
fn tile_ink(p: &Pal) -> Color {
    if p.dark { w(0.80) } else { b(0.66) }
}

/// The provider's own glyph: by the model's vendor prefix or downstream maker, the provider's id,
/// or its id less `console-` (`provider_mark::icon_for`).
fn named(provider: &str, model: &str) -> Option<&'static rune::Icon> {
    opencode_ui::provider_mark::icon_for(provider, None, Some(model))
}

/// Whether [`glyph`] draws anything for `look`: a box always does, a bare look only with a glyph.
pub fn shows(look: Look, provider: &str, model: &str) -> bool {
    match look {
        Look::None => false,
        Look::Bare => named(provider, model).is_some() || family(model) == Some("doubao"),
        Look::Whisper => true,
    }
}

/// The glyph in `look` for `provider`'s `model`, or nothing for [`Look::None`] and a bare look
/// without a glyph. `name` gives a boxed look without a glyph its initial.
pub fn glyph(p: &Pal, look: Look, provider: &str, model: &str, name: &str) -> Option<El> {
    let found = named(provider, model);
    let mark = |c: Color, size: f32| -> El {
        if let Some(logo) = brand(p, provider, model, size) { return logo; }
        match found {
            Some(i) => icon(i, size).color(c),
            None => {
                let initial = name.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().to_string()).unwrap_or_default();
                text(initial).font(INITIAL).color(c)
            }
        }
    };
    Some(match look {
        Look::None => return None,
        Look::Bare => return brand(p, provider, model, BARE).or_else(|| found.map(|i| icon(i, BARE).color(p.icon_muted))).map(|e| e.key("provider-glyph")),
        Look::Whisper => el().key("provider-box").size(BOX, BOX).radius(RADIUS).center().fill(if p.dark { w(0.07) } else { b(0.045) }).child(mark(tile_ink(p), GLYPH)),
    })
}
