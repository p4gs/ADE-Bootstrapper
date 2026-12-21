//! The small controls every pane shares. Each actionable one takes its accessible name, and uses
//! that name as its element key too: the name is unique by contract (ISC-187), so tests and the
//! macOS bridge address a control by the same string.

use crate::app::Model;
use crate::icons::icon;
use crate::theme::{self, Palette};
use ade_core::gui::inventory::LifecycleAction;
use ade_core::gui::views::{Icon, Tone};
use ade_core::types::{Finding, FindingLevel};
use rune::{col, el, row, text, Color, El, TextStyle, Tx};
use rune_kit_core::{Kit, Spinner};

/// A single-line label that elides instead of pushing its neighbours out.
pub fn line(s: impl Into<String>, font: TextStyle, color: Color) -> El {
    text(s.into()).font(font).color(color).truncate().shrink()
}

/// A paragraph that wraps.
pub fn para(s: impl Into<String>, font: TextStyle, color: Color) -> El {
    text(s.into()).font(font).color(color).wrap().max_w_full()
}

/// A label that never shrinks: counts, versions, button text.
pub fn fixed(s: impl Into<String>, font: TextStyle, color: Color) -> El {
    text(s.into()).font(font).color(color)
}

pub fn spacer() -> El {
    el().grow(1.0)
}

/// What a press does.
pub trait Act: Fn(&mut Model, &mut Tx) + 'static {}
impl<F: Fn(&mut Model, &mut Tx) + 'static> Act for F {}

/// The shared half of every pressable: role, name, focus ring, and no handler while disabled.
pub fn pressable(e: El, p: &Palette, ax: &str, radius: f32, enabled: bool, act: impl Act) -> El {
    let e = e
        .key(ax.to_string())
        .role("button")
        .label(ax)
        .radius(radius)
        .focus_ring(3.0, 1.5, p.accent.alpha(0.35));
    if enabled {
        e.on_press(act)
    } else {
        e.disabled(true)
    }
}

/// A button: filled with `fill`, or the neutral control surface without one.
pub fn button(
    p: &Palette,
    label: &str,
    ax: &str,
    fill: Option<Color>,
    enabled: bool,
    act: impl Act,
) -> El {
    let ink = match (enabled, fill) {
        (false, _) => p.disabled_text,
        (true, Some(_)) => p.on_accent,
        (true, None) => p.text,
    };
    let mut e = row()
        .h(26.0)
        .px(theme::S12)
        .items_center()
        .justify_center()
        .child(fixed(label, theme::regular(theme::SIZE_BODY), ink));
    e = match fill.filter(|_| enabled) {
        Some(c) => e
            .fill(c)
            .hover_fill(theme::blend_over(c, p.fill_hover_lift))
            .press_fill(theme::blend_over(c, p.fill_press_shade)),
        None if enabled => e
            .fill(p.widget)
            .hover_fill(p.widget_hover)
            .press_fill(p.widget_active),
        None => e.fill(p.widget),
    };
    pressable(e, p, ax, theme::RADIUS_CONTROL, enabled, act)
}

/// A frameless text button for secondary actions.
pub fn ghost(p: &Palette, label: &str, ax: &str, ink: Color, enabled: bool, act: impl Act) -> El {
    let ink = if enabled { ink } else { p.disabled_text };
    let e = row()
        .h(26.0)
        .px(theme::S8)
        .items_center()
        .justify_center()
        .hover_fill(p.row_hover)
        .press_fill(p.ghost_active)
        .child(fixed(label, theme::regular(12.0), ink));
    pressable(e, p, ax, theme::RADIUS_CONTROL, enabled, act)
}

/// A round icon button; `busy` swaps the glyph for a spinner and blocks the press, and the button
/// stays in the accessibility tree either way.
pub fn circle_button(p: &Palette, k: &Kit, which: Icon, ax: &str, busy: bool, act: impl Act) -> El {
    let e = row()
        .size(28.0, 28.0)
        .items_center()
        .justify_center()
        .fill(p.widget)
        .border(1.0, p.line)
        .hover_fill(p.widget_hover)
        .press_fill(p.widget_active)
        .help(ax)
        .child(if busy {
            spinner(k, 14.0, p.muted)
        } else {
            icon(which, 14.0, p.muted)
        });
    pressable(e, p, ax, 14.0, !busy, act)
}

pub fn spinner(k: &Kit, size: f32, color: Color) -> El {
    Spinner::new().size(size).color(color).build(k)
}

/// An uppercase status pill.
pub fn chip(label: &str, color: Color) -> El {
    row()
        .px(theme::S6)
        .py(theme::S2)
        .radius(20.0)
        .fill(color.alpha(0.16))
        .child(fixed(label.to_uppercase(), theme::semibold(9.0), color))
}

