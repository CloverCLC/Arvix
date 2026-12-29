//! Colour palette (from Argus' theme.json), fonts and theme switching.

use gpui::{App, FontFallbacks, FontFeatures, Hsla, SharedString, Window, rgb};
use gpui_component::{Theme, ThemeMode};
use std::sync::{
    Arc, OnceLock,
    atomic::{AtomicU8, Ordering},
};

pub fn hex(c: u32) -> Hsla {
    rgb(c).into()
}

#[derive(Clone, Copy)]
pub struct Pal {
    pub dark: bool,
    pub bg: Hsla,
    pub panel: Hsla,
    pub line: Hsla,
    pub ink: Hsla,
    pub muted: Hsla,
    pub accent: Hsla,
    pub on_accent: Hsla,
    pub link: Hsla,
    pub income: Hsla,
    pub expense: Hsla,
    pub refund: Hsla,
    pub purple: Hsla,
    pub blue: Hsla,
    pub danger: Hsla,
    pub on_danger: Hsla,
    pub hover: Hsla,
    pub hover_strong: Hsla,
    pub track: Hsla,
    pub control: Hsla,
    pub heat: [[Hsla; 6]; 2],
}

/// Argus `resources/theme.json`, with its translucent layers flattened onto
/// the window background. Income is red and expense green, as Chinese
/// statements show them; `heat` holds the expense and income ramps.
pub fn pal(dark: bool) -> Pal {
    let h = |a: [u32; 6]| a.map(hex);
    if dark {
        Pal {
            dark,
            bg: hex(0x202020),
            panel: hex(0x282828),
            line: hex(0x383838),
            ink: hex(0xf1f2f6),
            muted: hex(0xa9adbb),
            accent: hex(0x4cc2ff),
            on_accent: hex(0x00213b),
            link: hex(0x4cc2ff),
            income: hex(0xff6b6b),
            expense: hex(0x4fd18b),
            refund: hex(0xf4b446),
            purple: hex(0x9b8cff),
            blue: hex(0x46cff4),
            danger: hex(0xc42b1c),
            on_danger: hex(0xffffff),
            hover: hex(0x313131),
            hover_strong: hex(0x3a3a3a),
            track: hex(0x2c2c2c),
            control: hex(0x2f2f2f),
            heat: [
                h([0x303234, 0x22402f, 0x1c553c, 0x186b4a, 0x1a8258, 0x22a06b]),
                h([0x303234, 0x482a2a, 0x633130, 0x873a36, 0xb0443d, 0xd9534a]),
            ],
        }
    } else {
        Pal {
            dark,
            bg: hex(0xf3f3f3),
            panel: hex(0xfafafa),
            line: hex(0xe3e3e3),
            ink: hex(0x1b1c22),
            muted: hex(0x5b5f6d),
            accent: hex(0x0067c0),
            on_accent: hex(0xffffff),
            link: hex(0x0067c0),
            income: hex(0xd13438),
            expense: hex(0x1f9d55),
            refund: hex(0xc27a00),
            purple: hex(0x6a52ec),
            blue: hex(0x0a8bbd),
            danger: hex(0xc42b1c),
            on_danger: hex(0xffffff),
            hover: hex(0xececec),
            hover_strong: hex(0xe4e4e4),
            track: hex(0xf0f0f0),
            control: hex(0xffffff),
            heat: [
                h([0xf0f0f0, 0xdcf1e3, 0xb4e2c4, 0x79c998, 0x1f9d55, 0x15703c]),
                h([0xf0f0f0, 0xfbe3e1, 0xf5bdb8, 0xec8a82, 0xd13438, 0xa4262c]),
            ],
        }
    }
}

pub const SERIES: [u32; 7] = [
    0x069fdb, 0x8a77ef, 0xdf992b, 0x0bb771, 0xec5480, 0x517be0, 0x97a4b8,
];

struct Fonts {
    sans: SharedString,
    display: SharedString,
}

static FONTS: OnceLock<Fonts> = OnceLock::new();

