//! The active composer owns its portrait. Never use the last responder to choose it.
use super::header::plugins::context;
use crate::{App, palette::Pal};
use opencode_kit::model::{Message, Part, Transcript};
use rune::{
    Color, El, LineCap, Path, Pixels, Shape, StrokeStyle, SurfaceFit, TextStyle, Tracked, canvas,
    el, row, text,
};

const FULL_SPEED: f32 = 100.0;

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

fn arcs(size: f32, speed: f32, usage: u32, green: Color, blue: Color) -> El {
    let center = [size / 2.; 2];
    let pen = StrokeStyle::new().with_cap(LineCap::Round);
    let start = 110f32.to_radians();
    let mut shape = Shape::new().view_box(size, size);
    for (radius, fraction, ink) in [
        (size / 2. - 3., usage as f32 / 100., blue),
        (size / 2. - 9., speed / FULL_SPEED, green),
    ] {
        for (portion, color) in [(1., ink.alpha(0.29)), (fraction.min(1.), ink)] {
            if portion > 0. {
                let path = Path::arc(center, radius, start, start + 320f32.to_radians() * portion);
                shape = shape.stroke_path_styled(&path, 3., &pen, color);
            }
        }
    }
    canvas(shape).size(size, size).absolute(0., 0.)
}

pub(super) fn beside(s: &App, p: &Pal, body: El, sid: Option<&str>, max_width: f32) -> El {
    let compact = s.narrow();
    let size = if compact { 62. } else { 92. };
    let transcript = sid.and_then(|id| Tracked::untracked(&s.transcripts).get(id));
    let (total, percent, cost) =
        sid.map(|id| context::meter(s, id, transcript))
            .unwrap_or((Some(0), Some(0), 0.));
    let ((name, image), (rate, estimate)) =
        s.with_selection(|_, _, id, _| (portrait(id), speed(transcript, id)));
    let green = Color::srgb(if p.dark { 0x46de99 } else { 0x008351 });
    let blue = Color::srgb(if p.dark { 0x5fabff } else { 0x176bd5 });
    let value = format!("{}{:.0}", if estimate { "≈" } else { "" }, rate);
    let pct = percent.map_or_else(|| "—".into(), |v| format!("{v}%"));
    let tokens = total.map_or_else(|| "—".into(), |v| v.to_string());
    let tip = format!(
        "输出 {value} tok/s（内圈满刻度 100） · 上下文 {pct} / {tokens} tokens · ${cost:.2}"
    );
    let portrait_size = size - 25.;
    let mut gauge = el()
        .key("model-mascot")
        .size(size, size)
        .radius(size / 2.)
        .fill(p.bg_base)
        .label(tip.clone())
        .help(tip)
        .help_above()
        .child(
            el().key(format!("mascot-{name}"))
                .size(portrait_size, portrait_size)
                .absolute(12.5, 12.5)
                .clip_rounded(portrait_size / 2.)
                .pixels_fit(&image, SurfaceFit::Fit),
        )
        .child(arcs(size, rate.round(), percent.unwrap_or(0), green, blue));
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
    let font = TextStyle::new(if compact { 9. } else { 10.5 }, 600.).lh(12.);
    let label = row()
        .center()
        .gap(5.)
        .child(text(value).font(font).color(green))
        .child(text(pct).font(font).color(blue));
    let badge = rune::col()
        .key("model-meter")
        .w(size)
        .items_center()
        .child(gauge)
        .child(label);
    row()
        .key("composer-with-mascot")
        .w_full()
        .max_w(max_width + size + 10.)
        .items_end()
        .gap(10.)
        .child(el().grow(1.).shrink().min_w(0.).child(body))
        .child(badge)
}
