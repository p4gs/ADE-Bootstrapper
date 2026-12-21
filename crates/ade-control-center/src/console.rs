//! The console drawer: recent jobs as tabs over the active one's live log.

use crate::app::Model;
use crate::icons::icon;
use crate::theme::{self, Palette};
use crate::ui::{fixed, ghost, para, pressable, spacer, tone_pair};
use ade_core::gui::views::{ConsoleModel, ConsoleTab, Icon};
use rune::{col, el, row, Align, El, ScrollSpec, Side};

pub const CONSOLE_HEIGHT: f32 = 200.0;
const MORE: &str = "More console tabs";
/// The advance of one 11pt monospaced character, rounded up.
const MONO_ADVANCE: f32 = 6.9;
/// Room kept for the status text, Copy and the hide button.
const ACTIONS_WIDTH: f32 = 210.0;

pub fn console(
    p: &Palette,
    model: &ConsoleModel,
    width: f32,
    menu_open: bool,
    layer: &mut Vec<El>,
) -> El {
    let (shown, hidden) = tabs_that_fit(&model.tabs, width - ACTIONS_WIDTH);
    let mut bar = row()
        .w_full()
        .gap(theme::S6)
        .items_center()
        .children(shown.iter().map(|tab| console_tab(p, tab)));
    if !hidden.is_empty() {
        bar = bar.child(
            ghost(
                p,
                &format!("+{}", hidden.len()),
                MORE,
                p.muted,
                true,
                |m, _| {
                    m.local.console_menu = !m.local.console_menu;
                },
            )
            .expanded(menu_open),
        );
        if menu_open {
            overflow_menu(p, &hidden, layer);
        }
    }
    let log = model.lines.join("\n");
    let bar = bar
        .child(spacer())
        .child(fixed(
            &model.status,
            theme::regular(theme::SIZE_CAPTION),
            tone_pair(p, model.status_tone).1,
        ))
        .child(ghost(p, "Copy", "Copy console log", p.muted, true, {
            let log = log.clone();
            move |_, tx| tx.copy(log.clone())
        }))
        .child(pressable(
            row()
                .size(24.0, 24.0)
                .items_center()
                .justify_center()
                .hover_fill(p.row_hover)
                .child(icon(Icon::ChevronRight, 14.0, p.muted)),
            p,
            "Hide console",
            theme::RADIUS_CONTROL,
            true,
            |m, _| m.local.console_hidden = true,
        ));
    let mono = theme::mono(theme::SIZE_CAPTION);
    let lines = if model.lines.is_empty() {
        para("No output yet.", mono, p.faint_text)
    } else {
        para(log, mono, p.text).selectable(true)
    };
    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .px(theme::S12)
        .py(theme::S8)
        .gap(theme::S6)
        .child(bar)
        .child(
            col()
                .key("console-log")
                .role("log")
                .label("Console log")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .px(theme::S12)
                .py(theme::S8)
                .radius(theme::RADIUS_CONTROL)
                .fill(p.inset)
                .scroll(ScrollSpec::stick_bottom())
                .child(lines),
        )
}

fn tab_width(tab: &ConsoleTab) -> f32 {
    tab.label.chars().count() as f32 * MONO_ADVANCE + 6.0 + 2.0 * theme::S8 + theme::S6
}

/// Splits the tabs into those that fit and those behind "+N". The active tab is always shown.
fn tabs_that_fit(tabs: &[ConsoleTab], width: f32) -> (Vec<&ConsoleTab>, Vec<&ConsoleTab>) {
    let more = 40.0;
    let mut used = 0.0;
    let mut cut = tabs.len();
    for (i, tab) in tabs.iter().enumerate() {
        let reserve = if i + 1 < tabs.len() {
            theme::S6 + more
        } else {
            0.0
        };
        if i > 0 && used + tab_width(tab) + reserve > width {
            cut = i;
            break;
        }
        used += tab_width(tab) + theme::S6;
    }
    let mut shown: Vec<&ConsoleTab> = tabs[..cut].iter().collect();
    let mut hidden: Vec<&ConsoleTab> = tabs[cut..].iter().collect();
    if let Some(at) = hidden.iter().position(|tab| tab.active) {
        let active = hidden.remove(at);
        hidden.splice(0..0, shown.pop());
        shown.push(active);
    }
    (shown, hidden)
}

fn select(p: &Palette, e: El, tab: &ConsoleTab) -> El {
    let id = tab.job_id.clone();
    pressable(
        e,
        p,
        &format!("Console tab {}", tab.label),
        theme::RADIUS_CONTROL,
        true,
        move |m: &mut Model, _| {
            m.local.console_tab = Some(id.clone());
            m.local.console_menu = false;
        },
    )
    // Two runs of one job share a label, so the key carries the job.
    .key(format!("console-tab-{}", tab.job_id))
}

fn console_tab(p: &Palette, tab: &ConsoleTab) -> El {
    let (fill, ink) = tone_pair(p, tab.tone);
    let e = row()
        .px(theme::S8)
        .py(theme::S4)
        .gap(theme::S6)
        .items_center()
        .child(el().size(6.0, 6.0).radius(3.0).fill(ink))
        .child(fixed(
            &tab.label,
            theme::mono(theme::SIZE_CAPTION),
            if tab.active { p.text } else { p.muted },
        ));
    let e = if tab.active {
        e.fill(fill)
    } else {
        e.hover_fill(p.row_hover)
    };
    select(p, e, tab).role("tab").a11y_selected(tab.active)
}

fn overflow_menu(p: &Palette, hidden: &[&ConsoleTab], layer: &mut Vec<El>) {
    let close = |m: &mut Model| m.local.console_menu = false;
    layer.push(
        el().key("console-menu-scrim")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .a11y_hidden()
            .anchored_backdrop(MORE)
            .on_press(close),
    );
    let items = hidden.iter().map(|tab| {
        let e = row()
            .px(theme::S8)
            .py(theme::S4)
            .hover_fill(p.row_hover)
            .child(fixed(&tab.label, theme::mono(theme::SIZE_CAPTION), p.text));
        select(p, e, tab).role("menuitem")
    });
    layer.push(
        col()
            .key("console-menu")
            .role("menu")
            .label(MORE)
            .anchored(MORE, Side::Top, Align::Start, theme::S4)
            .padding(theme::S4)
            .radius(theme::RADIUS_POPOVER)
            .fill(p.panel)
            .border(1.0, p.line)
            .box_shadow(theme::modal_shadows(p.dark)[0])
            .on_escape(move |m: &mut Model, _| close(m))
            .children(items),
    );
}
