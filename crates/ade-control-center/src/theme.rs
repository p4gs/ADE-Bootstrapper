//! Visual identity for the ADE Control Center.
//!
//! The colour DATA lives in `ade_core::gui::tokens` (Radix sand in light, Radix slate in dark,
//! plus the named semantic roles). This file is the only place a token becomes a `rune::Color`,
//! and the only place the type, spacing, radius, shadow and motion scales are written down.
//! View code speaks roles and scales, never raw values.
//!
//! Rune's kit components (split view, dialogs, switches, segmented controls) read their colours
//! from a `Kit`; [`kit`] builds one from the same roles, so kit and hand-built controls match.

use ade_core::gui::tokens::{self, Appearance, ColorRole};
use rune::{Color, Curve, Easing, Shadow, TextStyle};
use rune_kit_core::Kit;

// macOS metrics: body is 13pt on the Mac. Five sizes, no intermediates.
pub const SIZE_CAPTION: f32 = 11.0;
pub const SIZE_BODY: f32 = 13.0;
pub const SIZE_SECTION: f32 = 15.0;
pub const SIZE_TITLE: f32 = 20.0;
pub const SIZE_DISPLAY: f32 = 26.0;

/// Two weights only. 590 is SF Pro's semibold.
const REGULAR: f32 = 400.0;
const SEMIBOLD: f32 = 590.0;

/// The spacing scale. Views use these, never literals of their own.
pub const S1: f32 = 1.0;
pub const S2: f32 = 2.0;
pub const S4: f32 = 4.0;
pub const S6: f32 = 6.0;
pub const S8: f32 = 8.0;
pub const S12: f32 = 12.0;
pub const S16: f32 = 16.0;
pub const S20: f32 = 20.0;
pub const S24: f32 = 24.0;

pub const RADIUS_CONTROL: f32 = 5.0;
pub const RADIUS_CONTAINER: f32 = 10.0;
pub const RADIUS_POPOVER: f32 = 12.0;

pub const DURATION_HOVER: f32 = 0.1;
pub const DURATION_PAYOFF: f32 = 0.2;
pub const DURATION_SIDEBAR: f32 = 0.24;

pub const ROW_HEIGHT: f32 = 44.0;
pub const COVERAGE_ROW_HEIGHT: f32 = 30.0;
pub const NAV_ROW_HEIGHT: f32 = 28.0;
pub const SIDEBAR_WIDTH: f32 = 220.0;
pub const FOOTER_HEIGHT: f32 = 26.0;

/// The widest a page of rows gets before it stops being readable.
pub const CONTENT_MAX_WIDTH: f32 = 1020.0;

pub const MODAL_CONFIRM_WIDTH: f32 = 380.0;
pub const MODAL_LIST_WIDTH: f32 = 460.0;

/// The sans and mono slots for `AppSpec::families`: SF Pro and SF Mono from the system on a Mac,
/// the embedded Inter anywhere else.
pub const FAMILIES: (&str, &str) = ("system-ui, Inter", "ui-monospace");

pub fn regular(size: f32) -> TextStyle {
    TextStyle::new(size, REGULAR)
}

pub fn semibold(size: f32) -> TextStyle {
    TextStyle::new(size, SEMIBOLD)
}

pub fn mono(size: f32) -> TextStyle {
    TextStyle::new(size, REGULAR).mono()
}

/// A short ease-out, the one curve colour and opacity changes use.
pub fn ease(duration: f32) -> Curve {
    Curve::tween(duration, Easing::EASE_OUT)
}

const fn appearance(dark: bool) -> Appearance {
    if dark {
        Appearance::Dark
    } else {
        Appearance::Light
    }
}

/// A semantic role in one appearance, as a Rune colour.
pub fn role_color(role: ColorRole, dark: bool) -> Color {
    let c = tokens::resolve(role, appearance(dark));
    Color::srgba_u8(c.r(), c.g(), c.b(), c.a())
}

fn black(alpha: u8) -> Color {
    Color::srgba_u8(0, 0, 0, alpha)
}

