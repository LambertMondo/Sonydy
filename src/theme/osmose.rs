use super::{ThemePalette, rgba_u8};
use crate::models::ThemeId;

pub fn palette(theme: ThemeId, glass: f32) -> ThemePalette {
    let (base, panel, edge, ink, secondary, accent, on) = match theme {
        ThemeId::Graphite => (
            0x111214, 0x1b1c1f, 0x424347, 0xfafafb, 0xaaabb3, 0xff8946, 0x1a100a,
        ),
        ThemeId::Argent => (
            0xf0f2f5, 0xfbfcfd, 0xb6bac1, 0x16181d, 0x5c606c, 0x164fcc, 0xffffff,
        ),
        ThemeId::Minuit => (
            0x0b0d1b, 0x171a30, 0x414864, 0xfcfaff, 0xb0b5d0, 0xbba3ff, 0x160f28,
        ),
        _ => unreachable!("palette Osmose"),
    };
    let rgb = |n: u32| [(n >> 16) as u8, (n >> 8) as u8, n as u8];
    let color = |n| {
        let [r, g, b] = rgb(n);
        rgba_u8(r, g, b, 1.)
    };
    let dark = theme.is_dark();
    let mut p = if dark {
        super::creamy_darcula::palette(glass)
    } else {
        super::creamy_white::palette(glass)
    };
    p.window_bg_rgb = rgb(base);
    p.window_bg = color(base);
    p.titlebar_bg = p.window_bg;
    p.sidebar_bg = p.window_bg;
    p.surface_rgb = rgb(panel);
    p.surface = color(panel);
    p.surface_elevated = p.surface.opacity((glass + 0.1).clamp(0.82, 0.97));
    p.surface_subtle = p.window_bg;
    p.surface_hover = color(secondary).opacity(0.10);
    p.surface_active = color(secondary).opacity(0.18);
    p.border = color(edge).opacity(0.55);
    p.border_strong = color(edge);
    p.text_primary_rgb = rgb(ink);
    p.text_primary = color(ink);
    p.text_secondary_rgb = rgb(secondary);
    p.text_secondary = color(secondary);
    p.text_muted_rgb = rgb(secondary);
    p.text_muted = p.text_secondary;
    p.accent_rgb = rgb(accent);
    p.accent = color(accent);
    p.accent_contrast = color(on);
    p.accent_soft = p.accent.opacity(0.13);
    p.heart = p.accent;
    p.border_hover = p.accent.opacity(0.55);
    p.tinted_bg = p.accent.opacity(0.10);
    p.tinted_border = p.accent.opacity(0.38);
    p.ambient_rgb = rgb(accent);
    p.ambient_primary = p.accent.opacity(0.20);
    p.ambient_secondary = p.accent.opacity(0.08);
    p
}
