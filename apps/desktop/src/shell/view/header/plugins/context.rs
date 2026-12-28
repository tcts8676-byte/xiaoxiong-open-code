//! Native context usage snapshot, ring, and panel and popover triggers.

use std::hash::{Hash, Hasher};
use std::rc::Rc;

use opencode_kit::model::{SessionInfo, Transcript};
use rune::{Align, Side, Tx};
use crate::App;
use crate::plugin_host::services::session::{UsageLookup, usage_lookup_for};
use crate::plugin_host::{Overlay, dormant, requests};

use super::{native_enabled, with_colon_key};

/// Header context meter reading: an empty session (`Zero`), a compacted session awaiting the
/// next provider reply (`Unmeasured`), or a provider-reported step (`Measured`).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum MeterReading {
    Zero,
    Unmeasured,
    Measured { total: u64, percent: Option<u32> },
}

impl MeterReading {
    fn total(self) -> Option<u64> {
        match self {
            Self::Zero => Some(0),
            Self::Unmeasured => None,
            Self::Measured { total, .. } => Some(total),
        }
    }
}

/// Usage metrics displayed in the header context ring (`indicator.tsx`).
#[derive(Clone, Copy)]
struct ContextUsage {
    reading: MeterReading,
    cost: f64,
    show_cost: bool,
}

/// Invalidate session chrome when the usage or context popover changes.
#[derive(Clone, Copy)]
pub(crate) struct ContextSnapshot {
    pub(crate) stamp: u64,
}

/// Computes [`ContextSnapshot`] without subscribing to raw `Tracked<Vec<SessionInfo>>`.
/// Unrelated background `session.usage.updated` ticks leave `stamp` invariant.
pub(crate) fn context_snapshot(s: &App, sid: &str, t: Option<&Transcript>) -> ContextSnapshot {
    let empty = |stamp| ContextSnapshot { stamp };
    if !native_enabled(s, "context") {
        return empty(0);
    }
    let Some(info) = s.session_untracked(sid).filter(|info| !info.id.is_empty()) else {
        return empty(1);
    };
    let usage = context_usage(s, info, t);
    let open = rune::Tracked::untracked(&s.plugins).overlay.popover_open("context", "usage");
    let mut h = std::hash::DefaultHasher::new();
    (3u8, info.id.as_str(), usage.reading, usage.cost.to_bits(), usage.show_cost, open).hash(&mut h);
    ContextSnapshot { stamp: h.finish() }
}

fn context_usage(s: &App, info: &SessionInfo, t: Option<&Transcript>) -> ContextUsage {
    let transcript = t.or_else(|| rune::Tracked::untracked(&s.transcripts).get(info.id.as_str()));
    let lookup = usage_lookup_for(s, info, transcript);
    let usage_model = match lookup {
        UsageLookup::Measured(a, _) => a.model.as_ref(),
        UsageLookup::Compacted | UsageLookup::Empty => None,
    };
    let usage_provider_id = usage_model.map(|m| m.provider.as_str()).filter(|v| !v.is_empty());
    let usage_model_id = usage_model.map(|m| m.id.as_str()).filter(|v| !v.is_empty());

    // Read catalog untracked; `plugins::version(s)` and `context_snapshot` carry `cat_stamp` / derived metrics.
    let catalog = s.composer_ext.pickers.catalog_untracked();
    let reading = match lookup {
        UsageLookup::Empty => MeterReading::Zero,
        UsageLookup::Compacted => MeterReading::Unmeasured,
        UsageLookup::Measured(_, k) => {
            let total = k
                .input
                .saturating_add(k.output)
                .saturating_add(k.reasoning)
                .saturating_add(k.cache_read)
                .saturating_add(k.cache_write);
            let percent = match (usage_provider_id, usage_model_id) {
                (Some(prov), Some(model)) => {
                    with_colon_key(prov, model, |key| catalog.limits.get(key).copied())
                        .filter(|&limit| limit > 0)
                        .map(|limit| {
                            ((total as f64 / limit as f64) * 100.0).round().clamp(0.0, 100.0) as u32
                        })
                }
                _ => None,
            };
            MeterReading::Measured { total, percent }
        }
    };

    // Spend anywhere in the family shows the cost, even on a free model; an unknown model too,
    // except OpenCode Go at zero spend (`indicator.tsx`).
    let session_model = info.model.as_deref().filter(|m| !m.id.is_empty());
    let (provider, model) = match session_model {
        Some(m) => (Some(m.provider.as_str()), Some(m.id.as_str())),
        None => (usage_provider_id, usage_model_id),
    };
    let cost = s.session_cost_untracked(&info.id);
    let show_cost = if cost > 0.0 {
        true
    } else if provider == Some("opencode-go") {
        false
    } else if let Some(model_id) = model.filter(|m| !m.is_empty()) {
        let prov = provider.unwrap_or("");
        catalog.models.find_first_ref(prov, model_id).is_none()
            || with_colon_key(prov, model_id, |key| catalog.paid.contains(key))
    } else {
        true
    };

    ContextUsage { reading, cost, show_cost }
}

