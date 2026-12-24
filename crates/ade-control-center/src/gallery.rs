//! The component gallery (Cmd+Shift+G): every colour role, size, shape, icon and shared control
//! in every state, so a design change is checked in one place.

use crate::app::Model;
use crate::icons::icon;
use crate::theme::{self, Palette};
use crate::ui::{
    button, card, chip, content_column, fixed, ghost, para, section_heading, status_dot, Dot,
};
use ade_core::gui::tokens::{self, Appearance, ColorRole, Density, Roundness};
use ade_core::gui::views::Icon;
use rune::{col, el, row, Color, El, ScrollSpec, TextStyle};
use rune_kit_core::{Kit, Switch};

pub struct GalleryState {
    pub demo_toggle_on: bool,
    pub demo_toggle_off: bool,
}

impl Default for GalleryState {
    fn default() -> Self {
        GalleryState {
            demo_toggle_on: true,
            demo_toggle_off: false,
        }
    }
}

const ROLES: [ColorRole; 34] = [
    ColorRole::Bg,
    ColorRole::Panel,
    ColorRole::Inset,
    ColorRole::Widget,
    ColorRole::WidgetHover,
    ColorRole::WidgetActive,
    ColorRole::Line,
    ColorRole::Hairline,
    ColorRole::RowHover,
    ColorRole::GhostActive,
    ColorRole::Selected,
    ColorRole::Default,
    ColorRole::Muted,
    ColorRole::Faint,
    ColorRole::Disabled,
    ColorRole::Accent,
    ColorRole::OnAccent,
    ColorRole::Success,
    ColorRole::Warning,
    ColorRole::Error,
    ColorRole::Info,
    ColorRole::Knob,
    ColorRole::ToggleTrackOff,
    ColorRole::Scrim,
    ColorRole::NoFill,
    ColorRole::EdgeHighlight,
    ColorRole::SelectedAccent,
    ColorRole::TintOk,
    ColorRole::TintWarn,
    ColorRole::TintErr,
    ColorRole::TintInfo,
    ColorRole::FillHoverLift,
    ColorRole::FillPressShade,
    ColorRole::ButtonTopLight,
];

const CONTRAST_PAIRS: [(&str, ColorRole, ColorRole, f64, f64); 9] = [
    ("Default / Bg", ColorRole::Default, ColorRole::Bg, 7.0, 7.0),
    (
        "Default / Panel",
        ColorRole::Default,
        ColorRole::Panel,
        7.0,
        7.0,
    ),
    ("Muted / Bg", ColorRole::Muted, ColorRole::Bg, 4.5, 4.5),
    (
        "Muted / Panel",
        ColorRole::Muted,
        ColorRole::Panel,
        4.5,
        4.5,
    ),
    (
        "Success / Panel",
        ColorRole::Success,
        ColorRole::Panel,
        4.5,
        4.5,
    ),
    (
        "Warning / Panel",
        ColorRole::Warning,
        ColorRole::Panel,
        4.5,
        4.5,
    ),
    (
        "Error / Panel",
        ColorRole::Error,
        ColorRole::Panel,
        4.5,
        4.5,
    ),
    ("Info / Panel", ColorRole::Info, ColorRole::Panel, 4.5, 4.5),
    (
        "OnAccent / Accent",
        ColorRole::OnAccent,
        ColorRole::Accent,
        4.5,
        3.0,
    ),
];

fn caption(p: &Palette, text: impl Into<String>) -> El {
    para(text, theme::regular(theme::SIZE_CAPTION), p.muted)
}

fn mono(p: &Palette, text: impl Into<String>) -> El {
    fixed(text, theme::mono(theme::SIZE_CAPTION), p.muted)
}

fn swatch(p: &Palette, color: Color) -> El {
    el().size(28.0, 16.0)
        .radius(3.0)
        .fill(color)
        .border(1.0, p.line)
}

fn line_of(gap: f32) -> El {
    row().gap(gap).items_center()
}

/// A fixed-width column cell, so rows line up like a grid.
fn cell(width: f32, child: El) -> El {
    row().w(width).items_center().child(child)
}

fn section(p: &Palette, title: &str, rows: impl IntoIterator<Item = El>) -> El {
    col()
        .w_full()
        .pb(theme::S16)
        .gap(theme::S6)
        .child(section_heading(p, title))
        .child(card(p, None, theme::S12).gap(theme::S4).children(rows))
}

