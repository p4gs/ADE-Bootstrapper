//! The providers of one capability: a filter over the rows, and the rows themselves.

use crate::app::Model;
use crate::icons::icon;
use crate::theme::{self, Palette};
use crate::ui::{fixed, hairline, line, para, pressable, tone_pair};
use ade_core::gui::views::{ProviderFilter, ProviderListModel, ProviderRow, ProviderState, Tag};
use rune::{col, row, text, El, ScrollSpec};
use rune_kit_core::{Kit, SegmentedControl, SegmentedLook};

const TILE: f32 = 28.0;

pub fn provider_list(p: &Palette, k: &Kit, model: &ProviderListModel) -> El {
    let rows = if model.rows.is_empty() {
        col().w_full().pt(theme::S24).items_center().child(fixed(
            empty_text(model.filter),
            theme::regular(theme::SIZE_BODY),
            p.muted,
        ))
    } else {
        col()
            .w_full()
            .role("list")
            .label(&model.title)
            .children(model.rows.iter().flat_map(|r| {
                [
                    provider_row(p, r),
                    hairline(p).ml(theme::S12 + TILE + theme::S12),
                ]
            }))
    };
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(para(
            &model.subtitle,
            theme::regular(theme::SIZE_CAPTION),
            p.muted,
        ))
        .child(filter(p, k, model).mt(theme::S8).mb(theme::S12))
        .child(hairline(p))
        .child(
            col()
                .key(format!("provider-list-{}", model.title))
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(rows),
        )
}

fn empty_text(filter: ProviderFilter) -> &'static str {
    match filter {
        ProviderFilter::All => "No providers in this capability.",
        ProviderFilter::NeedsAttention => "Nothing needs attention here.",
        ProviderFilter::Installed => "Nothing installed yet.",
    }
}

fn filter(p: &Palette, k: &Kit, model: &ProviderListModel) -> El {
    let labels: Vec<String> = ProviderFilter::ALL
        .iter()
        .zip(model.counts)
        .map(|(f, n)| format!("{} {n}", f.label()))
        .collect();
    let active = ProviderFilter::ALL.iter().position(|f| *f == model.filter);
    let mut control = SegmentedControl::new(&labels, active)
        .key("provider-filter")
        .label("Filter providers")
        .fit();
    for (index, f) in ProviderFilter::ALL.iter().enumerate() {
        control = control.segment_key(index, format!("Filter {}", f.label()));
    }
    let look = SegmentedLook {
        track_fill: p.widget,
        track_border_width: 0.0,
        indicator_fill: p.bg,
        indicator_border_color: p.line,
        indicator_border_width: 1.0,
        ..SegmentedLook::kit(k)
    };
    control
        .look(look)
        .on_pick(|m: &mut Model, index, _| m.local.filter = ProviderFilter::ALL[index])
        .build(k)
        .self_start()
        .max_w_full()
}

/// A rounded square tinted by the provider's state, its icon in the state's ink.
pub fn state_tile(p: &Palette, state: ProviderState, side: f32) -> El {
    let (fill, ink) = tone_pair(p, state.tone());
    row()
        .size(side, side)
        .radius(side * 0.25)
        .items_center()
        .justify_center()
        .fill(fill)
        .child(icon(state.icon(), (side * 0.54).round(), ink))
}

fn provider_row(p: &Palette, r: &ProviderRow) -> El {
    // Wrapping inside a clipped single line: a crowded row drops whole tags, never the name.
    let names = row()
        .w_full()
        .h(17.0)
        .flex_wrap()
        .clip_rounded(0.0)
        .gap(theme::S6)
        .items_center()
        .child(
            text(&r.name)
                .font(theme::semibold(theme::SIZE_BODY))
                .color(p.text)
                .truncate()
                .max_w_full(),
        )
        .children(r.tags.iter().map(|t| tag(p, t)));
    let mut e = row()
        .w_full()
        .h(theme::ROW_HEIGHT + theme::S4)
        .px(theme::S12)
        .gap(theme::S12)
        .items_center()
        .child(state_tile(p, r.state, TILE))
        .child(
            col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .gap(theme::S2)
                .clip_x()
                .child(names)
                .child(line(
                    &r.description,
                    theme::regular(theme::SIZE_CAPTION),
                    p.muted,
                )),
        );
    if let Some(version) = &r.version {
        // Capped so a long version string cannot squeeze out the name.
        e = e.child(line(version, theme::mono(theme::SIZE_CAPTION), p.muted).max_w(96.0));
    }
    e = if r.selected {
        e.fill(p.selected)
    } else {
        e.hover_fill(p.row_hover)
    };
    let id = r.id.clone();
    pressable(
        e,
        p,
        &r.name,
        theme::RADIUS_CONTROL,
        true,
        move |m: &mut Model, _| {
            m.local.selected_provider = Some(id.clone());
        },
    )
    .a11y_selected(r.selected)
}

fn tag(p: &Palette, t: &Tag) -> El {
    let (fill, ink) = tone_pair(p, t.tone);
    row()
        .px(theme::S4)
        .py(theme::S1)
        .radius(8.0)
        .fill(fill)
        .child(fixed(t.label.to_uppercase(), theme::semibold(9.0), ink))
}