/// A count in a pill: a circle for one digit, a capsule for more.
pub fn count_pill(count: usize, fill: Color, ink: Color) -> El {
    row()
        .h(17.0)
        .min_w(17.0)
        .px(theme::S4)
        .items_center()
        .justify_center()
        .radius(8.5)
        .fill(fill)
        .child(fixed(
            count.to_string(),
            theme::regular(theme::SIZE_CAPTION),
            ink,
        ))
}

/// The (fill, ink) a tone paints with.
pub fn tone_pair(p: &Palette, tone: Tone) -> (Color, Color) {
    match tone {
        Tone::Ok => (p.tint_ok, p.ok),
        Tone::Warn => (p.tint_warn, p.warn),
        Tone::Err => (p.tint_err, p.err),
        Tone::Accent => (p.tint_info, p.accent),
        Tone::Neutral => (p.widget, p.muted),
        Tone::Muted => (p.widget, p.faint_text),
    }
}

/// The uppercase eyebrow above a block of rows.
pub fn section_heading(p: &Palette, label: &str) -> El {
    fixed(
        label.to_uppercase(),
        theme::regular(10.5).tracking(0.8),
        p.faint_text,
    )
    .role("heading")
    .label(label)
}

/// The elevated card: panel fill, optional tint, one-point line, soft shadow, and a rim light in
/// dark mode.
pub fn card(p: &Palette, tint: Option<Color>, pad_y: f32) -> El {
    let fill = tint.map_or(p.panel, |t| theme::blend_over(p.panel, t));
    col()
        .w_full()
        .px(14.0)
        .py(pad_y)
        .radius(theme::RADIUS_CONTAINER)
        .fill(fill)
        .border(1.0, p.line)
        .box_shadow(theme::elevated_shadows(p.dark)[0])
}

pub fn hairline(p: &Palette) -> El {
    el().w_full().h(1.0).fill(p.hairline)
}

/// Content capped at a readable width and centred in the pane.
pub fn content_column() -> El {
    col().w_full().max_w(theme::CONTENT_MAX_WIDTH).self_center()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dot {
    Ok,
    Warn,
    Err,
    Missing,
    Disabled,
}

/// A status mark in a fixed 12pt slot: a disc, except that broken is a triangle and missing is an
/// empty ring with a centre dot, so no state depends on colour alone.
pub fn status_dot(p: &Palette, dot: Dot) -> El {
    let slot = row()
        .size(12.0, 12.0)
        .items_center()
        .justify_center()
        .a11y_hidden();
    let disc = |c: Color| el().size(9.4, 9.4).radius(4.7).fill(c);
    slot.child(match dot {
        Dot::Ok => disc(p.ok),
        Dot::Warn => disc(p.warn),
        Dot::Disabled => disc(p.disabled_text),
        Dot::Err => icon(Icon::TriangleAlert, 12.0, p.err),
        Dot::Missing => row()
            .size(9.0, 9.0)
            .radius(4.5)
            .border(1.6, p.muted)
            .items_center()
            .justify_center()
            .child(el().size(2.6, 2.6).radius(1.3).fill(p.muted)),
    })
}

pub fn level_name(level: FindingLevel) -> &'static str {
    match level {
        FindingLevel::Ok => "OK",
        FindingLevel::Info => "INFO",
        FindingLevel::Warn => "WARN",
        FindingLevel::Degraded => "DEGRADED",
        FindingLevel::Error => "ERROR",
    }
}

pub fn level_color(p: &Palette, level: FindingLevel) -> Color {
    match level {
        FindingLevel::Error => p.err,
        FindingLevel::Warn | FindingLevel::Degraded => p.warn,
        FindingLevel::Info => p.info,
        FindingLevel::Ok => p.ok,
    }
}

/// One finding: its level, what is wrong, and how to fix it.
pub fn issue_line(p: &Palette, issue: &Finding) -> El {
    row()
        .w_full()
        .gap(theme::S8)
        .items_baseline()
        .child(fixed(
            level_name(issue.level),
            theme::semibold(10.5),
            level_color(p, issue.level),
        ))
        .child(
            col()
                .grow(1.0)
                .gap(theme::S2)
                .child(para(&issue.message, theme::regular(12.0), p.text))
                .children(
                    issue
                        .remediation
                        .iter()
                        .map(|fix| para(fix, theme::regular(12.0), p.muted)),
                ),
        )
}

pub fn capitalize(action: LifecycleAction) -> &'static str {
    match action {
        LifecycleAction::Install => "Install",
        LifecycleAction::Update => "Update",
        LifecycleAction::Reinstall => "Reinstall",
        LifecycleAction::Uninstall => "Uninstall",
    }
}
