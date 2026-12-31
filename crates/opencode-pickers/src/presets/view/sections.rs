//! Viewport layout for preset rows, group headings, and search notices.

use opencode_ui::palette::Pal;
use opencode_ui::popover as pop;
use opencode_ui::virtual_key::with_u64_key;
use rune::{El, Transition, Tx, col, el, icon, row, text};

use super::rows::{PresetRowData, memo_preset_row};
use super::{HEADING, ROW_TEXT, SMALL, heading_key, speed_icon};
use crate::presets::reorder::{EDGE, FIRST_HEADING_H, Placement, ROW_H as PRESET_ROW_H};
use crate::presets::state::{Entry, Heading, Row, RowKind, row_offer};
use crate::presets::{PRESET_SLOTS, Preset, STAR, same_preset, speed_name, speed_query};
use crate::{PickerHost, Pickers};

const PRESET_BANNER_EST_H: f32 = 34.0;

fn heading_height(index: usize) -> f32 {
    if index == 0 { FIRST_HEADING_H } else { 34.0 }
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
fn list_section_inner(
    p: &Pal,
    pk: &Pickers,
    query: &str,
    entry_list: &[Entry<'_>],
    active: Option<&Row<'_>>,
    current: Option<&Preset>,
    max_h: f32,
    toggle: &dyn Fn(El, String) -> El,
    render_row: &dyn Fn(PresetRowData<'_>) -> El,
) -> El {
    let (_, speed_rest) = speed_query(query);
    let highlight_q = if speed_rest.is_empty() {
        query
    } else {
        speed_rest.as_str()
    };
    let mut body = col()
        .key("model-presets-list")
        .role("listbox")
        .label_static(opencode_i18n::t!("model.presets.label"))
        .w_full()
        .py(4.0)
        .px(7.0);

    let windowed = if entry_list.is_empty() {
        body = body.child(
            row()
                .key("model-presets-empty")
                .w_full()
                .px(10.0)
                .py(7.0)
                .child(
                    text(opencode_i18n::t!("dialog.model.empty"))
                        .font(ROW_TEXT)
                        .color(p.faint),
                ),
        );
        false
    } else {
        let mut total_h = 8.0_f32;
        for (idx, entry) in entry_list.iter().enumerate() {
            total_h += match entry {
                Entry::Section { rows, .. } => heading_height(idx) + rows.len() as f32 * PRESET_ROW_H,
                Entry::Found { .. } | Entry::Offered { .. } => PRESET_BANNER_EST_H,
            };
        }
        let window = pop::ViewportWindow::read_if_overflow(
            "model-presets-scroll",
            "model-presets-list",
            total_h,
            max_h,
        );
        let mut y = 4.0_f32;
        let flush_gap = |body: El, skipped: &mut Option<(usize, usize)>| -> El {
            if let Some((first, count)) = skipped.take() {
                body.child(
                    with_u64_key("preset-gap-", first as u64, |k| el().key(k))
                        .w_full()
                        .h(count as f32 * PRESET_ROW_H)
                        .transition(Transition::none()),
                )
            } else {
                body
            }
        };
        let total_rows: usize = entry_list
            .iter()
            .map(|e| match e {
                Entry::Section { rows, .. } => rows.len(),
                Entry::Found { .. } | Entry::Offered { .. } => 0,
            })
            .sum();
        let mut slot = 0;
        for (index, section) in entry_list.iter().enumerate() {
            match section {
                Entry::Section { heading, label, rows } => {
                    let h = heading_height(index);
                    // The section bounds push the pinned heading out as the next one arrives.
                    // Keep the scroll anchor on the section's unpinned origin when starring.
                    let id = heading_key(*heading);
                    let mut header = row()
                            .key("heading")
                            .sticky_top(0.0)
                            .fill(p.layer1)
                            .w_full()
                            .h(h)
                            .px(8.0);
                    if query.is_empty() {
                        let open = pk.preset_menu.disclosure.shows(&id);
                        let focused = pk.preset_menu.active == id || (pk.preset_menu.active.is_empty() && active.is_none() && index == 0);
                        let arrow = opencode_ui::style::turn_icon(
                            icon(&rune_theme_opencode::icons::CHEVRON_DOWN, 14.0).color(p.icon_muted),
                            if open { 0.0 } else { -std::f32::consts::FRAC_PI_2 },
                        );
                        header = header.key(format!("model-presets-row-{id}"))
                            .role("button").label(label.clone()).expanded(open).center_y().gap(7.0)
                            .radius(5.0).hover(p.hover).preserve_focus_on_press(true)
                            .child(arrow.mirror_in_rtl().a11y_hidden());
                        if focused { header = header.fill(p.pressed); }
                        header = toggle(header, id.clone());
                    } else {
                        header = header.pb(7.0).items_end();
                    }
                    let title = text(label.clone()).font(if query.is_empty() { ROW_TEXT } else { HEADING })
                        .color(if query.is_empty() { p.text } else { p.muted })
                        .help_when_truncated(label).help_above().truncate_fade().shrink().min_w(0.0);
                    let mut group = col().key(id).role("group").label(label.clone()).w_full().child(header.child(title));
                    y += h;
                    let mut skipped = None;
                    for (idx, r) in rows.iter().enumerate() {
                        slot += 1;
                        let is_active = active.is_some_and(|a| a.id == r.id);
                        let is_cur = if r.is_catalog_row() {
                            current.is_some_and(|c| c.provider_id == r.model.provider()
                                && pk.catalog.models.find_ref(&c.provider_id, &c.model_id).is_some_and(|m|
                                    crate::family::label(pk, m).eq_ignore_ascii_case(crate::family::label(pk, r.model))))
                        } else { same_preset(Some(&r.preset), current) };
                        let drag = match (heading, r.kind) {
                            (Heading::Favorites, RowKind::Preset(i)) if rows.len() > 1 => {
                                Some((i, pk.preset_menu.drag.placement(i)))
                            }
                            _ => None,
                        };
                        // Keep the pressed slot mounted while edge scrolling past it.
                        if is_active
                            || is_cur
                            || matches!(drag, Some((_, Placement::Lifted(_))))
                            || window.is_none_or(|w| w.contains(y, PRESET_ROW_H))
                        {
                            group = flush_gap(group, &mut skipped);
                            let offered = if r.preset.speed.is_some() {
                                pk.speeds_for(&r.model.key)
                            } else {
                                Vec::new()
                            };
                            let offer = row_offer(pk, r.model, r.preset.speed.as_deref());
                            group = group.child(render_row(PresetRowData {
                                r,
                                provider: (!heading.names_provider()).then(|| super::provider_name(pk, r.model)),
                                number: (slot <= PRESET_SLOTS).then_some(slot),
                                is_active,
                                is_cur,
                                highlight_q,
                                drag,
                                offered: &offered,
                                offer: offer.as_ref(),
                                pos: slot,
                                total: total_rows,
                            }));
                        } else {
                            match &mut skipped {
                                Some((_, count)) => *count += 1,
                                None => skipped = Some((idx, 1)),
                            }
                        }
                        y += PRESET_ROW_H;
                    }
                    body = body.child(flush_gap(group, &mut skipped));
                }
                Entry::Found { speed, count } => {
                    let bolts = match speed.as_str() {
                        "flex" | "standby" => 0,
                        "ultrafast" => 2,
                        _ => 1,
                    };
                    let sp_name = speed_name(Some(speed));
                    let msg = if *count > 0 {
                        opencode_i18n::plural!(
                            "model.presets.speeds.found",
                            *count,
                            speed = sp_name
                        )
                    } else {
                        opencode_i18n::t!("model.presets.speeds.none", speed = sp_name)
                    };
                    body = body.child(note_banner(
                        p,
                        "model-presets-found",
                        speed_icon(p, bolts),
                        msg,
                    ));
                    y += PRESET_BANNER_EST_H;
                }
                Entry::Offered { free, count } => {
                    let msg = if *count > 0 {
                        if *free {
                            opencode_i18n::plural!("model.presets.offers.free", *count)
                        } else {
                            opencode_i18n::plural!("model.presets.offers.any", *count)
                        }
                    } else {
                        opencode_i18n::t!("model.presets.offers.none").to_owned()
                    };
                    body = body.child(note_banner(
                        p,
                        "model-presets-offered",
                        icon(&STAR, 16.0).color(p.icon_muted),
                        msg,
                    ));
                    y += PRESET_BANNER_EST_H;
                }
            }
        }
        window.is_some()
    };

    let mut viewport = col().w_full().max_h(max_h).shrink().min_h(0.0);
    if windowed {
        // Opt out of GPU pose-only scroll so `window_layout_with` wakes on band crossings.
        viewport = viewport.on_scroll_offset(|_| {});
    }
    let viewport = viewport.scroll_drag_auto_scroll(
        rune::DragAutoScroll::new(EDGE, 360.0)
            .on_pointer_drag(pk.preset_menu.drag.can_scroll()),
    );
    opencode_ui::scroller::scroller("model-presets-scroll").hidden(viewport, body)
}

pub(super) fn list_section<S: PickerHost>(
    s: &S,
    p: &Pal,
    query: &str,
    entry_list: &[Entry<'_>],
    active: Option<&Row<'_>>,
    current: Option<&Preset>,
    max_h: f32,
) -> El {
    let pk = s.pickers();
    let numbers = s.picker_number_hints() && !pk.preset_menu.drag.engaged();
    let list = list_section_inner(
        p,
        pk,
        query,
        entry_list,
        active,
        current,
        max_h,
        &|header, id| header.on_press(move |s: &mut S, tx: &mut Tx| {
            crate::presets::actions::ops::toggle_section(s, &id, tx);
        }),
        &|mut data| {
            if !numbers {
                data.number = None;
            }
            memo_preset_row::<S>(p, pk, data)
        },
    );
    list.on_wheel(|s: &mut S, _, tx: &mut Tx| {
        crate::presets::details::wheeled(s, tx);
        false
    })
}

fn note_banner(p: &Pal, key: &'static str, glyph: El, msg: String) -> El {
    row()
        .key(key)
        .w_full()
        .min_h(30.0)
        .mb(4.0)
        .px(10.0)
        .py(6.0)
        .gap(8.0)
        .center_y()
        .radius(5.0)
        .fill(p.hover)
        .child(glyph)
        .child(
            text(msg)
                .font(SMALL)
                .color(p.muted)
                .wrap()
                .grow(1.0)
                .min_w(0.0),
        )
}
