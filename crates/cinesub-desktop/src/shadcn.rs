use crate::settings::{AccentColor, AppSettings, ThemeMode};
use crate::shortcuts::studio_button_shortcut;
use cinesub_core::translate::TargetLanguage;
use std::collections::BTreeMap;
use rune::tok::motion;
use rune::{Color, Cursor, El, Spring, col, el, hairline, row, text};

fn srgb_to_linear(u: u8) -> f32 {
    let c = u as f32 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

pub fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color {
        r: srgb_to_linear(r),
        g: srgb_to_linear(g),
        b: srgb_to_linear(b),
        a: 1.0,
    }
}

pub fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color {
        r: srgb_to_linear(r),
        g: srgb_to_linear(g),
        b: srgb_to_linear(b),
        a,
    }
}

/// Authentic shadcn/ui Design Token Palette + Dynamic Scale
#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct Palette {
    pub is_light: bool,
    pub scale: f32,
    pub cue_font_size: f32,
    pub studio_controls: bool,
    pub reveal_shortcuts: bool,
    pub studio_key_overrides: BTreeMap<String, String>,
    pub urdu_translation: bool,
    pub r_sm: f32,
    pub r_md: f32,

    // Surfaces (shadcn/ui CSS vars equivalent)
    pub bg: Color,          // --background
    pub sidebar: Color,     // --sidebar-background
    pub card: Color,        // --card
    pub popover: Color,     // --popover / elevated
    pub muted: Color,       // --muted / --secondary
    pub hover: Color,       // --accent (hover fill)
    pub selected: Color,    // active row fill
    pub input_bg: Color,    // input interior

    // Borders
    pub border: Color,      // --border
    pub border_strong: Color,
    pub ring: Color,        // --ring (focus ring)

    // Foregrounds
    pub fg: Color,          // --foreground
    pub fg_secondary: Color,
    pub fg_muted: Color,    // --muted-foreground

    // Primary button (shadcn --primary / --primary-foreground)
    pub primary: Color,
    pub primary_hover: Color,
    pub primary_fg: Color,

    // Accent highlights (active badges, pills, indicators, progress)
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_fg: Color,
    pub accent_soft: Color,
    pub accent_border: Color,

    // Semantic colors
    pub success: Color,
    pub success_soft: Color,
    pub success_border: Color,
    pub warning: Color,
    pub warning_soft: Color,
    pub warning_border: Color,
    pub info: Color,
    pub info_soft: Color,
    pub info_border: Color,
    pub destructive: Color,
    pub destructive_soft: Color,
    pub destructive_border: Color,
    pub destructive_fg: Color,

    // Switch
    pub switch_off: Color,
    pub switch_knob: Color,
}

