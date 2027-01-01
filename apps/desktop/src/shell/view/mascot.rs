//! The active composer owns its portrait. Never use the last responder to choose it.
use super::header::plugins::context;
use crate::{App, palette::Pal};
use opencode_kit::model::{Message, Part, Transcript};
use rune::{
    Color, El, LineCap, Path, Pixels, Shape, StrokeStyle, SurfaceFit, TextStyle, Tracked, canvas,
    el, row, text,
};

const FULL_SPEED: f32 = 100.0;
const METER_SIZE: f32 = 144.0;
const PORTRAIT_SIZE: f32 = 101.0;
const OFFSET: f32 = METER_SIZE + 8.0;

fn portrait(model: &str) -> (&'static str, Pixels) {
    macro_rules! asset {
        ($id:literal) => {{
            thread_local! {
                static PIC: Pixels = {
                    let data = include_bytes!(concat!("../../../assets/mascots/", $id, ".png"));
                    let png = rune_codecs::png::decode_rgba8(data, Default::default()).expect("bundled mascot PNG");
                    Pixels::from_rgba(png.info.width, png.info.height, png.pixels)
                };
            }
            ($id, PIC.with(Clone::clone))
        }};
    }
    match opencode_pickers::provider_box::family(model) {
        Some("anthropic") => asset!("claude"),
        Some("openai") => asset!("gpt"),
        Some("deepseek") => asset!("deepseek"),
        Some("google") => asset!("gemini"),
        Some("alibaba") => asset!("qwen"),
        Some("moonshotai") => asset!("kimi"),
        Some("zhipuai") => asset!("glm"),
        Some("xai") => asset!("grok"),
        Some("doubao") => asset!("doubao"),
        _ => asset!("default"),
    }
}

fn speed(t: Option<&Transcript>, model: &str) -> (f32, bool) {
    let Some(Message::Assistant(a)) = t.and_then(|t| t.messages.last()) else {
        return (0., false);
    };
    if a.has_error()
        || a.model
            .as_ref()
            .is_some_and(|m| !model.is_empty() && m.id != model)
    {
        return (0., false);
    }
    let start = a.first_token.get().unwrap_or(a.created);
    let end = a.streamed.get().or(a.completed.get());
    let elapsed = end
        .unwrap_or_else(|| crate::wall_ms() as i64)
        .saturating_sub(start);
    if start <= 0 || elapsed <= 0 || (end.is_none() && elapsed < 100) {
        return (0., false);
    }
    let exact = a
        .tokens()
        .map(|k| k.output.saturating_add(k.reasoning))
        .unwrap_or(0);
    if exact > 0 {
        return (exact as f32 * 1000. / elapsed as f32, false);
    }
    // Streaming parts expose their UTF-8 byte count without unpacking historical prose.
    let bytes: usize = a
        .parts
        .iter()
        .map(|part| match part {
            Part::Text { text } => text.len(),
            Part::Reasoning { text, .. } => text.len(),
            Part::Tool(_) => 0,
        })
        .sum();
    (bytes as f32 * 250. / elapsed as f32, bytes != 0)
}

fn meter_rings(speed: f32, percent: Option<u32>, green: Color, blue: Color) -> El {
    let pen = StrokeStyle::new().with_cap(LineCap::Round);
    // Leave the bottom quadrant clear so the speed label never hides low usage.
    let start = 135f32.to_radians();
    let mut shape = Shape::new().view_box(80., 80.);
    for (radius, fraction, ink) in [
        (38., percent.unwrap_or_default() as f32 / 100., blue),
        (32., speed / FULL_SPEED, green),
    ] {
        for (portion, color) in [(1., ink.alpha(1. / 3.)), (fraction.min(1.), ink)] {
            if portion > 0. {
                let path = Path::arc([40., 40.], radius, start, start + 270f32.to_radians() * portion);
                shape = shape.stroke_path_styled(&path, 3., &pen, color);
            }
        }
    }
    canvas(shape).size(METER_SIZE, METER_SIZE).absolute(0., 0.)
}

/// Keep the card in its original layout. A zero-height sibling marks its bottom edge,
/// including when the editor grows or attachments change the card height.
pub(super) fn with_meter(s: &App, p: &Pal, sid: Option<&str>, dock: El, body: El, width: f32) -> El {
    let panel = if sid.is_some() { "composer-dock" } else { "draft" };
    let fits = rune::memo::layout_with(panel, move |r| r[2] >= width + 2. * OFFSET).unwrap_or(false);
    let slot = row().key("model-meter").w_full().max_w(width);
    let gauge = dashboard(s, p, sid);
    if fits {
        dock.child(body).child(slot.h(0.).child(gauge.pin(None, None, Some(-OFFSET), Some(0.))))
    } else {
        // The plugin uses the space above the card when there is no right gutter.
        dock.child(slot.justify_end().mb(8.).child(gauge)).child(body)
    }
}

fn dashboard(s: &App, p: &Pal, sid: Option<&str>) -> El {
    let compact = s.narrow();
    let transcript = sid.and_then(|id| Tracked::untracked(&s.transcripts).get(id));
    let (total, percent, cost) =
        sid.map(|id| context::meter(s, id, transcript))
            .unwrap_or((Some(0), Some(0), 0.));
    let ((name, image), (rate, estimate), brand) = s.with_selection(|_, _, id, _| {
        (portrait(id), speed(transcript, id), opencode_pickers::provider_box::brand(p, "", id, 16.0))
    });
    let green = Color::srgb(if p.dark { 0x46de99 } else { 0x008351 });
    let blue = Color::srgb(if p.dark { 0x64b4ff } else { 0x176bd5 });
    let prefix = if estimate { "≈" } else { "" };
    let value = if rate > 0.0 && rate < FULL_SPEED {
        format!("{prefix}{rate:.1} tok/s")
    } else {
        format!("{prefix}{rate:.0} tok/s")
    };
    let pct = percent.map_or_else(|| "—".into(), |v| format!("{v}%"));
    let tokens = total.map_or_else(|| "—".into(), |v| v.to_string());
    let tip = format!(
        "输出 {value}（满刻度 100 tok/s） · 上下文 {pct} / {tokens} tokens · ${cost:.2}"
    );
    let speed = row().gap(4.).px(6.).py(2.).radius(9.).center_y()
        .fill(Color::srgb(if p.dark { 0x171b19 } else { 0xf3fbf6 }))
        .children(brand)
        .child(text(value).font(TextStyle::new(13., 400.).lh(18.)).color(green));
    let inset = (METER_SIZE - PORTRAIT_SIZE) / 2.;
    let mut gauge = el()
        .key("model-mascot")
        .size(METER_SIZE, METER_SIZE)
        .radius(METER_SIZE / 2.)
        .label(tip.clone())
        .help(tip)
        .help_above()
        .child(
            el().key(format!("mascot-{name}"))
                .size(PORTRAIT_SIZE, PORTRAIT_SIZE)
                .absolute(inset, inset)
                .clip_rounded(PORTRAIT_SIZE / 2.)
                .pixels_fit(&image, SurfaceFit::Fit),
        )
        .child(meter_rings(rate, percent, green, blue))
        .child(row().pin(Some(0.), None, Some(0.), Some(0.)).center().child(speed));
    if sid.is_some() {
        gauge = gauge.role("button").hover(p.hover).press(p.pressed);
        gauge = if compact {
            gauge.on_press(|s: &mut App, tx: &mut rune::Tx| {
                context::toggle_context_popover(s, "model-mascot", tx)
            })
        } else {
            gauge.on_press(context::toggle_context_panel)
        };
    }
    gauge
}
