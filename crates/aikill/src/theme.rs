//! Design Tokens (`design/README.md`'s Design Tokens table) as ratatui `Color::Rgb`, with a
//! 16-color ANSI fallback for terminals without truecolor support.
//!
//! Truecolor detection: `COLORTERM=truecolor|24bit` (the de facto terminal-emulator convention;
//! the design doc requires *a* detection mechanism but doesn't specify one). Without it, tokens
//! fall back to the terminal's own named ANSI-16 palette rather than an approximated dark/light
//! emulation — the terminal's own theme is a better guess than ours at that point.

use aikill_core::{AgentId, Kind, Risk};
use ratatui::style::Color;

use crate::config::{Accent, Theme as ThemeMode};

/// Whether the terminal has advertised truecolor support.
pub fn truecolor_supported() -> bool {
    std::env::var("COLORTERM")
        .map(|v| v == "truecolor" || v == "24bit")
        .unwrap_or(false)
}

fn c(truecolor: bool, rgb: (u8, u8, u8), fallback: Color) -> Color {
    if truecolor {
        Color::Rgb(rgb.0, rgb.1, rgb.2)
    } else {
        fallback
    }
}

/// The full token set for one theme/truecolor combination, per `design/README.md`'s Design
/// Tokens table.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg: Color,
    pub panel: Color,
    pub panel_alt: Color,
    pub fg: Color,
    pub dim: Color,
    pub faint: Color,
    pub border: Color,
    pub sel: Color,
    pub sel_fg: Color,
    pub good: Color,
    pub warn: Color,
    pub bad: Color,
    pub info: Color,
    pub header_bg: Color,
    pub accent: Color,
}

impl Palette {
    pub fn new(theme: ThemeMode, accent: Accent) -> Self {
        let t = truecolor_supported();
        match theme {
            ThemeMode::Dark => Palette {
                bg: c(t, (0x10, 0x10, 0x13), Color::Black),
                panel: c(t, (0x16, 0x16, 0x1b), Color::Black),
                panel_alt: c(t, (0x1c, 0x1c, 0x23), Color::DarkGray),
                fg: c(t, (0xd7, 0xd7, 0xdc), Color::White),
                dim: c(t, (0x8b, 0x8b, 0x95), Color::Gray),
                faint: c(t, (0x5b, 0x5b, 0x65), Color::DarkGray),
                border: c(t, (0x2c, 0x2c, 0x35), Color::DarkGray),
                sel: c(t, (0x23, 0x23, 0x2e), Color::DarkGray),
                sel_fg: c(t, (0xf0, 0xf0, 0xf5), Color::White),
                good: c(t, (0x84, 0xd4, 0x8f), Color::Green),
                warn: c(t, (0xe3, 0xb6, 0x73), Color::Yellow),
                bad: c(t, (0xef, 0x8c, 0x7d), Color::Red),
                info: c(t, (0x7c, 0xc2, 0xe8), Color::Cyan),
                header_bg: c(t, (0x0b, 0x0b, 0x0e), Color::Black),
                accent: accent_color(accent, theme, t),
            },
            ThemeMode::Light => Palette {
                bg: c(t, (0xf4, 0xf1, 0xea), Color::White),
                panel: c(t, (0xfb, 0xf9, 0xf4), Color::White),
                panel_alt: c(t, (0xef, 0xec, 0xe4), Color::Gray),
                fg: c(t, (0x2c, 0x2a, 0x26), Color::Black),
                dim: c(t, (0x76, 0x72, 0x6a), Color::DarkGray),
                faint: c(t, (0xa8, 0xa3, 0x97), Color::Gray),
                border: c(t, (0xdd, 0xd8, 0xcc), Color::Gray),
                sel: c(t, (0xe8, 0xe3, 0xd6), Color::Gray),
                sel_fg: c(t, (0x1b, 0x1a, 0x17), Color::Black),
                good: c(t, (0x2f, 0x8a, 0x3f), Color::Green),
                warn: c(t, (0xa9, 0x70, 0x1a), Color::Yellow),
                bad: c(t, (0xcb, 0x53, 0x41), Color::Red),
                info: c(t, (0x2f, 0x76, 0xa8), Color::Cyan),
                header_bg: c(t, (0xeb, 0xe7, 0xdd), Color::Gray),
                accent: accent_color(accent, theme, t),
            },
        }
    }

    pub fn risk_color(&self, risk: Risk) -> Color {
        match risk {
            Risk::Safe => self.good,
            Risk::Review => self.warn,
            Risk::Keep => self.info,
        }
    }
}

fn accent_color(accent: Accent, theme: ThemeMode, truecolor: bool) -> Color {
    let (dark, light) = match accent {
        Accent::Indigo => ((0x93, 0xa4, 0xff), (0x51, 0x59, 0xd4)),
        Accent::Teal => ((0x5f, 0xd6, 0xbf), (0x1c, 0x96, 0x85)),
        Accent::Amber => ((0xe6, 0xb5, 0x52), (0xb0, 0x74, 0x14)),
    };
    let fallback = match accent {
        Accent::Indigo => Color::Blue,
        Accent::Teal => Color::Cyan,
        Accent::Amber => Color::Yellow,
    };
    match theme {
        ThemeMode::Dark => c(truecolor, dark, fallback),
        ThemeMode::Light => c(truecolor, light, fallback),
    }
}