impl Palette {
    pub fn from_settings(s: &AppSettings) -> Self {
        let scale = s.text_scale.clamp(0.80, 1.50);
        let cue_font_size = s.cue_font_size.clamp(11.0, 22.0);
        let r_sm = s.corner_radius.clamp(0.0, 10.0);
        let r_md = (r_sm + if r_sm > 0.0 { 1.0 } else { 0.0 }).min(12.0);
        let is_light = s.theme.is_light();

        let (accent, accent_hover, accent_fg, accent_soft, accent_border) = match (s.accent, is_light) {
            (AccentColor::Zinc, false) => (
                rgb(250, 250, 250),
                rgb(228, 228, 231),
                rgb(9, 9, 11),
                rgba(250, 250, 250, 0.10),
                rgba(250, 250, 250, 0.28),
            ),
            (AccentColor::Zinc, true) => (
                rgb(24, 24, 27),
                rgb(39, 39, 42),
                rgb(250, 250, 250),
                rgba(24, 24, 27, 0.08),
                rgba(24, 24, 27, 0.26),
            ),
            (AccentColor::Indigo, false) => (
                rgb(99, 102, 241),
                rgb(129, 140, 248),
                rgb(255, 255, 255),
                rgba(99, 102, 241, 0.14),
                rgba(99, 102, 241, 0.42),
            ),
            (AccentColor::Indigo, true) => (
                rgb(79, 70, 229),
                rgb(67, 56, 202),
                rgb(255, 255, 255),
                rgba(79, 70, 229, 0.10),
                rgba(79, 70, 229, 0.34),
            ),
            (AccentColor::Violet, false) => (
                rgb(139, 92, 246),
                rgb(167, 139, 250),
                rgb(255, 255, 255),
                rgba(139, 92, 246, 0.15),
                rgba(139, 92, 246, 0.42),
            ),
            (AccentColor::Violet, true) => (
                rgb(124, 58, 237),
                rgb(109, 40, 217),
                rgb(255, 255, 255),
                rgba(124, 58, 237, 0.10),
                rgba(124, 58, 237, 0.34),
            ),
            (AccentColor::Emerald, false) => (
                rgb(16, 185, 129),
                rgb(52, 211, 153),
                rgb(6, 20, 14),
                rgba(16, 185, 129, 0.14),
                rgba(16, 185, 129, 0.40),
            ),
            (AccentColor::Emerald, true) => (
                rgb(5, 150, 105),
                rgb(4, 120, 87),
                rgb(255, 255, 255),
                rgba(5, 150, 105, 0.10),
                rgba(5, 150, 105, 0.34),
            ),
            (AccentColor::Amber, false) => (
                rgb(245, 158, 11),
                rgb(251, 191, 36),
                rgb(18, 12, 4),
                rgba(245, 158, 11, 0.14),
                rgba(245, 158, 11, 0.42),
            ),
            (AccentColor::Amber, true) => (
                rgb(217, 119, 6),
                rgb(180, 83, 9),
                rgb(255, 255, 255),
                rgba(217, 119, 6, 0.11),
                rgba(217, 119, 6, 0.35),
            ),
            (AccentColor::Rose, false) => (
                rgb(244, 63, 94),
                rgb(251, 113, 133),
                rgb(255, 255, 255),
                rgba(244, 63, 94, 0.14),
                rgba(244, 63, 94, 0.42),
            ),
            (AccentColor::Rose, true) => (
                rgb(225, 29, 72),
                rgb(190, 18, 60),
                rgb(255, 255, 255),
                rgba(225, 29, 72, 0.10),
                rgba(225, 29, 72, 0.34),
            ),
        };

        match s.theme {
            ThemeMode::ZincDark => Self {
                is_light: false,
                scale,
                cue_font_size,
                studio_controls: false,
                reveal_shortcuts: false,
                studio_key_overrides: BTreeMap::new(),
                urdu_translation: s.target_lang == TargetLanguage::Urdu,
                r_sm,
                r_md,
                bg: rgb(10, 11, 15),
                sidebar: rgb(13, 14, 19),
                card: rgb(17, 19, 25),
                popover: rgb(23, 25, 33),
                muted: rgb(25, 28, 36),
                hover: rgb(32, 36, 46),
                selected: rgb(28, 32, 43),
                input_bg: rgb(12, 13, 18),
                border: rgb(34, 38, 49),
                border_strong: rgb(56, 62, 78),
                ring: accent,
                fg: rgb(248, 250, 252),
                fg_secondary: rgb(163, 171, 186),
                fg_muted: rgb(113, 122, 140),
                primary: if s.accent == AccentColor::Zinc {
                    rgb(250, 250, 250)
                } else {
                    accent
                },
                primary_hover: if s.accent == AccentColor::Zinc {
                    rgb(228, 228, 231)
                } else {
                    accent_hover
                },
                primary_fg: if s.accent == AccentColor::Zinc {
                    rgb(9, 9, 11)
                } else {
                    accent_fg
                },
                accent,
                accent_hover,
                accent_fg,
                accent_soft,
                accent_border,
                success: rgb(52, 211, 153),
                success_soft: rgba(16, 185, 129, 0.13),
                success_border: rgba(16, 185, 129, 0.34),
                warning: rgb(251, 191, 36),
                warning_soft: rgba(245, 158, 11, 0.13),
                warning_border: rgba(245, 158, 11, 0.35),
                info: rgb(56, 189, 248),
                info_soft: rgba(56, 189, 248, 0.12),
                info_border: rgba(56, 189, 248, 0.34),
                destructive: rgb(248, 113, 113),
                destructive_soft: rgba(239, 68, 68, 0.13),
                destructive_border: rgba(239, 68, 68, 0.36),
                destructive_fg: rgb(255, 255, 255),
                switch_off: rgb(42, 46, 58),
                switch_knob: rgb(250, 250, 250),
            },
            ThemeMode::OledBlack => Self {
                is_light: false,
                scale,
                cue_font_size,
                studio_controls: false,
                reveal_shortcuts: false,
                studio_key_overrides: BTreeMap::new(),
                urdu_translation: s.target_lang == TargetLanguage::Urdu,
                r_sm,
                r_md,
                bg: rgb(0, 0, 0),
                sidebar: rgb(7, 7, 10),
                card: rgb(12, 13, 17),
                popover: rgb(18, 20, 25),
                muted: rgb(20, 22, 28),
                hover: rgb(28, 30, 38),
                selected: rgb(24, 26, 34),
                input_bg: rgb(7, 8, 11),
                border: rgb(32, 34, 42),
                border_strong: rgb(54, 58, 68),
                ring: accent,
                fg: rgb(250, 250, 250),
                fg_secondary: rgb(161, 166, 178),
                fg_muted: rgb(112, 118, 132),
                primary: if s.accent == AccentColor::Zinc {
                    rgb(250, 250, 250)
                } else {
                    accent
                },
                primary_hover: if s.accent == AccentColor::Zinc {
                    rgb(228, 228, 231)
                } else {
                    accent_hover
                },
                primary_fg: if s.accent == AccentColor::Zinc {
                    rgb(9, 9, 11)
                } else {
                    accent_fg
                },
                accent,
                accent_hover,
                accent_fg,
                accent_soft,
                accent_border,
                success: rgb(52, 211, 153),
                success_soft: rgba(16, 185, 129, 0.14),
                success_border: rgba(16, 185, 129, 0.36),
                warning: rgb(251, 191, 36),
                warning_soft: rgba(245, 158, 11, 0.14),
                warning_border: rgba(245, 158, 11, 0.36),
                info: rgb(56, 189, 248),
                info_soft: rgba(56, 189, 248, 0.13),
                info_border: rgba(56, 189, 248, 0.36),
                destructive: rgb(248, 113, 113),
                destructive_soft: rgba(239, 68, 68, 0.14),
                destructive_border: rgba(239, 68, 68, 0.38),
                destructive_fg: rgb(255, 255, 255),
                switch_off: rgb(36, 38, 46),
                switch_knob: rgb(250, 250, 250),
            },
            ThemeMode::CrispLight => Self {
                is_light: true,
                scale,
                cue_font_size,
                studio_controls: false,
                reveal_shortcuts: false,
                studio_key_overrides: BTreeMap::new(),
                urdu_translation: s.target_lang == TargetLanguage::Urdu,
                r_sm,
                r_md,
                bg: rgb(245, 246, 250),
                sidebar: rgb(239, 241, 246),
                card: rgb(255, 255, 255),
                popover: rgb(255, 255, 255),
                muted: rgb(238, 240, 245),
                hover: rgb(229, 232, 240),
                selected: rgb(232, 236, 246),
                input_bg: rgb(249, 250, 252),
                border: rgb(224, 228, 236),
                border_strong: rgb(198, 204, 216),
                ring: accent,
                fg: rgb(15, 23, 42),
                fg_secondary: rgb(71, 85, 105),
                fg_muted: rgb(100, 116, 139),
                primary: if s.accent == AccentColor::Zinc {
                    rgb(24, 24, 27)
                } else {
                    accent
                },
                primary_hover: if s.accent == AccentColor::Zinc {
                    rgb(39, 39, 42)
                } else {
                    accent_hover
                },
                primary_fg: rgb(255, 255, 255),
                accent,
                accent_hover,
                accent_fg,
                accent_soft,
                accent_border,
                success: rgb(5, 150, 105),
                success_soft: rgba(16, 185, 129, 0.10),
                success_border: rgba(5, 150, 105, 0.32),
                warning: rgb(180, 83, 9),
                warning_soft: rgba(245, 158, 11, 0.13),
                warning_border: rgba(217, 119, 6, 0.35),
                info: rgb(2, 132, 199),
                info_soft: rgba(14, 165, 233, 0.10),
                info_border: rgba(2, 132, 199, 0.32),
                destructive: rgb(220, 38, 38),
                destructive_soft: rgba(239, 68, 68, 0.09),
                destructive_border: rgba(220, 38, 38, 0.30),
                destructive_fg: rgb(255, 255, 255),
                switch_off: rgb(203, 213, 225),
                switch_knob: rgb(255, 255, 255),
            },
        }
    }

