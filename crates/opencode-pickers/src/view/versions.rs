//! Version selection and the current model's discrete reasoning scale.

use opencode_kit::model::{ModelRef, effort_label};
use opencode_ui::focus::FocusExt;
use opencode_ui::palette::Pal;
use opencode_ui::style::UI;
use rune::{Color, Curve, Easing, El, Spring, Tx, el, row, text};
use rune_kit::headless::Slider;

use crate::{Kind, PickerHost, Pickers, ProviderFilter, presets};

pub fn version_name(pk: &Pickers, model: &ModelRef) -> Option<String> {
    if !pk.is_model_available(model) { return None; }
    let m = presets::state::current_model_inner(pk, model)?;
    let mut name = m.name.to_string();
    if m.free() && !presets::free::has_free_word(&name) {
        super::push_label_part(&mut name, opencode_i18n::t!("model.tag.free"));
    }
    Some(name)
}

/// Resolve the provider and maker together at press time, including for a speed alias.
pub fn version_trigger<S: PickerHost>(s: &S, p: &Pal, name: &str, chevron: bool, compact: bool) -> El {
    let open = s.pickers().open() == Some(Kind::Model)
        && matches!(s.pickers().provider_filter, Some(ProviderFilter::Family { .. }));
    let short = compact.then(|| name.split_once(' ')).flatten()
        .filter(|(head, rest)| !head.contains(|c: char| c.is_ascii_digit()) && !rest.is_empty())
        .map_or(name, |(_, rest)| rest);
    let words = text(short.to_owned()).font(UI).color(p.text).shrink().min_w(0.0).truncate_fade();
    let button = crate::chrome::ghost_with(p, "model-version", words, chevron, open);
    let button = if compact { button.px(3.0) } else { button };
    super::apply_trigger_label(button, Kind::Model.choose_label(), name)
        .has_popup(rune::HasPopup::Dialog)
        .expanded(open)
        .motion(Spring::NONE)
        .preserve_focus_on_press(true)
        .help(name.to_owned())
        .help_above()
        .on_press(|s: &mut S, tx: &mut Tx| {
            let Some(m) = presets::state::current_model(s) else { return };
            let filter = ProviderFilter::Family {
                provider: m.provider().to_owned(),
                label: crate::family::label(s.pickers(), m).to_owned(),
            };
            s.open_filtered_models(filter, tx);
        })
}

const KNOB: f32 = 18.0;
const SLIDER_H: f32 = 34.0;
const GLIDE: Curve = Curve::tween(0.115, Easing::cubic(0.2, 0.8, 0.2, 1.0));

fn track(p: &Pal, count: usize, selected: Option<usize>, width: f32) -> El {
    let [low, mid, high] = if p.forced {
        [p.text; 3]
    } else if p.dark {
        [0x44c5ff, 0x9981ff, 0xff688e].map(Color::srgb)
    } else {
        [0x007ecc, 0x7041e4, 0xd62562].map(Color::srgb)
    };
    let color = |t: f32| if t <= 0.5 { low.mix(mid, t * 2.0) } else { mid.mix(high, t * 2.0 - 1.0) };
    let rtl = opencode_i18n::direction() == opencode_i18n::Direction::Rtl;
    let travel = width - SLIDER_H;
    let fraction = |i: usize| if count == 1 { 0.5 } else { i as f32 / (count - 1) as f32 };
    let x = |t: f32| SLIDER_H * 0.5 + travel * if rtl { 1.0 - t } else { t };
    let gray = if p.forced { p.muted } else { Color::srgb(if p.dark { 0x606064 } else { 0xc9c9ce }) };
    let mut face = el().size(width, SLIDER_H).radius(SLIDER_H * 0.5).focus_inset(p);
    if let Some(i) = selected {
        let angle = if rtl { -std::f32::consts::FRAC_PI_2 } else { std::f32::consts::FRAC_PI_2 };
        let gradient = [(0.0, low), (0.5, mid), (1.0, high)];
        if i + 1 == count {
            face = face.linear_gradient(angle, gradient);
        } else {
            // Center the rounded end of the fill on the thumb, including the first stop.
            let filled = SLIDER_H + travel * fraction(i);
            let rail_x = if rtl { width - filled } else { 0.0 };
            face = face.fill(gray).child(el().key("rail").absolute(rail_x, 0.0)
                .size(filled, SLIDER_H).radius(SLIDER_H * 0.5).linear_gradient(angle, gradient).inert());
        }
    } else {
        face = face.fill(gray);
    }
    let dot = (travel / count as f32 * 0.75).clamp(3.0, 10.0);
    for i in 0..count {
        let t = fraction(i);
        let fill = Color::WHITE.alpha(0.65);
        face = face.child(el().key(format!("stop-{i}")).absolute(x(t) - dot * 0.5, 17.0 - dot * 0.5)
            .size(dot, dot).radius(dot * 0.5).fill(fill).inert());
    }
    let Some(index) = selected else { return face };
    let t = fraction(index);
    let ink = color(t);
    // The hit area and all stop positions stay fixed while the halo glides to the new stop.
    let thumb = el().key("thumb").absolute(-13.0, 4.0).size(26.0, 26.0).radius(13.0)
        .offset(x(t), 0.0).offset_motion(GLIDE).fill(ink.alpha(0.21)).center().inert()
        .child(el().size(KNOB, KNOB).radius(KNOB * 0.5).fill(ink).border(2.0, Color::WHITE)
            .shadow(0.0, 5.0, ink.alpha(0.55)));
    face.child(thumb)
}