pub fn accent_name(accent: Accent) -> &'static str {
    match accent {
        Accent::Indigo => "indigo",
        Accent::Teal => "teal",
        Accent::Amber => "amber",
    }
}

/// `[fg, bg]` per `design/README.md`'s Agent chip colors table. Truecolor only — the ANSI-16
/// fallback below cycles a fixed set of named colors by declared `AgentId` order, since 20
/// distinguishable hues don't fit in 16 named ANSI colors anyway (a deliberate degradation: full
/// distinguishability isn't achievable without truecolor, so the fallback favors "some color,
/// consistent per agent" over pixel-perfect distinguishability).
const ANSI_CHIP_FALLBACK: &[Color] = &[
    Color::Red,
    Color::Green,
    Color::Yellow,
    Color::Blue,
    Color::Magenta,
    Color::Cyan,
    Color::LightRed,
    Color::LightGreen,
    Color::LightYellow,
    Color::LightBlue,
    Color::LightMagenta,
    Color::LightCyan,
];

pub fn agent_chip(agent: AgentId, theme: ThemeMode, truecolor: bool) -> (Color, Color) {
    if !truecolor {
        let index = ALL_AGENTS.iter().position(|a| *a == agent).unwrap_or(0);
        let fallback = ANSI_CHIP_FALLBACK[index % ANSI_CHIP_FALLBACK.len()];
        return (Color::Black, fallback);
    }
    // (dark_fg, dark_bg, light_fg, light_bg), per the Agent chip colors table.
    type Rgb = (u8, u8, u8);
    let (dark_fg, dark_bg, light_fg, light_bg): (Rgb, Rgb, Rgb, Rgb) = match agent {
        AgentId::Claude => (
            (0xf0, 0xa4, 0x7c),
            (0x43, 0x21, 0x0f),
            (0xa5, 0x51, 0x2b),
            (0xf6, 0xdd, 0xcf),
        ),
        AgentId::Codex => (
            (0x7f, 0xd8, 0xc2),
            (0x0f, 0x3a, 0x32),
            (0x0b, 0x60, 0x52),
            (0xcf, 0xee, 0xe6),
        ),
        AgentId::Copilot => (
            (0x86, 0xb8, 0xec),
            (0x10, 0x31, 0x4f),
            (0x2d, 0x6b, 0xa3),
            (0xd6, 0xe7, 0xf6),
        ),
        AgentId::Cursor => (
            (0xc4, 0xa7, 0xf0),
            (0x2c, 0x1f, 0x47),
            (0x5d, 0x3a, 0xa0),
            (0xe7, 0xdd, 0xf6),
        ),
        AgentId::Gemini => (
            (0xf0, 0xc8, 0x79),
            (0x42, 0x33, 0x0c),
            (0x8a, 0x63, 0x10),
            (0xf3, 0xe7, 0xc4),
        ),
        AgentId::Aider => (
            (0x90, 0xd8, 0x90),
            (0x12, 0x3a, 0x1d),
            (0x2f, 0x8a, 0x3f),
            (0xd4, 0xee, 0xd9),
        ),
        AgentId::Continue => (
            (0xe8, 0xa6, 0xc5),
            (0x3d, 0x1b, 0x2d),
            (0x9c, 0x3a, 0x68),
            (0xf4, 0xd9, 0xe6),
        ),
        AgentId::Windsurf => (
            (0xa9, 0xb6, 0xc8),
            (0x24, 0x2a, 0x33),
            (0x4a, 0x56, 0x66),
            (0xdf, 0xe4, 0xea),
        ),
        AgentId::Amp => (
            (0xcb, 0xe8, 0x92),
            (0x33, 0x43, 0x14),
            (0x6b, 0x8d, 0x25),
            (0xe8, 0xf3, 0xd3),
        ),
        AgentId::Cline => (
            (0xe5, 0x92, 0xe8),
            (0x42, 0x14, 0x43),
            (0x8a, 0x25, 0x8d),
            (0xf2, 0xd3, 0xf3),
        ),
        AgentId::Zed => (
            (0x92, 0x96, 0xe8),
            (0x14, 0x16, 0x43),
            (0x25, 0x2b, 0x8d),
            (0xd3, 0xd4, 0xf3),
        ),
        AgentId::Goose => (
            (0xe8, 0x92, 0x97),
            (0x43, 0x14, 0x17),
            (0x8d, 0x25, 0x2c),
            (0xf3, 0xd3, 0xd5),
        ),
        AgentId::Opencode => (
            (0x92, 0xdc, 0xe8),
            (0x14, 0x3d, 0x43),
            (0x25, 0x7f, 0x8d),
            (0xd3, 0xef, 0xf3),
        ),
        AgentId::Junie => (
            (0x92, 0xe8, 0xb2),
            (0x14, 0x43, 0x25),
            (0x25, 0x8d, 0x4c),
            (0xd3, 0xf3, 0xdf),
        ),
        AgentId::Devin => (
            (0xe8, 0xe8, 0x92),
            (0x43, 0x43, 0x14),
            (0x8d, 0x8d, 0x25),
            (0xf3, 0xf3, 0xd3),
        ),
        AgentId::Droid => (
            (0xae, 0xe8, 0x92),
            (0x23, 0x43, 0x14),
            (0x48, 0x8d, 0x25),
            (0xde, 0xf3, 0xd3),
        ),
        AgentId::Rovodev => (
            (0xcd, 0x92, 0xe8),
            (0x34, 0x14, 0x43),
            (0x6c, 0x25, 0x8d),
            (0xe9, 0xd3, 0xf3),
        ),
        AgentId::Kilocode => (
            (0xe8, 0x92, 0xd2),
            (0x43, 0x14, 0x37),
            (0x8d, 0x25, 0x73),
            (0xf3, 0xd3, 0xeb),
        ),
        AgentId::Qwen => (
            (0xa1, 0x92, 0xe8),
            (0x1c, 0x14, 0x43),
            (0x38, 0x25, 0x8d),
            (0xd8, 0xd3, 0xf3),
        ),
        AgentId::Trae => (
            (0x92, 0xa9, 0xe8),
            (0x14, 0x20, 0x43),
            (0x25, 0x41, 0x8d),
            (0xd3, 0xdb, 0xf3),
        ),
    };
    match theme {
        ThemeMode::Dark => (
            Color::Rgb(dark_fg.0, dark_fg.1, dark_fg.2),
            Color::Rgb(dark_bg.0, dark_bg.1, dark_bg.2),
        ),
        ThemeMode::Light => (
            Color::Rgb(light_fg.0, light_fg.1, light_fg.2),
            Color::Rgb(light_bg.0, light_bg.1, light_bg.2),
        ),
    }
}

