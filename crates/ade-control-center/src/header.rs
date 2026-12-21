//! The toolbar over the content: the page title with its subtitle, a search field, and the two
//! round buttons. Rune's split view owns the band itself, so dragging it moves the window and a
//! double-click zooms with no code here.

use crate::app::{EngineCmd, Model};
use crate::icons::icon;
use crate::theme::{self, Palette};
use crate::ui::{circle_button, line};
use ade_core::gui::views::{Icon, ToolbarModel};
use rune::{col, row, text_input};
use rune_kit_core::shell::Toolbar;
use rune_kit_core::Kit;

const SEARCH_WIDTH: f32 = 180.0;

pub fn toolbar(p: &Palette, k: &Kit, m: &Model, model: &ToolbarModel) -> Toolbar {
    let mut title = col()
        .pl(theme::S4)
        .min_w(80.0)
        .shrink()
        .gap(theme::S1)
        .child(line(&model.title, theme::semibold(theme::SIZE_SECTION), p.text).role("heading"));
    if !model.subtitle.is_empty() {
        title = title.child(line(
            &model.subtitle,
            theme::regular(theme::SIZE_CAPTION),
            p.muted,
        ));
    }
    let search = row()
        .w(SEARCH_WIDTH)
        .h(28.0)
        .px(theme::S8)
        .gap(theme::S6)
        .items_center()
        .radius(14.0)
        .fill(p.widget)
        .border(1.0, p.line)
        .no_window_drag()
        .child(icon(Icon::Search, 13.0, p.muted))
        .child(
            text_input(&m.local.query, theme::regular(theme::SIZE_BODY))
                .key("Search")
                .label("Search")
                .placeholder("Search", p.muted)
                .color(p.text)
                .caret(p.accent, p.accent.alpha(0.35))
                .grow(1.0)
                .on_edit(|m: &mut Model| &mut m.local.query),
        );
    let actions = row()
        .gap(theme::S8)
        .items_center()
        .child(search)
        .child(circle_button(
            p,
            k,
            Icon::RefreshCw,
            "Refresh state",
            false,
            |m, _| m.emit(EngineCmd::Refresh),
        ))
        .child(circle_button(
            p,
            k,
            Icon::CloudDownload,
            "Check for updates",
            m.snapshot.checking_updates,
            |m, _| m.emit(EngineCmd::CheckUpdates),
        ));
    Toolbar::new()
        .label("Toolbar")
        .leading(title)
        .trailing(actions)
}