fn select_level<S: PickerHost>(s: &mut S, key: &str, next: &str) {
    let now = s.selection().model;
    if crate::normalized_variant(&now.variant) == next { return; }
    let valid = crate::model_key_eq(&now, key) && s.pickers().catalog.models.find_key(key)
        .is_some_and(|current| current.effort_levels().any(|v| v == next));
    if !valid { return; }
    s.picker_prepare_prefs();
    s.apply_selection_for(Kind::Effort, next);
}

/// None hides the picker; an empty variant shows the implicit default.
pub fn preset_effort<'a>(pk: &'a Pickers, model: &ModelRef) -> Option<&'a str> {
    let m = pk.catalog.models.find_ref(&model.provider, &model.id)?;
    m.effort_levels().next()?;
    Some(m.resolve_effort(Some(&model.variant)).unwrap_or_default())
}

pub fn effort_slider_width<S: PickerHost>(pk: &Pickers, p: &Pal, model: &ModelRef, width: f32) -> Option<El> {
    let m = pk.catalog.models.find_ref(&model.provider, &model.id)?;
    let levels = presets::effort_scale(m.effort_levels());
    if levels.is_empty() { return None; }
    // An implicit default isn't another effort level. Leave the stops unselected until picked.
    let selected = m.resolve_effort(Some(&model.variant));
    let index = levels.iter().position(|level| Some(level.as_str()) == selected);
    let value = selected.map_or_else(|| opencode_i18n::t!("common.default").to_owned(), effort_label);
    let key = m.key.clone();
    let title = opencode_i18n::t!("model.presets.effort");
    let stops = levels.iter().map(|id| effort_label(id)).collect::<Vec<_>>().join(" · ");
    let width = width.max(SLIDER_H);
    let face = track(p, levels.len(), index, width);
    let control = if levels.len() == 1 {
        face.key("model-effort-slider").role("button").checked(index.is_some())
            .label(format!("{title}: {}", effort_label(&levels[0])))
            .on_press(move |s: &mut S| select_level(s, &key, &levels[0]))
    } else {
        Slider::new("model-effort-slider", index.unwrap_or_default() as f32)
            .label(title).value_text(value.clone()).mixed(index.is_none())
            .range(0.0..=(levels.len() - 1) as f32).knob_size(SLIDER_H).step(1.0)
            .on_change_tx(move |s: &mut S, at, _, tx| {
                if let Some(next) = levels.get(at.round() as usize) {
                    select_level(s, &key, next);
                    tx.instant();
                }
            }).content(face).build()
    };
    let help = format!("{title}: {value}\n{stops}");
    Some(row().key("model-effort-control").h(SLIDER_H).help(help).help_above().child(control))
}