    pub fn accent_swatch(accent: AccentColor) -> Color {
        match accent {
            AccentColor::Zinc => rgb(161, 161, 170),
            AccentColor::Indigo => rgb(99, 102, 241),
            AccentColor::Violet => rgb(139, 92, 246),
            AccentColor::Emerald => rgb(16, 185, 129),
            AccentColor::Amber => rgb(245, 158, 11),
            AccentColor::Rose => rgb(244, 63, 94),
        }
    }

    /// Scales a base font size by the user's dynamic zoom factor
    pub fn fs(&self, base: f32) -> f32 {
        (base * self.scale).clamp(9.0, 34.0)
    }

    /// Gently scales control heights so scaled text never clips
    pub fn sz(&self, base: f32) -> f32 {
        base * (1.0 + (self.scale - 1.0) * 0.65)
    }

    pub fn font_kpi(&self) -> rune::tok::TextStyle {
        rune::tok::TextStyle::new(self.fs(22.0), 700.0)
    }
    pub fn font_h1(&self) -> rune::tok::TextStyle {
        rune::tok::TextStyle::new(self.fs(18.0), 600.0)
    }
    pub fn font_h2(&self) -> rune::tok::TextStyle {
        rune::tok::TextStyle::new(self.fs(14.5), 600.0)
    }
    pub fn font_brand(&self) -> rune::tok::TextStyle {
        rune::tok::TextStyle::new(self.fs(13.5), 700.0)
    }
    pub fn font_cue(&self) -> rune::tok::TextStyle {
        rune::tok::TextStyle::new(self.fs(self.cue_font_size + 1.5), 400.0)
    }
    pub fn translation_font_for(
        &self,
        mut style: rune::tok::TextStyle,
        sample_text: Option<&str>,
    ) -> rune::tok::TextStyle {
        let is_rtl = sample_text.map_or(self.urdu_translation, |t| {
            let trimmed = t.trim();
            if trimmed.is_empty() {
                self.urdu_translation
            } else {
                trimmed.chars().any(|c| {
                    matches!(
                        c,
                        '\u{0600}'..='\u{06FF}'
                            | '\u{0750}'..='\u{077F}'
                            | '\u{08A0}'..='\u{08FF}'
                            | '\u{FB50}'..='\u{FDFF}'
                            | '\u{FE70}'..='\u{FEFF}'
                    )
                })
            }
        });
        if self.urdu_translation && is_rtl {
            // Jameel Noori Nastaleeq renders ~40% visually smaller than Latin at the same pt size.
            let boosted = (style.size * 1.58).clamp(16.0, 44.0);
            style.size = boosted;
            style.line_height = (boosted * 1.55).round();
            style.family(rune::tok::Family::Named(
                "Jameel Noori Nastaleeq, Noto Nastaliq Urdu, Noto Naskh Arabic, Inter",
            ))
        } else {
            style
        }
    }
    pub fn font_body(&self) -> rune::tok::TextStyle {
        rune::tok::TextStyle::new(self.fs(13.0), 400.0)
    }
    pub fn font_label(&self) -> rune::tok::TextStyle {
        rune::tok::TextStyle::new(self.fs(12.5), 500.0)
    }
    pub fn font_small(&self) -> rune::tok::TextStyle {
        rune::tok::TextStyle::new(self.fs(11.5), 500.0)
    }
    pub fn font_micro(&self) -> rune::tok::TextStyle {
        rune::tok::TextStyle::new(self.fs(10.5), 600.0)
    }
    pub fn font_mono(&self) -> rune::tok::TextStyle {
        rune::tok::TextStyle::new(self.fs(11.5), 500.0).mono()
    }
    pub fn font_mono_sm(&self) -> rune::tok::TextStyle {
        rune::tok::TextStyle::new(self.fs(11.0), 500.0).mono()
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum BtnVariant {
    Primary,
    Secondary,
    Outline,
    Ghost,
    Destructive,
    AccentSoft,
    Disabled,
}

#[allow(dead_code)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum BadgeVariant {
    Default,
    Secondary,
    Outline,
    Success,
    Warning,
    Info,
    Destructive,
    Accent,
}

/// Decorate Studio controls without changing toolbar widths when Ctrl is held.
pub fn studio_control(p: &Palette, button: El, key: &str) -> El {
    if !p.studio_controls {
        return button;
    }
    let Some((title, default_key, action)) = studio_button_shortcut(key) else {
        return button;
    };
    let shortcut = p.studio_key_overrides.get(action).map_or(default_key, String::as_str);
    studio_control_hint(p, button, key, title, shortcut)
}

fn studio_control_hint(p: &Palette, button: El, key: &str, title: &str, shortcut: &str) -> El {
    let button = button.help(title).help_keys([shortcut]).help_above();
    if !p.reveal_shortcuts {
        return button;
    }

    let compact = shortcut.replace("Ctrl+", "⌃").replace("Alt+", "⎇").replace("Shift+", "⇧");
    button.child(
        el().key("shortcut-hint")
            .anchored(key, rune::Side::Top, rune::Align::Center, -3.0)
            .px(3.0)
            .py(1.0)
            .radius(3.0)
            .fill(p.popover)
            .border(1.0, p.accent_border)
            .child(text(compact).font(rune::tok::TextStyle::new(10.0, 600.0)).color(p.fg)),
    )
}

pub fn button(p: &Palette, key: impl Into<String>, label: impl Into<String>, variant: BtnVariant) -> El {
    button_sized(p, key, label, variant, p.sz(34.0), 13.0, p.font_label())
}

pub fn button_sm(p: &Palette, key: impl Into<String>, label: impl Into<String>, variant: BtnVariant) -> El {
    button_sized(p, key, label, variant, p.sz(29.0), 10.0, p.font_small())
}

/// Primary/standard button with an integrated sleek keyboard shortcut keycap hint.
pub fn button_kbd(
    p: &Palette,
    key: impl Into<String>,
    label: impl Into<String>,
    shortcut: &str,
    variant: BtnVariant,
) -> El {
    if p.studio_controls || shortcut.is_empty() || p.scale >= 1.38 {
        return button(p, key, label, variant);
    }
    button_sized_kbd(p, key, label, shortcut, variant, p.sz(34.0), 12.0, p.font_label())
}

/// Compact toolbar/action button with an integrated sleek keyboard shortcut hint
/// (automatically hides the keycap at high UI zoom `>= 125%` so toolbars never crowd).
pub fn button_sm_kbd(
    p: &Palette,
    key: impl Into<String>,
    label: impl Into<String>,
    shortcut: &str,
    variant: BtnVariant,
) -> El {
    if p.studio_controls || shortcut.is_empty() || p.scale >= 1.25 {
        return button_sm(p, key, label, variant);
    }
    button_sized_kbd(p, key, label, shortcut, variant, p.sz(29.0), 8.0, p.font_small())
}

fn button_sized_kbd(
    p: &Palette,
    key: impl Into<String>,
    label: impl Into<String>,
    shortcut: &str,
    variant: BtnVariant,
    height: f32,
    pad_x: f32,
    font: rune::tok::TextStyle,
) -> El {
    let (fill, hover, border, fg, cursor) = match variant {
        BtnVariant::Primary => (
            p.primary,
            p.primary_hover,
            None,
            p.primary_fg,
            Cursor::Pointer,
        ),
        BtnVariant::Secondary => (
            p.muted,
            p.hover,
            Some(p.border),
            p.fg,
            Cursor::Pointer,
        ),
        BtnVariant::Outline => (
            p.card,
            p.hover,
            Some(p.border),
            p.fg,
            Cursor::Pointer,
        ),
        BtnVariant::Ghost => (
            Color::TRANSPARENT,
            p.hover,
            None,
            p.fg_secondary,
            Cursor::Pointer,
        ),
        BtnVariant::Destructive => (
            p.destructive_soft,
            p.destructive_soft,
            Some(p.destructive_border),
            p.destructive,
            Cursor::Pointer,
        ),
        BtnVariant::AccentSoft => (
            p.accent_soft,
            p.accent_soft,
            Some(p.accent_border),
            p.accent,
            Cursor::Pointer,
        ),
        BtnVariant::Disabled => (
            p.muted,
            p.muted,
            Some(p.border),
            p.fg_muted,
            Cursor::NotAllowed,
        ),
    };

    let (cap_bg, cap_fg) = if variant == BtnVariant::Primary {
        (rgba(255, 255, 255, 0.16), p.primary_fg)
    } else if variant == BtnVariant::AccentSoft {
        (rgba(99, 102, 241, 0.14), p.accent)
    } else if variant == BtnVariant::Destructive {
        (rgba(239, 68, 68, 0.14), p.destructive)
    } else {
        (
            if p.is_light {
                rgba(15, 23, 42, 0.06)
            } else {
                rgba(255, 255, 255, 0.06)
            },
            p.fg_muted,
        )
    };

    let mut out = row()
        .key(key.into())
        .h(height)
        .px(pad_x)
        .gap(5.0)
        .radius(p.r_sm)
        .center()
        .cursor(cursor)
        .fill(fill)
        .hover_fill(hover)
        .press_scale(if variant == BtnVariant::Disabled { 1.0 } else { 0.98 })
        .motion(motion::SNAPPY)
        .child(text(label.into()).font(font).color(fg))
        .child(
            el().px(4.0)
                .py(1.0)
                .radius(2.0)
                .fill(cap_bg)
                .child(text(shortcut).font(p.font_micro()).color(cap_fg)),
        );

    if let Some(bc) = border {
        out = out.border(1.0, bc);
    }
    out
}

pub fn kbd_sm(p: &Palette, label: &str) -> El {
    el()
        .h(p.sz(17.0))
        .px(4.0)
        .radius(2.0)
        .center()
        .fill(if p.is_light {
            rgba(15, 23, 42, 0.06)
        } else {
            rgba(255, 255, 255, 0.06)
        })
        .border(1.0, p.border)
        .child(text(label).font(p.font_micro()).color(p.fg_muted))
}

fn button_sized(
    p: &Palette,
    key: impl Into<String>,
    label: impl Into<String>,
    variant: BtnVariant,
    height: f32,
    pad_x: f32,
    font: rune::tok::TextStyle,
) -> El {
    let (fill, hover, border, fg, cursor) = match variant {
        BtnVariant::Primary => (
            p.primary,
            p.primary_hover,
            None,
            p.primary_fg,
            Cursor::Pointer,
        ),
        BtnVariant::Secondary => (
            p.muted,
            p.hover,
            Some(p.border),
            p.fg,
            Cursor::Pointer,
        ),
        BtnVariant::Outline => (
            p.card,
            p.hover,
            Some(p.border),
            p.fg,
            Cursor::Pointer,
        ),
        BtnVariant::Ghost => (
            Color::TRANSPARENT,
            p.hover,
            None,
            p.fg_secondary,
            Cursor::Pointer,
        ),
        BtnVariant::Destructive => (
            p.destructive_soft,
            p.destructive_soft,
            Some(p.destructive_border),
            p.destructive,
            Cursor::Pointer,
        ),
        BtnVariant::AccentSoft => (
            p.accent_soft,
            p.accent_soft,
            Some(p.accent_border),
            p.accent,
            Cursor::Pointer,
        ),
        BtnVariant::Disabled => (
            p.muted,
            p.muted,
            Some(p.border),
            p.fg_muted,
            Cursor::NotAllowed,
        ),
    };

    let key = key.into();
    let mut out = el()
        .key(key.clone())
        .h(height)
        .px(pad_x)
        .radius(p.r_sm)
        .center()
        .cursor(cursor)
        .fill(fill)
        .hover_fill(hover)
        .press_scale(if variant == BtnVariant::Disabled { 1.0 } else { 0.98 })
        .motion(motion::SNAPPY)
        .child(text(label.into()).font(font).color(fg));

    if let Some(bc) = border {
        out = out.border(1.0, bc);
    }
    studio_control(p, out, &key)
}

pub fn badge(p: &Palette, label: impl Into<String>, variant: BadgeVariant) -> El {
    let (fill, border, fg) = match variant {
        BadgeVariant::Default => (p.primary, None, p.primary_fg),
        BadgeVariant::Secondary => (p.muted, Some(p.border), p.fg_secondary),
        BadgeVariant::Outline => (Color::TRANSPARENT, Some(p.border), p.fg_secondary),
        BadgeVariant::Success => (p.success_soft, Some(p.success_border), p.success),
        BadgeVariant::Warning => (p.warning_soft, Some(p.warning_border), p.warning),
        BadgeVariant::Info => (p.info_soft, Some(p.info_border), p.info),
        BadgeVariant::Destructive => (p.destructive_soft, Some(p.destructive_border), p.destructive),
        BadgeVariant::Accent => (p.accent_soft, Some(p.accent_border), p.accent),
    };

    let mut out = el()
        .h(p.sz(20.0))
        .px(6.0)
        .radius(p.r_sm)
        .center()
        .fill(fill)
        .child(text(label.into()).font(p.font_micro()).color(fg));

    if let Some(bc) = border {
        out = out.border(1.0, bc);
    }
    out
}

#[allow(dead_code)]
pub fn kbd(p: &Palette, label: &str) -> El {
    el()
        .h(p.sz(20.0))
        .px(6.0)
        .radius(p.r_sm.min(2.0))
        .center()
        .fill(p.muted)
        .border(1.0, p.border)
        .child(text(label).font(p.font_mono_sm()).color(p.fg_secondary))
}

pub fn card(p: &Palette, key: impl Into<String>) -> El {
    col()
        .key(key.into())
        .w_full()
        .radius(p.r_md)
        .fill(p.card)
        .border(1.0, p.border)
}

pub fn card_padded(p: &Palette, key: impl Into<String>, pad: f32) -> El {
    card(p, key).padding(pad).gap(10.0)
}

pub fn card_header(p: &Palette, title: &str, description: &str) -> El {
    let mut c = col()
        .w_full()
        .gap(2.0)
        .child(text(title).font(p.font_h2()).color(p.fg));
    if !description.is_empty() {
        c = c.child(
            text(description)
                .font(p.font_small())
                .color(p.fg_muted)
                .w_full()
                .wrap(),
        );
    }
    c
}

pub fn switch_pill(p: &Palette, key: impl Into<String>, on: bool) -> El {
    let w = 34.0;
    let h = 19.0;
    let knob_size = 13.0;
    let track_fill = if on { p.primary } else { p.switch_off };
    let knob_fill = if on && !p.is_light && p.primary.r > 0.85 && p.primary.g > 0.85 {
        rgb(9, 9, 11)
    } else {
        p.switch_knob
    };

    let knob = el()
        .w(knob_size)
        .h(knob_size)
        .radius(p.r_sm.min(4.0))
        .fill(knob_fill)
        .motion(Spring::new(0.22, 0.25));

    let mut track = row()
        .key(key.into())
        .w(w)
        .h(h)
        .px(3.0)
        .center_y()
        .radius(p.r_sm.min(5.0))
        .cursor(Cursor::Pointer)
        .fill(track_fill)
        .motion(motion::SNAPPY);

    if on {
        track = track.child(rune::spacer()).child(knob);
    } else {
        track = track.child(knob).child(rune::spacer());
    }
    track
}

pub fn setting_row(
    p: &Palette,
    key: impl Into<String>,
    title: &str,
    description: &str,
    control: El,
) -> El {
    let mut left = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(2.0)
        .child(text(title).font(p.font_label()).color(p.fg));
    if !description.is_empty() {
        left = left.child(
            text(description)
                .font(p.font_small())
                .color(p.fg_muted)
                .w_full()
                .wrap(),
        );
    }

    col()
        .key(key.into())
        .w_full()
        .child(
            row()
                .w_full()
                .py(9.0)
                .px(2.0)
                .gap(16.0)
                .center_y()
                .justify_between()
                .child(left)
                .child(control),
        )
        .child(hairline(p.border).w_full())
}

pub fn page_header(
    p: &Palette,
    title: &str,
    subtitle: &str,
    actions: Option<El>,
) -> El {
    let mut left = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(3.0)
        .child(text(title).font(p.font_h1()).color(p.fg));
    if !subtitle.is_empty() {
        left = left.child(
            text(subtitle)
                .font(p.font_small())
                .color(p.fg_muted)
                .w_full()
                .wrap(),
        );
    }

    let mut header = row()
        .w_full()
        .pb(4.0)
        .gap(12.0)
        .center_y()
        .justify_between()
        .child(left);
    if let Some(act) = actions {
        header = header.child(act);
    }
    header
}

pub fn kpi_card(
    p: &Palette,
    key: impl Into<String>,
    label: &str,
    value: impl Into<String>,
    sub: impl Into<String>,
) -> El {
    card_padded(p, key, 15.0)
        .grow(1.0)
        .min_w(0.0)
        .gap(5.0)
        .child(text(label).font(p.font_micro()).color(p.fg_muted))
        .child(text(value.into()).font(p.font_kpi()).color(p.fg))
        .child(text(sub.into()).font(p.font_small()).color(p.fg_secondary))
}

/// Responsive 0..1 progress bar that adapts cleanly to any container width.
pub fn progress_bar(p: &Palette, fraction: f32, fill_color: Color, height: f32) -> El {
    let clamped = fraction.clamp(0.0, 1.0);
    let r = 2.0;
    let filled = clamped.max(0.001);
    let rem = (1.0 - filled).max(0.0);

    let mut bar = row()
        .w_full()
        .h(height)
        .radius(r)
        .fill(p.muted)
        .clip_rounded(r)
        .child(
            el().grow(filled)
                .h(height)
                .radius(r)
                .fill(fill_color)
                .motion(Spring::new(0.32, 0.25)),
        );
    if rem > 0.001 {
        bar = bar.child(el().grow(rem).h(height));
    }
    bar
}

pub fn alert(
    p: &Palette,
    key: impl Into<String>,
    title: &str,
    message: impl Into<String>,
    variant: BadgeVariant,
) -> El {
    let (fill, border, accent) = match variant {
        BadgeVariant::Destructive => (p.destructive_soft, p.destructive_border, p.destructive),
        BadgeVariant::Success => (p.success_soft, p.success_border, p.success),
        BadgeVariant::Warning => (p.warning_soft, p.warning_border, p.warning),
        BadgeVariant::Info => (p.info_soft, p.info_border, p.info),
        _ => (p.accent_soft, p.accent_border, p.accent),
    };

    let mut box_el = row()
        .key(key.into())
        .w_full()
        .px(12.0)
        .py(8.0)
        .gap(8.0)
        .center_y()
        .radius(p.r_sm)
        .fill(fill)
        .border(1.0, border);
    if !title.is_empty() {
        box_el = box_el.child(text(title).font(p.font_label()).color(accent));
    }
    box_el.child(
        text(message.into())
            .font(p.font_small())
            .color(p.fg)
            .grow(1.0)
            .min_w(0.0)
            .wrap(),
    )
}

pub fn separator(p: &Palette) -> El {
    hairline(p.border).w_full()
}

#[allow(dead_code)]
pub fn v_separator(p: &Palette) -> El {
    el().w(1.0).h_full().fill(p.border)
}

/// Interactive draggable vertical panel splitter (6px grab zone, crisp 1px rail that lights up on hover/drag).
pub fn v_splitter(p: &Palette, key: impl Into<String>, active: bool) -> El {
    let rail_w = if active { 2.0 } else { 1.0 };
    let rail_col = if active { p.accent } else { p.border };
    el().key(key.into())
        .w(6.0)
        .h_full()
        .center()
        .cursor(Cursor::ResizeColumn)
        .fill(if active { p.accent_soft } else { Color::TRANSPARENT })
        .hover_fill(p.accent_soft)
        .child(el().w(rail_w).h_full().fill(rail_col))
}

/// Interactive draggable horizontal panel splitter (6px grab zone, crisp 1px rail that lights up on hover/drag).
pub fn h_splitter(p: &Palette, key: impl Into<String>, active: bool) -> El {
    let rail_h = if active { 2.0 } else { 1.0 };
    let rail_col = if active { p.accent } else { p.border };
    el().key(key.into())
        .w_full()
        .h(6.0)
        .center()
        .cursor(Cursor::ResizeRow)
        .fill(if active { p.accent_soft } else { Color::TRANSPARENT })
        .hover_fill(p.accent_soft)
        .child(el().w_full().h(rail_h).fill(rail_col))
}

pub fn section_label(p: &Palette, title: &str) -> El {
    text(title).font(p.font_micro()).color(p.fg_muted)
}

/// Flat commercial-grade inspector row (Figma / Linear / Premiere style: zero nested card borders).
pub fn inspector_row(
    p: &Palette,
    key: impl Into<String>,
    title: &str,
    hint: &str,
    control: El,
) -> El {
    let mut left = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(1.0)
        .child(text(title).font(p.font_small()).color(p.fg));
    if !hint.is_empty() {
        left = left.child(text(hint).font(p.font_micro()).color(p.fg_muted));
    }

    row()
        .key(key.into())
        .w_full()
        .py(4.0)
        .gap(10.0)
        .center_y()
        .justify_between()
        .child(left)
        .child(control)
}

/// Clean inspector group header with optional right meta text.
pub fn inspector_header(p: &Palette, title: &str, right: Option<El>) -> El {
    let mut r = row()
        .w_full()
        .pt(4.0)
        .pb(2.0)
        .center_y()
        .justify_between()
        .child(text(title).font(p.font_micro()).color(p.fg_muted));
    if let Some(el_r) = right {
        r = r.child(el_r);
    }
    r
}
