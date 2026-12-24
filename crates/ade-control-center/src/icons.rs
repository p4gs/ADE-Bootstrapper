//! Lucide icons (ISC, see assets/icons/LICENSE.txt) as Rune SVG bodies, generated from
//! lucide-static 0.544.0. Core decides WHICH icon a thing gets
//! (`ade_core::gui::views::Icon`); this is the only place a name becomes a drawing. The match is
//! exhaustive, so a new core variant without an icon fails to compile.

use ade_core::gui::views::Icon;
use rune::{Color, El};

/// An icon at `size` points in `color`. Decorative: the control that holds it carries the label.
pub fn icon(which: Icon, size: f32, color: Color) -> El {
    rune::icon(art(which), size).color(color).a11y_hidden()
}

macro_rules! lucide {
    ($name:literal, $body:literal) => {{
        static ART: rune::Icon = rune::Icon::svg(
            $name,
            concat!(
                r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">"#,
                $body,
                "</svg>"
            ),
        );
        &ART
    }};
}

/// The drawing for an icon.
#[rustfmt::skip]
pub fn art(which: Icon) -> &'static rune::Icon {
    match which {
        Icon::LayoutDashboard => lucide!("layout-dashboard", r#"<rect width="7" height="9" x="3" y="3" rx="1" /><rect width="7" height="5" x="14" y="3" rx="1" /><rect width="7" height="9" x="14" y="12" rx="1" /><rect width="7" height="5" x="3" y="16" rx="1" />"#),
        Icon::ShieldCheck => lucide!("shield-check", r#"<path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z" /><path d="m9 12 2 2 4-4" />"#),
        Icon::KeyRound => lucide!("key-round", r#"<path d="M2.586 17.414A2 2 0 0 0 2 18.828V21a1 1 0 0 0 1 1h3a1 1 0 0 0 1-1v-1a1 1 0 0 1 1-1h1a1 1 0 0 0 1-1v-1a1 1 0 0 1 1-1h.172a2 2 0 0 0 1.414-.586l.814-.814a6.5 6.5 0 1 0-4-4z" /><circle cx="16.5" cy="7.5" r=".5" fill="currentColor" />"#),
        Icon::GitCommitHorizontal => lucide!("git-commit-horizontal", r#"<circle cx="12" cy="12" r="3" /><line x1="3" x2="9" y1="12" y2="12" /><line x1="15" x2="21" y1="12" y2="12" />"#),
        Icon::PackageSearch => lucide!("package-search", r#"<path d="M21 10V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l2-1.14" /><path d="m7.5 4.27 9 5.15" /><polyline points="3.29 7 12 12 20.71 7" /><line x1="12" x2="12" y1="22" y2="12" /><circle cx="18.5" cy="15.5" r="2.5" /><path d="M20.27 17.27 22 19" />"#),
        Icon::PackageCheck => lucide!("package-check", r#"<path d="m16 16 2 2 4-4" /><path d="M21 10V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l2-1.14" /><path d="m7.5 4.27 9 5.15" /><polyline points="3.29 7 12 12 20.71 7" /><line x1="12" x2="12" y1="22" y2="12" />"#),
        Icon::Container => lucide!("container", r#"<path d="M22 7.7c0-.6-.4-1.2-.8-1.5l-6.3-3.9a1.72 1.72 0 0 0-1.7 0l-10.3 6c-.5.2-.9.8-.9 1.4v6.6c0 .5.4 1.2.8 1.5l6.3 3.9a1.72 1.72 0 0 0 1.7 0l10.3-6c.5-.3.9-1 .9-1.5Z" /><path d="M10 21.9V14L2.1 9.1" /><path d="m10 14 11.9-6.9" /><path d="M14 19.8v-8.1" /><path d="M18 17.5V9.4" />"#),
        Icon::Brush => lucide!("brush", r#"<path d="m11 10 3 3" /><path d="M6.5 21A3.5 3.5 0 1 0 3 17.5a2.62 2.62 0 0 1-.708 1.792A1 1 0 0 0 3 21z" /><path d="M9.969 17.031 21.378 5.624a1 1 0 0 0-3.002-3.002L6.967 14.031" />"#),
        Icon::Gauge => lucide!("gauge", r#"<path d="m12 14 4-4" /><path d="M3.34 19a10 10 0 1 1 17.32 0" />"#),
        Icon::BookOpen => lucide!("book-open", r#"<path d="M12 7v14" /><path d="M3 18a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h5a4 4 0 0 1 4 4 4 4 0 0 1 4-4h5a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1h-6a3 3 0 0 0-3 3 3 3 0 0 0-3-3z" />"#),
        Icon::SearchCode => lucide!("search-code", r#"<path d="m13 13.5 2-2.5-2-2.5" /><path d="m21 21-4.3-4.3" /><path d="M9 8.5 7 11l2 2.5" /><circle cx="11" cy="11" r="8" />"#),
        Icon::Terminal => lucide!("terminal", r#"<path d="M12 19h8" /><path d="m4 17 6-6-6-6" />"#),
        Icon::FolderKanban => lucide!("folder-kanban", r#"<path d="M4 20h16a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.93a2 2 0 0 1-1.66-.9l-.82-1.2A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13c0 1.1.9 2 2 2Z" /><path d="M8 10v4" /><path d="M12 10v2" /><path d="M16 10v6" />"#),
        Icon::Activity => lucide!("activity", r#"<path d="M22 12h-2.48a2 2 0 0 0-1.93 1.46l-2.35 8.36a.25.25 0 0 1-.48 0L9.24 2.18a.25.25 0 0 0-.48 0l-2.35 8.36A2 2 0 0 1 4.49 12H2" />"#),
        Icon::Settings => lucide!("settings", r#"<path d="M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915" /><circle cx="12" cy="12" r="3" />"#),
        Icon::RefreshCw => lucide!("refresh-cw", r#"<path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8" /><path d="M21 3v5h-5" /><path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16" /><path d="M8 16H3v5" />"#),
        Icon::CloudDownload => lucide!("cloud-download", r#"<path d="M12 13v8l-4-4" /><path d="m12 21 4-4" /><path d="M4.393 15.269A7 7 0 1 1 15.71 8h1.79a4.5 4.5 0 0 1 2.436 8.284" />"#),
        Icon::PanelLeft => lucide!("panel-left", r#"<rect width="18" height="18" x="3" y="3" rx="2" /><path d="M9 3v18" />"#),
        Icon::Search => lucide!("search", r#"<path d="m21 21-4.34-4.34" /><circle cx="11" cy="11" r="8" />"#),
        Icon::Check => lucide!("check", r#"<path d="M20 6 9 17l-5-5" />"#),
        Icon::TriangleAlert => lucide!("triangle-alert", r#"<path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3" /><path d="M12 9v4" /><path d="M12 17h.01" />"#),
        Icon::CircleAlert => lucide!("circle-alert", r#"<circle cx="12" cy="12" r="10" /><line x1="12" x2="12" y1="8" y2="12" /><line x1="12" x2="12.01" y1="16" y2="16" />"#),
        Icon::Circle => lucide!("circle", r#"<circle cx="12" cy="12" r="10" />"#),
        Icon::CircleDashed => lucide!("circle-dashed", r#"<path d="M10.1 2.182a10 10 0 0 1 3.8 0" /><path d="M13.9 21.818a10 10 0 0 1-3.8 0" /><path d="M17.609 3.721a10 10 0 0 1 2.69 2.7" /><path d="M2.182 13.9a10 10 0 0 1 0-3.8" /><path d="M20.279 17.609a10 10 0 0 1-2.7 2.69" /><path d="M21.818 10.1a10 10 0 0 1 0 3.8" /><path d="M3.721 6.391a10 10 0 0 1 2.7-2.69" /><path d="M6.391 20.279a10 10 0 0 1-2.69-2.7" />"#),
        Icon::CircleOff => lucide!("circle-off", r#"<path d="m2 2 20 20" /><path d="M8.35 2.69A10 10 0 0 1 21.3 15.65" /><path d="M19.08 19.08A10 10 0 1 1 4.92 4.92" />"#),
        Icon::ChevronRight => lucide!("chevron-right", r#"<path d="m9 18 6-6-6-6" />"#),
        Icon::Ellipsis => lucide!("ellipsis", r#"<circle cx="12" cy="12" r="1" /><circle cx="19" cy="12" r="1" /><circle cx="5" cy="12" r="1" />"#),
        Icon::Copy => lucide!("copy", r#"<rect width="14" height="14" x="8" y="8" rx="2" ry="2" /><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2" />"#),
        Icon::Play => lucide!("play", r#"<path d="M5 5a2 2 0 0 1 3.008-1.728l11.997 6.998a2 2 0 0 1 .003 3.458l-12 7A2 2 0 0 1 5 19z" />"#),
        Icon::Trash2 => lucide!("trash-2", r#"<path d="M10 11v6" /><path d="M14 11v6" /><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6" /><path d="M3 6h18" /><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2" />"#),
        Icon::X => lucide!("x", r#"<path d="M18 6 6 18" /><path d="m6 6 12 12" />"#),
        Icon::Minus => lucide!("minus", r#"<path d="M5 12h14" />"#),
        Icon::ExternalLink => lucide!("external-link", r#"<path d="M15 3h6v6" /><path d="M10 14 21 3" /><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6" />"#),
        Icon::Info => lucide!("info", r#"<circle cx="12" cy="12" r="10" /><path d="M12 16v-4" /><path d="M12 8h.01" />"#),
        Icon::Clock => lucide!("clock", r#"<path d="M12 6v6l4 2" /><circle cx="12" cy="12" r="10" />"#),
        Icon::SquareTerminal => lucide!("square-terminal", r#"<path d="m7 11 2-2-2-2" /><path d="M11 13h4" /><rect width="18" height="18" x="3" y="3" rx="2" ry="2" />"#),
        Icon::RotateCw => lucide!("rotate-cw", r#"<path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8" /><path d="M21 3v5h-5" />"#),
        Icon::CircleArrowUp => lucide!("circle-arrow-up", r#"<circle cx="12" cy="12" r="10" /><path d="m16 12-4-4-4 4" /><path d="M12 16V8" />"#),
        Icon::Power => lucide!("power", r#"<path d="M12 2v10" /><path d="M18.4 6.6a9 9 0 1 1-12.77.04" />"#),
        Icon::PowerOff => lucide!("power-off", r#"<path d="M18.36 6.64A9 9 0 0 1 20.77 15" /><path d="M6.16 6.16a9 9 0 1 0 12.68 12.68" /><path d="M12 2v4" /><path d="m2 2 20 20" />"#),
        Icon::Save => lucide!("save", r#"<path d="M15.2 3a2 2 0 0 1 1.4.6l3.8 3.8a2 2 0 0 1 .6 1.4V19a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z" /><path d="M17 21v-7a1 1 0 0 0-1-1H8a1 1 0 0 0-1 1v7" /><path d="M7 3v4a1 1 0 0 0 1 1h7" />"#),
        Icon::Eraser => lucide!("eraser", r#"<path d="M21 21H8a2 2 0 0 1-1.42-.587l-3.994-3.999a2 2 0 0 1 0-2.828l10-10a2 2 0 0 1 2.829 0l5.999 6a2 2 0 0 1 0 2.828L12.834 21" /><path d="m5.082 11.09 8.828 8.828" />"#),
        Icon::ListFilter => lucide!("list-filter", r#"<path d="M2 5h20" /><path d="M6 12h12" /><path d="M9 19h6" />"#),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every icon core can name has a drawing with a view box Rune accepts, under its own name.
    #[test]
    fn every_icon_has_a_drawable_body() {
        for which in Icon::ALL {
            let art = art(which);
            assert_eq!(art.name, which.lucide_name());
            assert_eq!(art.view_box(), Some([0.0, 0.0, 24.0, 24.0]), "{}", art.name);
        }
    }
}
