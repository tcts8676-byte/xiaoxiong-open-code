//! Browse providers and pick a maker. Search and the two shortcut sections keep concrete rows.

use std::collections::HashSet;

use super::actions::ops;
use super::state::{
    Entry, Heading, Row, RowKind, ValidPreset, model_row, model_row_with_prefix,
};
use super::{Preset, same_preset};
use crate::{Model, PickerHost, Pickers, family};
use rustc_hash::FxHashMap;

#[derive(Clone, Debug, Default)]
pub(super) enum Disclosure {
    #[default]
    Shut,
    Open(String),
}

impl Disclosure {
    pub(super) fn shows(&self, key: &str) -> bool {
        matches!(self, Self::Open(id) if id == key)
    }

    pub(super) fn step(&mut self, key: &str) {
        *self = if self.shows(key) { Self::Shut } else { Self::Open(key.to_owned()) };
    }
}

fn providers<'a>(pk: &'a Pickers, agent: &str) -> Vec<Entry<'a>> {
    let mut groups: FxHashMap<&str, &Model> = FxHashMap::default();
    for m in pk.catalog.models.iter().filter(|m| !m.is_speed() && pk.prefs.visibility(&m.key) != Some(false)) {
        groups.entry(m.provider()).or_insert(m);
    }
    let mut providers: Vec<_> = groups.into_values().collect();
    providers.sort_unstable_by(|a, b| crate::host::cmp_provider_rank(a, b).then_with(|| a.provider().cmp(b.provider())));
    providers.into_iter().map(|m| {
        let heading = Heading::Account(m.provider());
        let label = if m.group.is_empty() { m.provider() } else { &m.group };
        let rows = if pk.preset_menu.disclosure.shows(&super::view::heading_key(heading)) {
            families(pk, agent, m.provider())
        } else { Vec::new() };
        Entry::Section { heading, label: label.to_owned(), rows }
    }).collect()
}

fn families<'a>(pk: &'a Pickers, agent: &str, provider: &str) -> Vec<Row<'a>> {
    let mut best: FxHashMap<String, &Model> = FxHashMap::default();
    for m in pk.catalog.models.iter().filter(|m| m.provider() == provider && !m.is_speed() && pk.prefs.visibility(&m.key) != Some(false)) {
        let group = family::pref_key(provider, family::label(pk, m));
        let saved = pk.prefs.family_model(&group);
        let chosen = best.entry(group).or_insert(m);
        if saved == Some(m.key.as_ref()) || (saved != Some(chosen.key.as_ref()) && family::highest_first(m, chosen).is_lt()) {
            *chosen = m;
        }
    }
    let mut models: Vec<_> = best.into_values().collect();
    models.sort_unstable_by(|a, b| {
        let name = |m| family::label(pk, m);
        (name(a) != "OpenAI", name(a)).cmp(&(name(b) != "OpenAI", name(b)))
    });
    models.into_iter().map(|m| {
        model_row_with_prefix(pk, agent, m, pk.prefs.speed(&m.key).map(str::to_owned), CATALOG)
    }).collect()
}

/// Distinguish a family row from direct model choices in search, Favorites and Recent.
pub const CATALOG: &str = "all:";

/// Recent rows: few enough that the first account's models show under them without scrolling.
const RECENT_ROWS: usize = 3;

#[inline(never)]
fn recent_at_open_ops(s: &dyn ops::PresetOps) -> Vec<String> {
    let pk = s.pickers();
    let favorites = ops::valid_presets(s);
    let now = ops::current_preset(s);
    let starred: HashSet<&str> = favorites.iter().map(|f| f.model.key.as_ref()).collect();
    let mut out: Vec<String> = Vec::with_capacity(RECENT_ROWS);
    if let Some(now) = &now
        && !favorites.iter().any(|f| same_preset(Some(&f.preset), Some(now)))
    {
        out.push(now.key());
    }
    for key in &pk.prefs.recent {
        if out.len() >= RECENT_ROWS {
            break;
        }
        let key = pk.standard_key(key);
        let listed = pk.catalog.models.find_key(&key).is_some_and(|m| !m.is_speed() && pk.visible(m));
        if listed && !starred.contains(key.as_str()) && !out.contains(&key) {
            out.push(key);
        }
    }
    out
}

/// The models Recent lists, as the menu opens: the model in use when no favorite is it, then the
/// models used last that are not starred.
#[inline]
pub fn recent_at_open<S: PickerHost>(s: &S) -> Vec<String> {
    recent_at_open_ops(s)
}

/// With nothing typed, every section starts folded, including the shortcut sections.
pub(super) fn entries<'a>(
    pk: &'a Pickers,
    agent: &str,
    now: Option<Preset>,
    valid: &[ValidPreset<'a>],
) -> Vec<Entry<'a>> {
    let favorites: Vec<Row<'a>> = valid
        .iter()
        .map(|entry| Row {
            kind: RowKind::Preset(entry.index),
            id: format!("preset:{}", entry.index),
            preset: entry.preset.clone(),
            model: entry.model,
        })
        .collect();
    let in_favorites = now.as_ref().is_some_and(|now| favorites.iter().any(|f| same_preset(Some(&f.preset), Some(now))));

    let mut recent: Vec<Row<'a>> = Vec::new();
    for key in &pk.preset_menu.recent {
        let Some(model) = pk.catalog.models.find_key(key).filter(|m| !m.is_speed()) else { continue };
        let in_use = now.as_ref().is_some_and(|now| now.key() == *key);
        // Starred since the menu opened, it has moved up to Favorites. The model in use stays
        // while no favorite is it at this effort and speed, as Desktop keeps a row for it.
        if favorites.iter().any(|f| f.model.key == model.key) && !(in_use && !in_favorites) {
            continue;
        }
        let mut row = model_row(pk, agent, model, pk.prefs.speed(key).map(str::to_owned));
        if in_use
            && !pk.preset_menu.tweak.contains_key(&row.id)
            && let Some(now) = &now
        {
            row.preset = now.clone();
        }
        recent.push(row);
    }

    let mut out = providers(pk, agent);
    let shown = |h| pk.preset_menu.disclosure.shows(&super::view::heading_key(h));
    if !favorites.is_empty() {
        out.push(Entry::Section {
            heading: Heading::Favorites,
            label: opencode_i18n::t!("model.presets.view.presets").to_owned(),
            rows: if shown(Heading::Favorites) { favorites } else { Vec::new() },
        });
    }
    if !recent.is_empty() {
        out.push(Entry::Section {
            heading: Heading::Recent,
            label: opencode_i18n::t!("dialog.model.recent").to_owned(),
            rows: if shown(Heading::Recent) { recent } else { Vec::new() },
        });
    }

    out
}