pub fn gallery(p: &Palette, k: &Kit, state: &GalleryState) -> El {
    let page = content_column()
        .px(theme::S16)
        .pt(theme::S24 + theme::S16)
        .child(fixed("Design gallery", theme::semibold(theme::SIZE_TITLE), p.text).role("heading"))
        .child(
            caption(
                p,
                "Every token and shared component, in every state. Cmd+Shift+G closes.",
            )
            .pb(theme::S12),
        )
        .child(color_roles(p))
        .child(contrast_audit(p))
        .child(type_scale(p))
        .child(spacing(p))
        .child(shape(p))
        .child(motion(p))
        .child(icons(p))
        .child(components(p, k, state));
    col()
        .key("gallery")
        .w_full()
        .h_full()
        .fill(p.bg)
        .scroll(ScrollSpec::default())
        .child(page)
}

fn color_roles(p: &Palette) -> El {
    let rows = ROLES.iter().map(|role| {
        let mut r = line_of(theme::S12).child(cell(
            130.0,
            fixed(
                format!("{role:?}"),
                theme::regular(theme::SIZE_CAPTION),
                p.text,
            ),
        ));
        for dark in [false, true] {
            let color = theme::role_color(*role, dark);
            r = r
                .child(swatch(p, color))
                .child(cell(80.0, mono(p, color.hex())));
        }
        r
    });
    section(p, "Color roles", rows)
}

fn contrast_audit(p: &Palette) -> El {
    let rows = CONTRAST_PAIRS.iter().map(|(label, fg, bg, light, dark)| {
        let mut r = line_of(theme::S12).child(cell(
            130.0,
            fixed(*label, theme::regular(theme::SIZE_CAPTION), p.text),
        ));
        for (appearance, floor) in [(Appearance::Light, light), (Appearance::Dark, dark)] {
            let ratio = tokens::contrast_ratio(
                tokens::resolve(*fg, appearance),
                tokens::resolve(*bg, appearance),
            );
            let pass = ratio >= *floor;
            let words = format!("{ratio:.2}:1 {} {floor}", if pass { "≥" } else { "BELOW" });
            r = r.child(cell(
                130.0,
                fixed(
                    words,
                    theme::mono(theme::SIZE_CAPTION),
                    if pass { p.ok } else { p.err },
                ),
            ));
        }
        r
    });
    section(p, "Contrast audit", rows)
}

fn type_scale(p: &Palette) -> El {
    let sample = |name: &str, font: TextStyle, words: String| {
        line_of(theme::S8)
            .child(fixed(words, font, p.text))
            .child(mono(p, name))
    };
    let sizes = [
        ("SIZE_DISPLAY", theme::SIZE_DISPLAY),
        ("SIZE_TITLE", theme::SIZE_TITLE),
        ("SIZE_SECTION", theme::SIZE_SECTION),
        ("SIZE_BODY", theme::SIZE_BODY),
        ("SIZE_CAPTION", theme::SIZE_CAPTION),
    ];
    let rows = sizes
        .map(|(name, size)| {
            sample(
                name,
                theme::regular(size),
                format!("The quick brown fox — {size}pt"),
            )
        })
        .into_iter()
        .chain([sample(
            "semibold",
            theme::semibold(theme::SIZE_BODY),
            "Semibold carries emphasis; there is no medium.".to_string(),
        )]);
    section(p, "Type scale", rows)
}

fn spacing(p: &Palette) -> El {
    let scale = [
        theme::S1,
        theme::S2,
        theme::S4,
        theme::S6,
        theme::S8,
        theme::S12,
        theme::S16,
        theme::S20,
        theme::S24,
    ];
    let bars = scale.map(|px| {
        line_of(theme::S8)
            .child(el().size(px * 4.0, 10.0).radius(2.0).fill(p.accent))
            .child(mono(p, format!("{px}px")))
    });
    let presets =
        [Density::Compact, Density::Standard, Density::Spacious].map(tokens::Spacing::for_density);
    let steps = |s: &tokens::Spacing| {
        [
            s.space_none,
            s.space_xxxs,
            s.space_xxs,
            s.space_xs,
            s.space_s,
            s.space_m,
            s.space_l,
            s.space_xl,
            s.space_xxl,
            s.space_xxxl,
        ]
    };
    let names = [
        "none", "xxxs", "xxs", "xs", "s", "m", "l", "xl", "xxl", "xxxl",
    ];
    let density = names.iter().enumerate().map(|(i, name)| {
        line_of(0.0).child(cell(70.0, mono(p, *name))).children(
            presets
                .iter()
                .map(|s| cell(80.0, mono(p, steps(s)[i].to_string()))),
        )
    });
    let head = line_of(0.0).children(
        ["step", "compact", "standard", "spacious"]
            .iter()
            .zip([70.0, 80.0, 80.0, 80.0])
            .map(|(t, w)| cell(w, mono(p, *t))),
    );
    let rows = bars
        .into_iter()
        .chain([
            caption(p, "The density presets (cosmic-theme shape)").pt(theme::S8),
            head,
        ])
        .chain(density);
    section(p, "Spacing", rows)
}