/// Picks the first installed family of each Argus font list.
pub fn init_fonts(cx: &App) {
    let names = cx.text_system().all_font_names();
    let pick = |list: &[&'static str]| -> SharedString {
        list.iter()
            .find(|f| names.iter().any(|n| n == *f))
            .copied()
            .unwrap_or("Segoe UI")
            .into()
    };
    FONTS.get_or_init(|| Fonts {
        sans: pick(&["Segoe UI Variable Text", "Segoe UI"]),
        display: pick(&["Segoe UI Variable Display", "Segoe UI"]),
    });
}

pub fn sans() -> SharedString {
    FONTS.get().map_or("Segoe UI".into(), |f| f.sans.clone())
}

pub fn display() -> SharedString {
    FONTS.get().map_or("Segoe UI".into(), |f| f.display.clone())
}

/// Chinese falls back through these; left to DirectWrite, an English system
/// locale renders it in the Japanese Yu Gothic UI.
pub fn fallbacks() -> FontFallbacks {
    FontFallbacks::from_fonts(vec![
        "Microsoft YaHei UI".into(),
        "Microsoft YaHei".into(),
        "SimHei".into(),
    ])
}

/// Equal-width digits, so amounts line up in columns.
pub fn tabular() -> FontFeatures {
    FontFeatures(Arc::new(vec![("tnum".into(), 1)]))
}

static FONT: AtomicU8 = AtomicU8::new(13);

pub fn font() -> f32 {
    FONT.load(Ordering::Relaxed) as f32
}

pub fn set_font(size: u8) {
    FONT.store(size.clamp(12, 16), Ordering::Relaxed);
}

/// Styles the gpui-component widgets (inputs, buttons, menus, tooltips,
/// scrollbars) with the palette, the way Argus does.
pub fn apply(dark: bool, window: &mut Window, cx: &mut App) {
    Theme::change(
        if dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        },
        Some(window),
        cx,
    );
    let p = pal(dark);
    let theme = Theme::global_mut(cx);
    let mut tokens = theme.semantic_tokens();
    let c = &mut tokens.colors;
    c.background = p.bg;
    c.foreground = p.ink;
    c.surface = p.panel;
    c.surface_foreground = p.ink;
    c.primary = p.accent;
    c.primary_foreground = p.on_accent;
    c.secondary = p.control;
    c.secondary_foreground = p.ink;
    c.muted = p.track;
    c.muted_foreground = p.muted;
    c.accent = p.hover;
    c.accent_foreground = p.ink;
    c.destructive = p.danger;
    c.destructive_foreground = p.on_danger;
    c.border = p.line;
    c.input = p.line;
    c.ring = p.accent;
    tokens.typography.md.size = gpui::px(font());
    tokens.typography.sans = sans();
    theme.apply_semantic_tokens(&tokens);
    theme.colors.list_hover = p.hover;
    theme.colors.danger = p.danger;
    theme.colors.danger_hover = p.danger;
    theme.colors.danger_active = p.danger.opacity(0.9);
    theme.colors.danger_foreground = p.on_danger;
    theme.tokens = theme.colors.into();
    Theme::sync_base(cx);
}

#[derive(Clone, Copy, PartialEq)]
pub enum Appearance {
    System,
    Light,
    Dark,
}

impl Appearance {
    pub const ALL: [Self; 3] = [Self::System, Self::Light, Self::Dark];

    pub fn key(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::System => crate::lang::tr("跟随系统", "跟隨系統", "System"),
            Self::Light => crate::lang::tr("浅色", "淺色", "Light"),
            Self::Dark => crate::lang::tr("深色", "深色", "Dark"),
        }
    }

    pub fn parse(s: &str) -> Self {
        match s.trim() {
            "light" => Self::Light,
            "dark" => Self::Dark,
            _ => Self::System,
        }
    }

    pub fn is_dark(self, window: &Window) -> bool {
        match self {
            Self::System => matches!(
                window.appearance(),
                gpui::WindowAppearance::Dark | gpui::WindowAppearance::VibrantDark
            ),
            Self::Light => false,
            Self::Dark => true,
        }
    }
}
