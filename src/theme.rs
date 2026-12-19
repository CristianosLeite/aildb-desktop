//! Warm minimalist theme palette and widget styles for `aildb-desktop`.

use iced::widget::{button, container, scrollable, text, text_input};
use iced::{Background, Border, Color, Shadow, Theme, Vector};

/// Color tokens for the warm dark and light palettes.
#[derive(Clone, Copy, Debug)]
pub struct Tokens {
    pub canvas: Color,
    pub sidebar: Color,
    pub surface: Color,
    pub surface_alt: Color,
    pub surface_hover: Color,
    pub border: Color,
    pub border_strong: Color,
    pub text: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_soft: Color,
    pub accent_text: Color,
    pub user_bubble: Color,
    pub success: Color,
    pub success_soft: Color,
    pub danger: Color,
    pub danger_soft: Color,
    pub shadow: Color,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}

const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::from_rgba(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a)
}

pub const DARK: Tokens = Tokens {
    canvas: rgb(0x1B, 0x1A, 0x18),
    sidebar: rgb(0x14, 0x13, 0x12),
    surface: rgb(0x24, 0x22, 0x1F),
    surface_alt: rgb(0x2B, 0x28, 0x24),
    surface_hover: rgb(0x31, 0x2E, 0x29),
    border: rgb(0x34, 0x31, 0x2C),
    border_strong: rgb(0x4A, 0x45, 0x3E),
    text: rgb(0xEE, 0xEC, 0xE7),
    text_secondary: rgb(0xA9, 0xA3, 0x9B),
    text_muted: rgb(0x76, 0x70, 0x68),
    accent: rgb(0xD9, 0x77, 0x57),
    accent_hover: rgb(0xE2, 0x87, 0x69),
    accent_soft: rgba(0xD9, 0x77, 0x57, 0.16),
    accent_text: rgb(0xFF, 0xFF, 0xFF),
    user_bubble: rgb(0x2A, 0x27, 0x23),
    success: rgb(0x6B, 0xBF, 0x8A),
    success_soft: rgba(0x6B, 0xBF, 0x8A, 0.14),
    danger: rgb(0xE0, 0x6C, 0x6C),
    danger_soft: rgba(0xE0, 0x6C, 0x6C, 0.14),
    shadow: rgba(0x00, 0x00, 0x00, 0.28),
};

pub const LIGHT: Tokens = Tokens {
    canvas: rgb(0xFA, 0xF9, 0xF5),
    sidebar: rgb(0xF2, 0xF0, 0xE8),
    surface: rgb(0xFF, 0xFF, 0xFF),
    surface_alt: rgb(0xF5, 0xF3, 0xEC),
    surface_hover: rgb(0xEA, 0xE6, 0xDC),
    border: rgb(0xE4, 0xDF, 0xD4),
    border_strong: rgb(0xCC, 0xC5, 0xB8),
    text: rgb(0x1C, 0x1B, 0x19),
    text_secondary: rgb(0x63, 0x5E, 0x56),
    text_muted: rgb(0x95, 0x8F, 0x86),
    accent: rgb(0xC6, 0x61, 0x3F),
    accent_hover: rgb(0xB4, 0x53, 0x33),
    accent_soft: rgba(0xC6, 0x61, 0x3F, 0.11),
    accent_text: rgb(0xFF, 0xFF, 0xFF),
    user_bubble: rgb(0xEE, 0xEB, 0xE2),
    success: rgb(0x2E, 0x7D, 0x52),
    success_soft: rgba(0x2E, 0x7D, 0x52, 0.11),
    danger: rgb(0xC2, 0x3B, 0x3B),
    danger_soft: rgba(0xC2, 0x3B, 0x3B, 0.10),
    shadow: rgba(0x1C, 0x1B, 0x19, 0.07),
};

pub fn tokens(light: bool) -> Tokens {
    if light { LIGHT } else { DARK }
}

pub fn tokens_of(theme: &Theme) -> Tokens {
    let bg = theme.palette().background;
    if bg.r > 0.5 { LIGHT } else { DARK }
}

/// Custom iced theme matching our warm dark or light palette.
pub fn iced_theme(light: bool) -> Theme {
    let t = tokens(light);
    let name = if light { "aildb Light" } else { "aildb Dark" };
    Theme::custom(
        name.to_string(),
        iced::theme::Palette {
            background: t.canvas,
            text: t.text,
            primary: t.accent,
            success: t.success,
            warning: t.accent,
            danger: t.danger,
        },
    )
}

// --- Containers ---

pub fn canvas_bg(theme: &Theme) -> container::Style {
    let t = tokens_of(theme);
    container::Style {
        background: Some(Background::Color(t.canvas)),
        text_color: Some(t.text),
        ..Default::default()
    }
}

