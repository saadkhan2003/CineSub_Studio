use crate::settings::{AccentColor, AppSettings, ThemeMode};
use crate::shortcuts::studio_button_shortcut;
use crate::ui::icons::{Icon, icon_el};
use rune::tok::motion;
use rune::{Color, Cursor, El, Spring, col, el, hairline, row, text};
use std::collections::BTreeMap;
use vellum_core::translate::TargetLanguage;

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
    pub bg: Color,       // --background
    pub sidebar: Color,  // --sidebar-background
    pub card: Color,     // --card
    pub popover: Color,  // --popover / elevated
    pub muted: Color,    // --muted / --secondary
    pub hover: Color,    // --accent (hover fill)
    pub selected: Color, // active row fill
    pub input_bg: Color, // input interior

    // Borders
    pub border: Color, // --border
    pub border_strong: Color,
    pub ring: Color, // --ring (focus ring)

    // Foregrounds
    pub fg: Color, // --foreground
    pub fg_secondary: Color,
    pub fg_muted: Color, // --muted-foreground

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
        // Authentic Google Material Design 3 shape scale: 8–10px controls/chips, 16px cards, full-pill primary CTAs
        let r_sm = s.corner_radius.max(8.0).clamp(8.0, 12.0);
        let r_md = (r_sm + 6.0).clamp(14.0, 20.0);
        let is_light = s.theme.is_light();

        // Authentic Google Material 3 tonal color seeds (Google Blue default)
        let (accent, accent_hover, accent_fg, accent_soft, accent_border) =
            match (s.accent, is_light) {
                (AccentColor::Zinc, false) => (
                    rgb(227, 227, 227),
                    rgb(245, 245, 245),
                    rgb(19, 19, 20),
                    rgba(227, 227, 227, 0.12),
                    rgba(227, 227, 227, 0.28),
                ),
                (AccentColor::Zinc, true) => (
                    rgb(31, 31, 31),
                    rgb(55, 57, 60),
                    rgb(255, 255, 255),
                    rgba(31, 31, 31, 0.08),
                    rgba(31, 31, 31, 0.24),
                ),
                // Google Blue (Material You / Google AI Studio / Cloud / Drive)
                (AccentColor::Indigo, false) => (
                    rgb(168, 199, 250), // M3 Primary Dark (#a8c7fa)
                    rgb(211, 227, 253), // M3 Primary Hover (#d3e3fd)
                    rgb(6, 46, 111),    // M3 On-Primary (#062e6f)
                    rgb(0, 74, 119),    // M3 Primary Tonal Container (#004a77)
                    rgba(168, 199, 250, 0.34),
                ),
                (AccentColor::Indigo, true) => (
                    rgb(11, 87, 208),   // M3 Primary Light (#0b57d0)
                    rgb(8, 66, 160),    // M3 Primary Hover (#0842a0)
                    rgb(255, 255, 255), // M3 On-Primary
                    rgb(211, 227, 253), // M3 Primary Tonal Container (#d3e3fd)
                    rgba(11, 87, 208, 0.28),
                ),
                // Gemini Purple
                (AccentColor::Violet, false) => (
                    rgb(208, 188, 255), // M3 Purple Primary Dark (#d0bcff)
                    rgb(234, 221, 255),
                    rgb(56, 30, 114),
                    rgb(79, 55, 139),
                    rgba(208, 188, 255, 0.35),
                ),
                (AccentColor::Violet, true) => (
                    rgb(103, 80, 164), // M3 Baseline Purple Light (#6750a4)
                    rgb(85, 62, 146),
                    rgb(255, 255, 255),
                    rgb(234, 221, 255),
                    rgba(103, 80, 164, 0.28),
                ),
                // Google Green
                (AccentColor::Emerald, false) => (
                    rgb(129, 201, 149), // Google Green 300 (#81c995)
                    rgb(168, 218, 181),
                    rgb(13, 56, 28),
                    rgb(15, 82, 35),
                    rgba(129, 201, 149, 0.35),
                ),
                (AccentColor::Emerald, true) => (
                    rgb(19, 115, 51), // Google Green 700 (#137333)
                    rgb(13, 101, 45),
                    rgb(255, 255, 255),
                    rgb(206, 234, 214),
                    rgba(19, 115, 51, 0.28),
                ),
                // Google Amber
                (AccentColor::Amber, false) => (
                    rgb(253, 214, 99), // Google Yellow 300 (#fdd663)
                    rgb(254, 229, 145),
                    rgb(63, 45, 0),
                    rgb(94, 67, 0),
                    rgba(253, 214, 99, 0.36),
                ),
                (AccentColor::Amber, true) => (
                    rgb(176, 96, 0), // Google Yellow 800 (#b06000)
                    rgb(148, 78, 0),
                    rgb(255, 255, 255),
                    rgb(254, 239, 195),
                    rgba(176, 96, 0, 0.30),
                ),
                // Google Red
                (AccentColor::Rose, false) => (
                    rgb(242, 139, 130), // Google Red 300 (#f28b82)
                    rgb(246, 174, 169),
                    rgb(96, 20, 16),
                    rgb(140, 29, 24),
                    rgba(242, 139, 130, 0.36),
                ),
                (AccentColor::Rose, true) => (
                    rgb(197, 34, 31), // Google Red 700 (#c5221f)
                    rgb(165, 14, 14),
                    rgb(255, 255, 255),
                    rgb(250, 210, 207),
                    rgba(197, 34, 31, 0.28),
                ),
            };

        match s.theme {
            // Authentic Google Material 3 Dark (Google AI Studio / Gemini / YouTube Studio)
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
                bg: rgb(19, 19, 20),      // --md-sys-color-surface (#131314)
                sidebar: rgb(27, 28, 30), // --md-sys-color-surface-container-low (#1b1c1e)
                card: rgb(30, 31, 34),    // --md-sys-color-surface-container (#1e1f22)
                popover: rgb(40, 42, 46), // --md-sys-color-surface-container-high (#282a2e)
                muted: rgb(46, 48, 53),   // --md-sys-color-surface-container-highest (#2e3035)
                hover: rgb(54, 57, 63),
                selected: rgb(39, 44, 54),
                input_bg: rgb(23, 24, 26), // --md-sys-color-surface-container-lowest
                border: rgba(255, 255, 255, 0.08), // whisper-soft M3 outline-variant
                border_strong: rgba(255, 255, 255, 0.16), // crisp M3 outline
                ring: accent,
                fg: rgb(227, 227, 227), // --md-sys-color-on-surface (#e3e3e3)
                fg_secondary: rgb(196, 199, 197), // --md-sys-color-on-surface-variant (#c4c7c5)
                fg_muted: rgb(142, 145, 143), // #8e918f
                primary: accent,
                primary_hover: accent_hover,
                primary_fg: accent_fg,
                accent,
                accent_hover,
                accent_fg,
                accent_soft,
                accent_border,
                success: rgb(129, 201, 149), // Google Green 300
                success_soft: rgba(129, 201, 149, 0.14),
                success_border: rgba(129, 201, 149, 0.34),
                warning: rgb(253, 214, 99), // Google Yellow 300
                warning_soft: rgba(253, 214, 99, 0.14),
                warning_border: rgba(253, 214, 99, 0.35),
                info: rgb(127, 207, 255), // Google Cyan 300
                info_soft: rgba(127, 207, 255, 0.13),
                info_border: rgba(127, 207, 255, 0.34),
                destructive: rgb(242, 139, 130), // Google Red 300
                destructive_soft: rgba(242, 139, 130, 0.14),
                destructive_border: rgba(242, 139, 130, 0.36),
                destructive_fg: rgb(96, 20, 16),
                switch_off: rgb(51, 53, 58),
                switch_knob: rgb(227, 227, 227),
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
                sidebar: rgb(12, 13, 15),
                card: rgb(18, 19, 22),
                popover: rgb(28, 30, 34),
                muted: rgb(32, 34, 39),
                hover: rgb(42, 45, 51),
                selected: rgb(30, 35, 45),
                input_bg: rgb(10, 11, 13),
                border: rgb(40, 42, 48),
                border_strong: rgb(74, 78, 88),
                ring: accent,
                fg: rgb(236, 238, 240),
                fg_secondary: rgb(184, 188, 194),
                fg_muted: rgb(134, 138, 144),
                primary: accent,
                primary_hover: accent_hover,
                primary_fg: accent_fg,
                accent,
                accent_hover,
                accent_fg,
                accent_soft,
                accent_border,
                success: rgb(129, 201, 149),
                success_soft: rgba(129, 201, 149, 0.14),
                success_border: rgba(129, 201, 149, 0.36),
                warning: rgb(253, 214, 99),
                warning_soft: rgba(253, 214, 99, 0.14),
                warning_border: rgba(253, 214, 99, 0.36),
                info: rgb(127, 207, 255),
                info_soft: rgba(127, 207, 255, 0.13),
                info_border: rgba(127, 207, 255, 0.36),
                destructive: rgb(242, 139, 130),
                destructive_soft: rgba(242, 139, 130, 0.14),
                destructive_border: rgba(242, 139, 130, 0.38),
                destructive_fg: rgb(96, 20, 16),
                switch_off: rgb(44, 46, 52),
                switch_knob: rgb(236, 238, 240),
            },
            // Authentic Google Material 3 Light (Google Workspace / AI Studio / Drive Light)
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
                bg: rgb(248, 250, 253), // Google Workspace Alabaster (#f8fafd)
                sidebar: rgb(240, 244, 249), // Google Drive / Gemini Light Rail (#f0f4f9)
                card: rgb(255, 255, 255), // Pure elevated surface (#ffffff)
                popover: rgb(255, 255, 255),
                muted: rgb(233, 238, 246), // M3 surface-container-high (#e9eef6)
                hover: rgb(223, 230, 242),
                selected: rgb(211, 227, 253), // M3 primary-container (#d3e3fd)
                input_bg: rgb(240, 244, 249),
                border: rgba(15, 23, 42, 0.09), // delicate Google Workspace hairline
                border_strong: rgb(116, 119, 117), // M3 outline (#747775)
                ring: accent,
                fg: rgb(31, 31, 31),           // M3 on-surface (#1f1f1f)
                fg_secondary: rgb(68, 71, 70), // M3 on-surface-variant (#444746)
                fg_muted: rgb(110, 114, 113),
                primary: accent,
                primary_hover: accent_hover,
                primary_fg: rgb(255, 255, 255),
                accent,
                accent_hover,
                accent_fg,
                accent_soft,
                accent_border,
                success: rgb(19, 115, 51), // Google Green 700
                success_soft: rgb(230, 244, 234),
                success_border: rgba(19, 115, 51, 0.28),
                warning: rgb(176, 96, 0), // Google Amber 800
                warning_soft: rgb(254, 247, 224),
                warning_border: rgba(176, 96, 0, 0.30),
                info: rgb(11, 87, 208),
                info_soft: rgb(211, 227, 253),
                info_border: rgba(11, 87, 208, 0.28),
                destructive: rgb(197, 34, 31), // Google Red 700
                destructive_soft: rgb(252, 232, 230),
                destructive_border: rgba(197, 34, 31, 0.28),
                destructive_fg: rgb(255, 255, 255),
                switch_off: rgb(224, 227, 231),
                switch_knob: rgb(255, 255, 255),
            },
        }
    }

    pub fn accent_swatch(accent: AccentColor) -> Color {
        match accent {
            AccentColor::Zinc => rgb(154, 160, 166),
            AccentColor::Indigo => rgb(26, 115, 232), // Google Blue
            AccentColor::Violet => rgb(147, 52, 230), // Gemini Purple
            AccentColor::Emerald => rgb(30, 142, 62), // Google Green
            AccentColor::Amber => rgb(249, 171, 0),   // Google Amber
            AccentColor::Rose => rgb(217, 48, 37),    // Google Red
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
        rune::tok::TextStyle::new(self.fs(24.0), 600.0)
    }
    pub fn font_h1(&self) -> rune::tok::TextStyle {
        rune::tok::TextStyle::new(self.fs(19.5), 600.0)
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

/// Decorate controls with hover shortcut tooltips and reveal floating keycaps ONLY while holding Ctrl.
pub fn studio_control(p: &Palette, button: El, key: &str) -> El {
    let Some((title, default_key, action)) = studio_button_shortcut(key) else {
        return button;
    };
    let shortcut = p
        .studio_key_overrides
        .get(action)
        .map_or(default_key, String::as_str);
    studio_control_hint(p, button, key, title, shortcut)
}

fn studio_control_hint(p: &Palette, button: El, key: &str, title: &str, shortcut: &str) -> El {
    let button = if title.is_empty() {
        button.help_keys([shortcut]).help_above()
    } else {
        button.help(title).help_keys([shortcut]).help_above()
    };
    if !p.reveal_shortcuts {
        return button;
    }

    let compact = shortcut
        .replace("Ctrl+", "⌃")
        .replace("Alt+", "⌥")
        .replace("Shift+", "⇧");
    button.child(
        el().key("shortcut-hint")
            .anchored(key, rune::Side::Top, rune::Align::Center, -3.0)
            .px(4.0)
            .py(1.0)
            .radius(3.0)
            .fill(p.popover)
            .border(1.0, p.accent_border)
            .child(
                text(compact)
                    .font(rune::tok::TextStyle::new(10.0, 600.0).mono())
                    .color(p.fg),
            ),
    )
}

pub fn button(
    p: &Palette,
    key: impl Into<String>,
    label: impl Into<String>,
    variant: BtnVariant,
) -> El {
    button_sized(
        p,
        key,
        None,
        label,
        variant,
        p.sz(36.0),
        18.0,
        p.font_label(),
        true,
    )
}

pub fn button_sm(
    p: &Palette,
    key: impl Into<String>,
    label: impl Into<String>,
    variant: BtnVariant,
) -> El {
    button_sized(
        p,
        key,
        None,
        label,
        variant,
        p.sz(30.0),
        11.0,
        p.font_small(),
        false,
    )
}

/// Google Material 3 filled/tonal/outlined pill button with a leading Material Symbols vector icon.
pub fn button_icon(
    p: &Palette,
    key: impl Into<String>,
    icon: Icon,
    label: impl Into<String>,
    variant: BtnVariant,
) -> El {
    button_sized(
        p,
        key,
        Some((icon, p.sz(15.0))),
        label,
        variant,
        p.sz(36.0),
        16.0,
        p.font_label(),
        true,
    )
}

/// Compact Google Material 3 chip/toolbar button with a leading Material Symbols vector icon.
pub fn button_sm_icon(
    p: &Palette,
    key: impl Into<String>,
    icon: Icon,
    label: impl Into<String>,
    variant: BtnVariant,
) -> El {
    button_sized(
        p,
        key,
        Some((icon, p.sz(13.5))),
        label,
        variant,
        p.sz(30.0),
        10.0,
        p.font_small(),
        false,
    )
}

/// Primary/standard button whose shortcut keycap is hidden by default and
/// revealed cleanly as a floating badge ONLY while holding Ctrl.
pub fn button_kbd(
    p: &Palette,
    key: impl Into<String>,
    label: impl Into<String>,
    shortcut: &str,
    variant: BtnVariant,
) -> El {
    let key_str = key.into();
    let btn = button(p, key_str.clone(), label, variant);
    attach_ctrl_only_shortcut(p, btn, &key_str, shortcut)
}

/// Compact toolbar/action button whose shortcut keycap is hidden by default
/// and revealed cleanly as a floating badge ONLY while holding Ctrl.
pub fn button_sm_kbd(
    p: &Palette,
    key: impl Into<String>,
    label: impl Into<String>,
    shortcut: &str,
    variant: BtnVariant,
) -> El {
    let key_str = key.into();
    let btn = button_sm(p, key_str.clone(), label, variant);
    attach_ctrl_only_shortcut(p, btn, &key_str, shortcut)
}

fn attach_ctrl_only_shortcut(p: &Palette, btn: El, key: &str, shortcut: &str) -> El {
    if shortcut.is_empty() || studio_button_shortcut(key).is_some() {
        return btn;
    }
    let chord = shortcut
        .replace('⌃', "Ctrl+")
        .replace('⌥', "Alt+")
        .replace('⇧', "Shift+")
        .replace('↵', "Enter");
    studio_control_hint(p, btn, key, "", &chord)
}

pub fn kbd_sm(p: &Palette, label: &str) -> El {
    el().h(p.sz(19.0))
        .px(6.0)
        .radius(6.0)
        .center()
        .fill(p.muted)
        .border(1.0, p.border)
        .child(text(label).font(p.font_micro()).color(p.fg_secondary))
}

#[allow(clippy::too_many_arguments)]
fn button_sized(
    p: &Palette,
    key: impl Into<String>,
    icon: Option<(Icon, f32)>,
    label: impl Into<String>,
    variant: BtnVariant,
    height: f32,
    pad_x: f32,
    font: rune::tok::TextStyle,
    full_pill: bool,
) -> El {
    let tonal_hover = if p.is_light {
        rgb(194, 217, 252)
    } else {
        rgb(11, 87, 138)
    };
    let tonal_fg = if p.is_light {
        rgb(4, 30, 73)
    } else {
        rgb(194, 231, 255)
    };
    let (fill, hover, border, fg, cursor) = match variant {
        BtnVariant::Primary => (
            p.primary,
            p.primary_hover,
            None,
            p.primary_fg,
            Cursor::Pointer,
        ),
        BtnVariant::Secondary => (p.muted, p.hover, None, p.fg, Cursor::Pointer),
        BtnVariant::Outline => (
            if full_pill {
                Color::TRANSPARENT
            } else if p.is_light {
                rgb(255, 255, 255)
            } else {
                rgba(255, 255, 255, 0.03)
            },
            p.hover,
            Some(if full_pill { p.border_strong } else { p.border }),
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
            None,
            p.destructive,
            Cursor::Pointer,
        ),
        BtnVariant::AccentSoft => (p.accent_soft, tonal_hover, None, tonal_fg, Cursor::Pointer),
        BtnVariant::Disabled => (p.muted, p.muted, None, p.fg_muted, Cursor::NotAllowed),
    };

    let key = key.into();
    let corner_r = if full_pill {
        (height * 0.5).max(10.0)
    } else {
        8.0 // Google Material Design 3 Filter Chip / Compact Action shape
    };
    let label_str = label.into();
    let mut out = if let Some((ic, sz)) = icon {
        let mut r = row()
            .key(key.clone())
            .h(height)
            .px(pad_x)
            .gap(if label_str.is_empty() { 0.0 } else { 6.0 })
            .radius(corner_r)
            .center()
            .cursor(cursor)
            .fill(fill)
            .hover_fill(hover)
            .press_scale(if variant == BtnVariant::Disabled {
                1.0
            } else {
                0.98
            })
            .motion(motion::SNAPPY)
            .child(icon_el(ic, sz, fg));
        if !label_str.is_empty() {
            r = r.child(text(label_str).font(font).color(fg));
        }
        r
    } else {
        el().key(key.clone())
            .h(height)
            .px(pad_x)
            .radius(corner_r)
            .center()
            .cursor(cursor)
            .fill(fill)
            .hover_fill(hover)
            .press_scale(if variant == BtnVariant::Disabled {
                1.0
            } else {
                0.98
            })
            .motion(motion::SNAPPY)
            .child(text(label_str).font(font).color(fg))
    };

    if let Some(bc) = border {
        out = out.border(1.0, bc);
    }
    studio_control(p, out, &key)
}

pub fn badge(p: &Palette, label: impl Into<String>, variant: BadgeVariant) -> El {
    let accent_fg = if p.is_light {
        rgb(4, 30, 73)
    } else {
        rgb(194, 231, 255)
    };
    let (fill, border, fg) = match variant {
        BadgeVariant::Default => (p.primary, None, p.primary_fg),
        BadgeVariant::Secondary => (p.muted, None, p.fg_secondary),
        BadgeVariant::Outline => (Color::TRANSPARENT, Some(p.border), p.fg_secondary),
        BadgeVariant::Success => (p.success_soft, None, p.success),
        BadgeVariant::Warning => (p.warning_soft, None, p.warning),
        BadgeVariant::Info => (p.info_soft, None, p.info),
        BadgeVariant::Destructive => (p.destructive_soft, None, p.destructive),
        BadgeVariant::Accent => (p.accent_soft, None, accent_fg),
    };

    let mut out = el()
        .h(p.sz(22.0))
        .px(8.0)
        .radius(8.0)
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
    el().h(p.sz(22.0))
        .px(7.0)
        .radius(6.0)
        .center()
        .fill(p.muted)
        .border(1.0, p.border)
        .child(text(label).font(p.font_mono_sm()).color(p.fg_secondary))
}

pub fn card(p: &Palette, key: impl Into<String>) -> El {
    let c = col()
        .key(key.into())
        .w_full()
        .radius(p.r_md)
        .fill(p.card)
        .border(1.0, p.border);
    if p.is_light {
        c.shadow(1.0, 5.0, rgba(15, 23, 42, 0.05))
    } else {
        c
    }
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
    // Authentic Google Material Design 3 Switch: 44x24 full-pill track with
    // larger filled thumb when ON and compact outlined thumb when OFF.
    let w = 44.0;
    let h = 24.0;
    let knob_size = if on { 18.0 } else { 13.0 };
    let track_fill = if on { p.primary } else { p.switch_off };
    let knob_fill = if on {
        p.primary_fg
    } else if p.is_light {
        p.border_strong
    } else {
        p.fg_muted
    };

    let knob = el()
        .w(knob_size)
        .h(knob_size)
        .radius(knob_size * 0.5)
        .fill(knob_fill)
        .motion(Spring::new(0.22, 0.25));

    let mut track = row()
        .key(key.into())
        .w(w)
        .h(h)
        .px(if on { 3.0 } else { 5.0 })
        .center_y()
        .radius(h * 0.5)
        .cursor(Cursor::Pointer)
        .fill(track_fill)
        .border(
            if on { 0.0 } else { 1.5 },
            if on {
                Color::TRANSPARENT
            } else {
                p.border_strong
            },
        )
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

pub fn page_header(p: &Palette, title: &str, subtitle: &str, actions: Option<El>) -> El {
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
    card_padded(p, key, 16.0)
        .grow(1.0)
        .min_w(0.0)
        .gap(5.0)
        .hover_fill(if p.is_light {
            rgb(250, 252, 255)
        } else {
            p.popover
        })
        .motion(motion::SNAPPY)
        .child(text(label).font(p.font_micro()).color(p.fg_muted))
        .child(text(value.into()).font(p.font_kpi()).color(p.fg))
        .child(text(sub.into()).font(p.font_small()).color(p.fg_secondary))
}

/// Responsive 0..1 Google Material 3 linear progress indicator.
pub fn progress_bar(p: &Palette, fraction: f32, fill_color: Color, height: f32) -> El {
    let clamped = fraction.clamp(0.0, 1.0);
    let r = (height * 0.5).max(2.0);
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
        .px(14.0)
        .py(10.0)
        .gap(10.0)
        .center_y()
        .radius(12.0)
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
        .fill(if active {
            p.accent_soft
        } else {
            Color::TRANSPARENT
        })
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
        .fill(if active {
            p.accent_soft
        } else {
            Color::TRANSPARENT
        })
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