fn shape(p: &Palette) -> El {
    let tile = |radius: f32| {
        el().size(56.0, 32.0)
            .radius(radius)
            .fill(p.widget)
            .border(1.0, p.line)
    };
    let presets = [
        Roundness::Round,
        Roundness::SlightlyRound,
        Roundness::Square,
    ]
    .map(|r| {
        tile(f32::from(
            tokens::CornerRadii::for_roundness(r).radius_s[0] as u8,
        ))
    });
    section(
        p,
        "Shape and elevation",
        [
            caption(p, "Radii: control 5, container 10, popover 12"),
            line_of(theme::S8).children(
                [
                    theme::RADIUS_CONTROL,
                    theme::RADIUS_CONTAINER,
                    theme::RADIUS_POPOVER,
                ]
                .map(tile),
            ),
            caption(p, "Corner presets: round, slightly round, square").pt(theme::S8),
            line_of(theme::S8).children(presets),
            caption(
                p,
                "Elevation: this card carries the first elevated shadow; menus use the modal set.",
            )
            .pt(theme::S8),
        ],
    )
}

fn motion(p: &Palette) -> El {
    let rows = [
        (
            "DURATION_HOVER",
            theme::DURATION_HOVER,
            "row washes and button fades",
        ),
        (
            "DURATION_PAYOFF",
            theme::DURATION_PAYOFF,
            "the all-clear check appearing",
        ),
        (
            "DURATION_SIDEBAR",
            theme::DURATION_SIDEBAR,
            "the sidebar sliding",
        ),
    ]
    .map(|(name, value, used_by)| {
        line_of(theme::S8)
            .child(mono(p, format!("{name} = {value}s")))
            .child(caption(p, used_by))
    });
    section(p, "Motion", rows)
}

fn icons(p: &Palette) -> El {
    let rows = Icon::ALL.iter().map(|which| {
        line_of(theme::S12)
            .children(
                [theme::SIZE_CAPTION, theme::SIZE_BODY, theme::SIZE_SECTION]
                    .map(|size| cell(16.0, icon(*which, size, p.text))),
            )
            .child(mono(p, which.lucide_name()))
    });
    section(p, "Icons", rows)
}

fn components(p: &Palette, k: &Kit, state: &GalleryState) -> El {
    let nothing = |_: &mut Model, _: &mut rune::Tx| {};
    let toggle = |label: &str, on: bool, flip: fn(&mut GalleryState)| {
        Switch::new(on)
            .key(label)
            .label(label)
            .hide_label()
            .track_on_color(p.accent)
            .on_toggle(move |m: &mut Model| {
                if let Some(gallery) = &mut m.local.gallery {
                    flip(gallery);
                }
            })
            .build(k)
    };
    let dots =
        [Dot::Ok, Dot::Warn, Dot::Err, Dot::Missing, Dot::Disabled].map(|dot| status_dot(p, dot));
    section(
        p,
        "Components",
        [
            caption(p, "buttons — rest, accent, disabled, ghost"),
            line_of(theme::S8)
                .child(button(
                    p,
                    "Rest",
                    "Gallery rest button",
                    None,
                    true,
                    nothing,
                ))
                .child(button(
                    p,
                    "Filled",
                    "Gallery filled button",
                    Some(p.accent),
                    true,
                    nothing,
                ))
                .child(button(
                    p,
                    "Disabled",
                    "Gallery disabled button",
                    None,
                    false,
                    nothing,
                ))
                .child(ghost(
                    p,
                    "Ghost action",
                    "Gallery ghost button",
                    p.info,
                    true,
                    nothing,
                )),
            caption(p, "toggle — on, off").pt(theme::S8),
            line_of(theme::S8)
                .child(toggle("Gallery toggle on", state.demo_toggle_on, |g| {
                    g.demo_toggle_on = !g.demo_toggle_on
                }))
                .child(toggle("Gallery toggle off", state.demo_toggle_off, |g| {
                    g.demo_toggle_off = !g.demo_toggle_off
                })),
            caption(p, "chips — one tinted pill per status role").pt(theme::S8),
            line_of(theme::S8).children([
                chip("ok", p.ok),
                chip("warn", p.warn),
                chip("error", p.err),
                chip("info", p.info),
                chip("accent", p.accent),
            ]),
            caption(p, "status marks — ok, warn, error, missing, disabled").pt(theme::S8),
            line_of(theme::S8).children(dots),
        ],
    )
}
