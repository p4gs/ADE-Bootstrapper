//! The source list. Which rows exist, what they say, their badge and whether they are selected is
//! decided in `ade_core::gui::views`; this file only draws it. Rune's split view supplies the pane
//! around it: width, slide, resize grip and the system sidebar material.

use crate::app::{EngineCmd, Model};
use crate::icons::icon;
use crate::theme::{self, Palette};
use crate::ui::{count_pill, fixed, line, pressable, tone_pair};
use ade_core::gui::views::{SidebarModel, SidebarRow};
use rune::{col, El, ScrollSpec};

pub fn sidebar(p: &Palette, model: &SidebarModel) -> El {
    let mut list = col()
        .key("source-list")
        .role("list")
        .label("Sections")
        .w_full()
        .px(theme::S8)
        .pb(theme::S8);
    for (index, section) in model.sections.iter().enumerate() {
        let mut block = col()
            .w_full()
            .pt(if index == 0 { theme::S4 } else { theme::S12 });
        if let Some(title) = &section.title {
            block = block.child(
                fixed(
                    title.to_uppercase(),
                    theme::semibold(theme::SIZE_CAPTION).tracking(0.8),
                    p.muted,
                )
                .label(title)
                .px(theme::S8)
                .pb(theme::S2),
            );
        }
        list = list.child(block.children(section.rows.iter().map(|r| nav_row(p, r))));
    }
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .key("sidebar-scroll")
        .child(list)
}

/// Selection is a filled accent capsule with white content, the key-window idiom.
fn nav_row(p: &Palette, r: &SidebarRow) -> El {
    let (icon_ink, ink) = match (r.selected, r.dimmed) {
        (true, _) => (p.on_accent, p.on_accent),
        (false, true) => (p.disabled_text, p.disabled_text),
        (false, false) => (p.accent, p.text),
    };
    let font = if r.selected {
        theme::semibold(theme::SIZE_BODY)
    } else {
        theme::regular(theme::SIZE_BODY)
    };
    let mut e = rune::row()
        .w_full()
        .h(theme::NAV_ROW_HEIGHT)
        .px(theme::S8)
        .gap(theme::S8)
        .items_center()
        .child(icon(r.icon, 16.0, icon_ink))
        .child(line(&r.label, font, ink).grow(1.0));
    if let Some(badge) = &r.badge {
        let (fill, ink) = if r.selected {
            (p.on_accent.alpha(0.22), p.on_accent)
        } else {
            tone_pair(p, badge.tone)
        };
        e = e.child(count_pill(badge.count, fill, ink));
    }
    e = if r.selected {
        e.fill(p.accent)
    } else {
        e.hover_fill(p.row_hover)
            .press_fill(p.ghost_active)
            .hover_motion(
                theme::ease(theme::DURATION_HOVER),
                theme::ease(theme::DURATION_HOVER),
            )
    };
    let scope = r.scope.clone();
    pressable(
        e,
        p,
        &r.label,
        theme::RADIUS_CONTROL,
        true,
        move |m: &mut Model, _| m.emit(EngineCmd::SetScope(scope.clone())),
    )
    .a11y_selected(r.selected)
}