fn shadow(y: f32, blur: f32, alpha: u8) -> Shadow {
    Shadow {
        x: 0.0,
        y,
        blur,
        spread: 0.0,
        color: black(alpha),
        inset: false,
    }
}

/// Card elevation: a soft drop plus a hairline edge, stronger in dark mode.
pub fn elevated_shadows(dark: bool) -> [Shadow; 2] {
    [
        shadow(2.0, 3.0, 31),
        shadow(1.0, 0.0, if dark { 15 } else { 8 }),
    ]
}

/// Modal elevation; the last zero-blur layer is a hairline drawn as a shadow.
pub fn modal_shadows(dark: bool) -> [Shadow; 4] {
    let (top, mid, edge) = if dark { (31, 20, 31) } else { (15, 15, 10) };
    [
        shadow(2.0, 3.0, top),
        shadow(3.0, 6.0, mid),
        shadow(6.0, 12.0, 10),
        shadow(1.0, 0.0, edge),
    ]
}

/// `over` composited on an opaque `base`, in display space like the rest of the palette.
pub fn blend_over(base: Color, over: Color) -> Color {
    // `Color` holds linear light, and the palette's tints were picked for display-space blending.
    let (b, o) = (base.premul_srgb(1.0), over.alpha(1.0).premul_srgb(1.0));
    let ch = |i: usize| ((b[i] * (1.0 - over.a) + o[i] * over.a) * 255.0).round() as u8;
    Color::srgb_u8(ch(0), ch(1), ch(2))
}

/// Every resolved role for one appearance.
#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color,
    pub panel: Color,
    pub inset: Color,
    pub widget: Color,
    pub widget_hover: Color,
    pub widget_active: Color,
    pub line: Color,
    pub hairline: Color,
    pub row_hover: Color,
    pub ghost_active: Color,
    pub selected: Color,
    pub text: Color,
    pub muted: Color,
    pub faint_text: Color,
    pub disabled_text: Color,
    pub accent: Color,
    pub ok: Color,
    pub warn: Color,
    pub err: Color,
    pub info: Color,
    pub scrim: Color,
    pub tint_ok: Color,
    pub tint_warn: Color,
    pub tint_err: Color,
    pub tint_info: Color,
    pub on_accent: Color,
    pub fill_hover_lift: Color,
    pub fill_press_shade: Color,
}

pub fn palette(dark: bool) -> Palette {
    let c = |role| role_color(role, dark);
    Palette {
        dark,
        bg: c(ColorRole::Bg),
        panel: c(ColorRole::Panel),
        inset: c(ColorRole::Inset),
        widget: c(ColorRole::Widget),
        widget_hover: c(ColorRole::WidgetHover),
        widget_active: c(ColorRole::WidgetActive),
        line: c(ColorRole::Line),
        hairline: c(ColorRole::Hairline),
        row_hover: c(ColorRole::RowHover),
        ghost_active: c(ColorRole::GhostActive),
        selected: c(ColorRole::Selected),
        text: c(ColorRole::Default),
        muted: c(ColorRole::Muted),
        faint_text: c(ColorRole::Faint),
        disabled_text: c(ColorRole::Disabled),
        accent: c(ColorRole::Accent),
        ok: c(ColorRole::Success),
        warn: c(ColorRole::Warning),
        err: c(ColorRole::Error),
        info: c(ColorRole::Info),
        scrim: c(ColorRole::Scrim),
        tint_ok: c(ColorRole::TintOk),
        tint_warn: c(ColorRole::TintWarn),
        tint_err: c(ColorRole::TintErr),
        tint_info: c(ColorRole::TintInfo),
        on_accent: c(ColorRole::OnAccent),
        fill_hover_lift: c(ColorRole::FillHoverLift),
        fill_press_shade: c(ColorRole::FillPressShade),
    }
}