pub fn sidebar(theme: &Theme) -> container::Style {
    let t = tokens_of(theme);
    container::Style {
        background: Some(Background::Color(t.sidebar)),
        text_color: Some(t.text),
        border: Border {
            color: t.border,
            width: 0.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

pub fn hairline(theme: &Theme) -> container::Style {
    let t = tokens_of(theme);
    container::Style {
        background: Some(Background::Color(t.border)),
        ..Default::default()
    }
}

pub fn composer(theme: &Theme) -> container::Style {
    let t = tokens_of(theme);
    container::Style {
        background: Some(Background::Color(t.surface)),
        text_color: Some(t.text),
        border: Border {
            color: t.border_strong,
            width: 1.0,
            radius: 18.0.into(),
        },
        shadow: Shadow {
            color: t.shadow,
            offset: Vector::new(0.0, 4.0),
            blur_radius: 16.0,
        },
        snap: true,
    }
}

pub fn card(theme: &Theme) -> container::Style {
    let t = tokens_of(theme);
    container::Style {
        background: Some(Background::Color(t.surface)),
        text_color: Some(t.text),
        border: Border {
            color: t.border,
            width: 1.0,
            radius: 12.0.into(),
        },
        ..Default::default()
    }
}

pub fn code_block(theme: &Theme) -> container::Style {
    let t = tokens_of(theme);
    container::Style {
        background: Some(Background::Color(t.surface_alt)),
        text_color: Some(t.text),
        border: Border {
            color: t.border,
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

pub fn preview_panel(theme: &Theme) -> container::Style {
    let t = tokens_of(theme);
    container::Style {
        background: Some(Background::Color(t.surface)),
        text_color: Some(t.text),
        border: Border {
            color: t.border,
            width: 1.0,
            radius: 14.0.into(),
        },
        ..Default::default()
    }
}

pub fn user_bubble(theme: &Theme) -> container::Style {
    let t = tokens_of(theme);
    container::Style {
        background: Some(Background::Color(t.user_bubble)),
        text_color: Some(t.text),
        border: Border {
            color: t.border,
            width: 1.0,
            radius: 16.0.into(),
        },
        ..Default::default()
    }
}

pub fn pill(theme: &Theme) -> container::Style {
    let t = tokens_of(theme);
    container::Style {
        background: Some(Background::Color(t.surface_alt)),
        text_color: Some(t.text_secondary),
        border: Border {
            color: t.border,
            width: 1.0,
            radius: 999.0.into(),
        },
        ..Default::default()
    }
}

/// A cell of the headings of a grid, which stay over its rows.
pub fn grid_head(theme: &Theme) -> container::Style {
    let t = tokens_of(theme);
    container::Style {
        background: Some(Background::Color(t.surface_alt)),
        text_color: Some(t.text_secondary),
        ..container::Style::default()
    }
}

/// A cell of a row of a grid that the record is of.
pub fn grid_marked(theme: &Theme) -> container::Style {
    let t = tokens_of(theme);
    container::Style {
        background: Some(Background::Color(t.accent_soft)),
        ..container::Style::default()
    }
}

pub fn accent_pill(theme: &Theme) -> container::Style {
    let t = tokens_of(theme);
    container::Style {
        background: Some(Background::Color(t.accent_soft)),
        text_color: Some(t.accent),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 999.0.into(),
        },
        ..Default::default()
    }
}

pub fn status_banner(theme: &Theme, kind: BannerKind) -> container::Style {
    let t = tokens_of(theme);
    let (bg, border, fg) = match kind {
        BannerKind::Neutral => (t.surface_alt, t.border, t.text_secondary),
        BannerKind::Success => (t.success_soft, Color::TRANSPARENT, t.success),
        BannerKind::Danger => (t.danger_soft, Color::TRANSPARENT, t.danger),
    };
    container::Style {
        background: Some(Background::Color(bg)),
        text_color: Some(fg),
        border: Border {
            color: border,
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

#[derive(Clone, Copy)]
pub enum BannerKind {
    Neutral,
    Success,
    Danger,
}

pub fn tooltip_box(theme: &Theme) -> container::Style {
    let t = tokens_of(theme);
    container::Style {
        background: Some(Background::Color(t.surface_alt)),
        text_color: Some(t.text),
        border: Border {
            color: t.border_strong,
            width: 1.0,
            radius: 6.0.into(),
        },
        shadow: Shadow {
            color: t.shadow,
            offset: Vector::new(0.0, 2.0),
            blur_radius: 8.0,
        },
        snap: true,
    }
}

// --- Buttons ---

pub fn accent_button(theme: &Theme, status: button::Status) -> button::Style {
    let t = tokens_of(theme);
    let bg = match status {
        button::Status::Active => t.accent,
        button::Status::Hovered => t.accent_hover,
        button::Status::Pressed => t.accent,
        button::Status::Disabled => t.surface_hover,
    };
    let fg = match status {
        button::Status::Disabled => t.text_muted,
        _ => t.accent_text,
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: fg,
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

pub fn secondary_button(theme: &Theme, status: button::Status) -> button::Style {
    let t = tokens_of(theme);
    let bg = match status {
        button::Status::Active => t.surface,
        button::Status::Hovered => t.surface_hover,
        button::Status::Pressed => t.surface_alt,
        button::Status::Disabled => t.surface_alt,
    };
    let fg = match status {
        button::Status::Disabled => t.text_muted,
        _ => t.text,
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: fg,
        border: Border {
            color: t.border,
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

pub fn chip_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let t = tokens_of(theme);
        let (bg, border, fg) = if active {
            (t.accent_soft, t.accent, t.accent)
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => {
                    (t.surface_hover, t.border_strong, t.text)
                }
                button::Status::Disabled => (Color::TRANSPARENT, t.border, t.text_muted),
                button::Status::Active => (t.surface_alt, t.border, t.text_secondary),
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border {
                color: border,
                width: 1.0,
                radius: 999.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn ghost_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let t = tokens_of(theme);
        let bg = if active {
            Some(Background::Color(t.surface_hover))
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => {
                    Some(Background::Color(t.surface_hover))
                }
                _ => None,
            }
        };
        let fg = match status {
            button::Status::Disabled => t.text_muted,
            button::Status::Hovered | button::Status::Pressed => t.text,
            button::Status::Active => {
                if active {
                    t.text
                } else {
                    t.text_secondary
                }
            }
        };
        button::Style {
            background: bg,
            text_color: fg,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn danger_ghost_button(theme: &Theme, status: button::Status) -> button::Style {
    let t = tokens_of(theme);
    let (bg, fg) = match status {
        button::Status::Hovered | button::Status::Pressed => {
            (Some(Background::Color(t.danger_soft)), t.danger)
        }
        button::Status::Disabled => (None, t.text_muted),
        button::Status::Active => (None, t.text_muted),
    };
    button::Style {
        background: bg,
        text_color: fg,
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

pub fn nav_item(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let t = tokens_of(theme);
        let bg = if active {
            Some(Background::Color(t.surface_hover))
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => {
                    Some(Background::Color(t.surface_alt))
                }
                _ => None,
            }
        };
        let fg = if active {
            t.text
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => t.text,
                _ => t.text_secondary,
            }
        };
        button::Style {
            background: bg,
            text_color: fg,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 9.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn result_card_button(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let t = tokens_of(theme);
        let bg = match status {
            button::Status::Hovered | button::Status::Pressed => t.surface_alt,
            _ => t.surface,
        };
        let border_color = if selected {
            t.accent
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => t.border_strong,
                _ => t.border,
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: t.text,
            border: Border {
                color: border_color,
                width: if selected { 1.5 } else { 1.0 },
                radius: 12.0.into(),
            },
            ..Default::default()
        }
    }
}

// --- Text inputs ---

pub fn composer_input(theme: &Theme, _status: text_input::Status) -> text_input::Style {
    let t = tokens_of(theme);
    text_input::Style {
        background: Background::Color(Color::TRANSPARENT),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 0.0.into(),
        },
        icon: t.text_muted,
        placeholder: t.text_muted,
        value: t.text,
        selection: t.accent_soft,
    }
}

pub fn field_input(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let t = tokens_of(theme);
    let border_color = match status {
        text_input::Status::Focused { .. } => t.accent,
        text_input::Status::Hovered => t.border_strong,
        _ => t.border,
    };
    text_input::Style {
        background: Background::Color(t.surface_alt),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 9.0.into(),
        },
        icon: t.text_muted,
        placeholder: t.text_muted,
        value: t.text,
        selection: t.accent_soft,
    }
}

// --- Text & Scrollable ---

pub fn muted_text(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(tokens_of(theme).text_muted),
    }
}

pub fn secondary_text(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(tokens_of(theme).text_secondary),
    }
}

pub fn accent_text(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(tokens_of(theme).accent),
    }
}

pub fn success_text(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(tokens_of(theme).success),
    }
}

pub fn danger_text(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(tokens_of(theme).danger),
    }
}

pub fn subtle_scrollable(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let mut style = scrollable::default(theme, status);
    let t = tokens_of(theme);
    let scroller_color = match status {
        scrollable::Status::Hovered { .. } | scrollable::Status::Dragged { .. } => t.border_strong,
        _ => t.border,
    };
    style.vertical_rail.background = None;
    style.vertical_rail.border = Border::default();
    style.vertical_rail.scroller.background = Background::Color(scroller_color);
    style.vertical_rail.scroller.border = Border {
        color: Color::TRANSPARENT,
        width: 0.0,
        radius: 999.0.into(),
    };
    style.horizontal_rail.background = None;
    style.horizontal_rail.border = Border::default();
    style.horizontal_rail.scroller.background = Background::Color(scroller_color);
    style.horizontal_rail.scroller.border = Border {
        color: Color::TRANSPARENT,
        width: 0.0,
        radius: 999.0.into(),
    };
    style
}