/// All 20 agents in `AgentId`'s declared order — mirrors `AppState::all_agent_ids()` without
/// depending on `aikill-core`'s adapter list (this module only needs the enum's own order).
const ALL_AGENTS: &[AgentId] = &[
    AgentId::Claude,
    AgentId::Codex,
    AgentId::Copilot,
    AgentId::Cursor,
    AgentId::Gemini,
    AgentId::Aider,
    AgentId::Continue,
    AgentId::Windsurf,
    AgentId::Amp,
    AgentId::Cline,
    AgentId::Zed,
    AgentId::Goose,
    AgentId::Opencode,
    AgentId::Junie,
    AgentId::Devin,
    AgentId::Droid,
    AgentId::Rovodev,
    AgentId::Kilocode,
    AgentId::Qwen,
    AgentId::Trae,
];

/// Human display name (`design/Aikill.dc.html`'s `AGENTS[...].name` table), distinct from
/// [`aikill_core::AgentId::as_str`]'s lowercase chip/id form (`claude`, `codex`, …) — Agent
/// split's sidebar and per-agent list title need the friendly form ("Claude Code",
/// "GitHub Copilot", …); nothing needed it before this ticket.
pub fn agent_display_name(agent: AgentId) -> &'static str {
    match agent {
        AgentId::Claude => "Claude Code",
        AgentId::Codex => "OpenAI Codex",
        AgentId::Copilot => "GitHub Copilot",
        AgentId::Cursor => "Cursor",
        AgentId::Gemini => "Gemini CLI",
        AgentId::Aider => "Aider",
        AgentId::Continue => "Continue",
        AgentId::Windsurf => "Windsurf",
        AgentId::Amp => "Amp",
        AgentId::Cline => "Cline",
        AgentId::Zed => "Zed",
        AgentId::Goose => "Goose",
        AgentId::Opencode => "opencode",
        AgentId::Junie => "Junie",
        AgentId::Devin => "Devin",
        AgentId::Droid => "Factory Droid",
        AgentId::Rovodev => "RovoDev",
        AgentId::Kilocode => "Kilo Code",
        AgentId::Qwen => "Qwen Code",
        AgentId::Trae => "Trae",
    }
}

pub fn kind_glyph(kind: Kind) -> char {
    match kind {
        Kind::Sessions => '≣',
        Kind::Cache => '◰',
        Kind::Logs => '⌇',
        Kind::Config => '⚙',
        Kind::Rules => '▤',
    }
}

pub fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Sessions => "sessions",
        Kind::Cache => "cache",
        Kind::Logs => "logs",
        Kind::Config => "config",
        Kind::Rules => "rules",
    }
}

pub fn risk_glyph(risk: Risk) -> char {
    match risk {
        Risk::Safe => '●',
        Risk::Review => '◐',
        Risk::Keep => '★',
    }
}

pub const SPINNER_FRAMES: &[char] = &['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];