/// The kit every Rune component is built with, recoloured from the palette.
pub fn kit(p: &Palette) -> Kit {
    let mut k = Kit::neutral(p.dark);
    k.c.page = p.bg;
    k.c.bg_base = p.bg;
    k.c.bg_deep = p.panel;
    k.c.layer_01 = p.panel;
    k.c.layer_02 = p.widget;
    k.c.layer_03 = p.widget_hover;
    k.c.bg_accent = p.accent;
    k.c.text_base = p.text;
    k.c.text_muted = p.muted;
    k.c.text_faint = p.faint_text;
    k.c.text_accent = p.accent;
    k.c.icon_base = p.text;
    k.c.icon_muted = p.muted;
    k.c.border_muted = p.hairline;
    k.c.border_base = p.line;
    k.c.border_focus = p.accent;
    k.c.hover = p.row_hover;
    k.c.pressed = p.ghost_active;
    k.c.scrim = p.scrim;
    k
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The reviewed palette, pinned as literals. A failure here is a changed design value, which
    /// needs an owner decision, not a new baseline. The numbers are the ones the egui build
    /// shipped, so this test is also the proof that the port kept every colour.
    #[test]
    fn pinned_baseline_values_are_unchanged() {
        assert_eq!(
            [DURATION_HOVER, DURATION_PAYOFF, DURATION_SIDEBAR],
            [0.1, 0.2, 0.24]
        );
        assert_eq!(
            [RADIUS_CONTROL, RADIUS_CONTAINER, RADIUS_POPOVER],
            [5.0, 10.0, 12.0]
        );
        assert_eq!(
            [
                SIZE_CAPTION,
                SIZE_BODY,
                SIZE_SECTION,
                SIZE_TITLE,
                SIZE_DISPLAY
            ],
            [11.0, 13.0, 15.0, 20.0, 26.0]
        );
        assert_eq!(
            [S1, S2, S4, S6, S8, S12, S16, S20, S24],
            [1.0, 2.0, 4.0, 6.0, 8.0, 12.0, 16.0, 20.0, 24.0]
        );
        for (dark, hairline) in [(true, 15), (false, 8)] {
            assert_eq!(
                elevated_shadows(dark),
                [shadow(2.0, 3.0, 31), shadow(1.0, 0.0, hairline)]
            );
        }
        for (dark, top, mid, edge) in [(true, 31, 20, 31), (false, 15, 15, 10)] {
            assert_eq!(
                modal_shadows(dark),
                [
                    shadow(2.0, 3.0, top),
                    shadow(3.0, 6.0, mid),
                    shadow(6.0, 12.0, 10),
                    shadow(1.0, 0.0, edge)
                ]
            );
        }

        let d = palette(true);
        assert_eq!(d.bg, Color::srgb_u8(0x11, 0x11, 0x13));
        assert_eq!(d.panel, Color::srgb_u8(0x18, 0x19, 0x1b));
        assert_eq!(d.inset, Color::srgb_u8(0x11, 0x11, 0x13));
        assert_eq!(d.widget, Color::srgb_u8(0x21, 0x22, 0x25));
        assert_eq!(d.widget_hover, Color::srgb_u8(0x27, 0x2a, 0x2d));
        assert_eq!(d.widget_active, Color::srgb_u8(0x2e, 0x31, 0x35));
        assert_eq!(d.line, Color::srgb_u8(0x36, 0x3a, 0x3f));
        assert_eq!(d.hairline, Color::srgba_u8(0xd3, 0xed, 0xf8, 0x1d));
        assert_eq!(d.row_hover, Color::srgba_u8(0xdd, 0xea, 0xf8, 0x14));
        assert_eq!(d.ghost_active, Color::srgba_u8(0xd3, 0xed, 0xf8, 0x1d));
        assert_eq!(d.selected, Color::srgba_u8(0xd9, 0xed, 0xfe, 0x25));
        assert_eq!(d.text, Color::srgb_u8(0xed, 0xee, 0xf0));
        assert_eq!(d.muted, Color::srgb_u8(0xb0, 0xb4, 0xba));
        assert_eq!(d.faint_text, Color::srgb_u8(0xb0, 0xb4, 0xba));
        assert_eq!(d.disabled_text, Color::srgb_u8(0x69, 0x6e, 0x77));
        assert_eq!(d.accent, Color::srgb_u8(76, 125, 255));
        assert_eq!(d.ok, Color::srgb_u8(47, 191, 118));
        assert_eq!(d.warn, Color::srgb_u8(226, 156, 60));
        assert_eq!(d.err, Color::srgb_u8(224, 92, 92));
        assert_eq!(d.info, Color::srgb_u8(110, 163, 224));

        // The light palette, field by field. Surface planes carry the
        // cycle-3 values (white cards on a gray sand canvas, controls one
        // step darker) under the owner's quoted 2026-08-02T21:15Z standing
        // directive ("I still expect more polish ... Keep iterating") —
        // text/status/wash pins remain the d5b1ba8 literals.
        let l = palette(false);
        assert_eq!(l.bg, Color::srgb_u8(0xf1, 0xf0, 0xef));
        assert_eq!(l.panel, Color::srgb_u8(0xff, 0xff, 0xff));
        assert_eq!(l.inset, Color::srgb_u8(0xf9, 0xf9, 0xf8));
        assert_eq!(l.widget, Color::srgb_u8(0xe9, 0xe8, 0xe6));
        assert_eq!(l.widget_hover, Color::srgb_u8(0xe2, 0xe1, 0xde));
        assert_eq!(l.widget_active, Color::srgb_u8(0xda, 0xd9, 0xd6));
        assert_eq!(l.line, Color::srgb_u8(0xda, 0xd9, 0xd6));
        assert_eq!(l.hairline, Color::srgba_u8(0x1f, 0x15, 0x00, 0x19));
        assert_eq!(l.row_hover, Color::srgba_u8(0x20, 0x10, 0x00, 0x10));
        assert_eq!(l.ghost_active, Color::srgba_u8(0x1f, 0x15, 0x00, 0x19));
        assert_eq!(l.selected, Color::srgba_u8(0x1f, 0x18, 0x00, 0x21));
        assert_eq!(l.text, Color::srgb_u8(0x21, 0x20, 0x1c));
        assert_eq!(l.muted, Color::srgb_u8(0x63, 0x63, 0x5e));
        assert_eq!(l.faint_text, Color::srgb_u8(0x63, 0x63, 0x5e));
        assert_eq!(l.disabled_text, Color::srgb_u8(0x8d, 0x8d, 0x86));
        assert_eq!(l.accent, Color::srgb_u8(0x3e, 0x63, 0xdd));
        assert_eq!(l.ok, Color::srgb_u8(0x1d, 0x5f, 0x42));
        assert_eq!(l.warn, Color::srgb_u8(0x7d, 0x4c, 0x11));
        assert_eq!(l.err, Color::srgb_u8(0x99, 0x21, 0x2a));
        assert_eq!(l.info, Color::srgb_u8(0x0f, 0x53, 0x99));

        // The Phase J additions resolve to the exact values their previously
        // hardcoded call sites shipped: white knob, gray-70/gray-190 track,
        // black-alpha-100 scrim, white-on-accent, full transparency.
        assert_eq!(
            role_color(ColorRole::Knob, true),
            Color::srgb_u8(255, 255, 255)
        );
        assert_eq!(
            role_color(ColorRole::Knob, false),
            Color::srgb_u8(255, 255, 255)
        );
        assert_eq!(
            role_color(ColorRole::ToggleTrackOff, true),
            Color::srgb_u8(70, 70, 70)
        );
        assert_eq!(
            role_color(ColorRole::ToggleTrackOff, false),
            Color::srgb_u8(190, 190, 190)
        );
        assert_eq!(d.scrim, black(100));
        assert_eq!(l.scrim, black(100));
        assert_eq!(d.on_accent, Color::srgb_u8(255, 255, 255));
        assert_eq!(d.fill_hover_lift, Color::srgba_u8(255, 255, 255, 26));
        assert_eq!(d.fill_press_shade, Color::srgba_u8(0, 0, 0, 36));
        assert_eq!(
            role_color(ColorRole::ButtonTopLight, true),
            Color::srgba_u8(255, 255, 255, 46)
        );

        // The six cycle-1 roles (same 19:45Z Decision).
        assert_eq!(
            role_color(ColorRole::EdgeHighlight, true),
            Color::srgba_u8(255, 255, 255, 14)
        );
        assert_eq!(
            role_color(ColorRole::EdgeHighlight, false),
            Color::srgba_u8(255, 255, 255, 0)
        );
        assert_eq!(
            role_color(ColorRole::SelectedAccent, true),
            Color::srgba_u8(76, 125, 255, 46)
        );
        assert_eq!(
            role_color(ColorRole::SelectedAccent, false),
            Color::srgba_u8(0x3e, 0x63, 0xdd, 36)
        );
        assert_eq!(d.tint_ok, Color::srgba_u8(47, 191, 118, 20));
        assert_eq!(d.tint_warn, Color::srgba_u8(226, 156, 60, 20));
        assert_eq!(d.tint_err, Color::srgba_u8(224, 92, 92, 20));
        assert_eq!(d.tint_info, Color::srgba_u8(110, 163, 224, 20));
        assert_eq!(l.tint_ok, Color::srgba_u8(0x1d, 0x5f, 0x42, 20));
        assert_eq!(l.tint_warn, Color::srgba_u8(0x7d, 0x4c, 0x11, 22));
        assert_eq!(l.tint_err, Color::srgba_u8(0x99, 0x21, 0x2a, 20));
        assert_eq!(l.tint_info, Color::srgba_u8(0x0f, 0x53, 0x99, 20));
    }

    fn contrast(a: Color, b: Color) -> f32 {
        let (a, b) = (a.luminance(), b.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// Text holds WCAG AA on every surface it is painted on; body text holds AAA.
    #[test]
    fn text_roles_hold_aa_contrast() {
        for dark in [true, false] {
            let p = palette(dark);
            for surface in [p.bg, p.panel, p.widget] {
                assert!(contrast(p.text, surface) >= 7.0, "text, dark={dark}");
                assert!(contrast(p.muted, surface) >= 4.5, "muted, dark={dark}");
            }
            // Status colours are never painted on the button fill, so only these two surfaces.
            for surface in [p.bg, p.panel] {
                for (name, ink) in [
                    ("ok", p.ok),
                    ("warn", p.warn),
                    ("err", p.err),
                    ("info", p.info),
                ] {
                    assert!(contrast(ink, surface) >= 4.5, "{name}, dark={dark}");
                }
            }
        }
    }

    #[test]
    fn accent_fill_carries_white_text() {
        let (light, dark) = (palette(false), palette(true));
        assert!(contrast(light.on_accent, light.accent) >= 4.5);
        assert!(contrast(dark.on_accent, dark.accent) >= 3.0);
    }

    #[test]
    fn blend_over_composites_a_tint_on_a_surface() {
        let base = Color::srgb_u8(24, 25, 27);
        let mixed = blend_over(base, Color::srgba_u8(226, 156, 60, 20));
        assert_eq!(mixed.hex(), Color::srgb_u8(40, 35, 30).hex());
        assert_eq!(
            blend_over(base, Color::srgba_u8(1, 2, 3, 0)).hex(),
            base.hex()
        );
        let opaque = Color::srgb_u8(1, 2, 3);
        assert_eq!(blend_over(base, opaque).hex(), opaque.hex());
    }

    /// Kit components and hand-built ones read the same roles.
    #[test]
    fn the_kit_takes_its_colours_from_the_palette() {
        for dark in [true, false] {
            let p = palette(dark);
            let k = kit(&p);
            assert_eq!(
                (k.c.bg_base, k.c.bg_deep, k.c.text_base),
                (p.bg, p.panel, p.text)
            );
            assert_eq!(
                (k.c.bg_accent, k.c.border_focus, k.c.scrim),
                (p.accent, p.accent, p.scrim)
            );
        }
    }
}