pub(crate) fn meter(s: &App, sid: &str, transcript: Option<&Transcript>) -> (Option<u64>, Option<u32>, f64) {
    let Some(info) = s.session_untracked(sid) else { return (None, None, 0.0) };
    let usage = context_usage(s, info, transcript);
    let percent = match usage.reading {
        MeterReading::Zero => Some(0),
        MeterReading::Unmeasured => None,
        MeterReading::Measured { percent, .. } => percent,
    };
    (usage.reading.total(), percent, usage.cost)
}

/// Toggles the `context:main` side panel (waking and validating `context` before opening so a
/// failed or deferred wake never opens an empty tab, and resolving `panel_root` for subagents).
pub(crate) fn toggle_context_panel(app: &mut App, tx: &mut Tx) {
    let Some(session) = app.active_session_id().map(str::to_owned) else { return };
    let root = app.panel_root(&session).to_owned();
    let key = "context:main";
    let covered_by_new_tab = app
        .kernel
        .slots
        .get(&crate::panels::SIDE)
        .sessions
        .get(&root)
        .is_some_and(|st| {
            let pane = crate::panels::tabs::session_tab_pane(&st.tab_state.tabs, key);
            crate::panels::state::shown_new_tab(app, &root, pane, Some(key)).is_some()
        });
    if app.tab_state(&session, key) == 3 && !covered_by_new_tab {
        app.close_side_tab(key, tx);
    } else {
        if !crate::plugin_host::ensure_plugin_running(app, "context") {
            #[cfg(target_arch = "wasm32")]
            let _ = crate::plugin_host::runtime::psbc_web::queue_callback_if_loading(
                app,
                "context",
                toggle_context_panel,
            );
            return;
        }
        if crate::panels::find_panel(app, "context").is_none() {
            return;
        }
        app.show_pane_tab(tx, |app| {
            crate::panels::open_side_tab_for_session(app, &session, key, None, false, false);
        });
    }
}

/// Toggles the compact `context` `"usage"` popover, waking the `context` VM synchronously on open.
pub(crate) fn toggle_context_popover(app: &mut App, anchor: &str, tx: &mut Tx) {
    if app.plugins.overlay.popover_open("context", "usage") {
        requests::close_popover(app, tx);
        return;
    }
    if !crate::plugin_host::ensure_plugin_running(app, "context") {
        #[cfg(target_arch = "wasm32")]
        {
            let anchor_owned = anchor.to_owned();
            let _ = crate::plugin_host::runtime::psbc_web::queue_callback_if_loading(
                app,
                "context",
                move |app, tx| toggle_context_popover(app, &anchor_owned, tx),
            );
        }
        return;
    }
    dormant::note_in_use(app, "context");
    tx.instant();
    let back = tx.focused().map(str::to_owned);
    tx.focus("plugin-popover-context.usage".to_owned(), tx.focus_visible());
    app.plugins.overlay = Overlay::Popover {
        plugin: Rc::from("context"),
        id: "usage".to_owned(),
        anchor: anchor.to_owned(),
        point: None,
        offset: 0.0,
        side: Side::Top,
        align: Align::End,
        gap: 4.0,
        data: rune_psychoscript::Data::Nil,
        flyout: Box::default(),
        back,
    };
    crate::popover::motion::opening(&app.diag.knobs, tx);
    crate::plugin_host::bump_scope(crate::plugin_host::SurfaceScope::Header);
}
