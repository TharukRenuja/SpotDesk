//! Shared palette, typography, icons, and base widgets.
//!
//! Inter provides real font weights, and Lucide provides a consistent icon set.
//! Interface colours use [`Palette`]; artwork, QR codes and imported skins
//! retain their content-specific colours.

use crate::i18n::{Locale, gettext};
use egui::{Color32, CornerRadius, Rect, Response, Sense, Stroke, Vec2, pos2, vec2};
use std::borrow::Cow;

#[path = "theme_style.rs"]
mod style;
pub use style::{AccentPolicy, Catalog as StyleCatalog, Style};

/// A palette file from the themes directory.
pub type CustomTheme = fastframe_theme::CustomTheme<Palette>;
/// The palette files, and the Omarchy palette where the desktop has one.
#[path = "theme_catalog.rs"]
mod catalog;
pub use catalog::{Catalog, Modes};

/// White veil used over fullscreen artwork in light mode.
pub(crate) const LYRICS_LIGHT_VEIL_ALPHA: u8 = 176;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Palette {
    pub dark: bool,
    #[serde(default, deserialize_with = "style::read_cached")]
    pub style: Style,
    pub window: Color32,
    pub panel: Color32,
    pub surface: Color32,
    pub surface_hover: Color32,
    pub surface_active: Color32,
    pub outline: Color32,
    pub text: Color32,
    pub secondary: Color32,
    pub dim: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub on_accent: Color32,
    pub danger: Color32,
    pub warning: Color32,
    pub overlay: Color32,
    pub shadow: Color32,
    /// The colour a page's header fades from when album art does not tint
    /// it; its alpha is the strength. Transparent leaves the plain window.
    #[serde(default)]
    pub tint: Color32,
    /// An explicit player-bar background; omitted themes retain their panel tint.
    #[serde(default)]
    pub player_bar: Option<Color32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary: Option<Color32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary_hover: Option<Color32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary_pressed: Option<Color32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_primary: Option<Color32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub success: Option<Color32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub info: Option<Color32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus: Option<Color32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub control_knob: Option<Color32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_image: Option<Color32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artwork_background: Option<Color32>,
}

impl Palette {
    /// Translucent pages already provide the glass backing; pinned rows clip content below them.
    pub fn sticky_background(&self) -> Color32 {
        if self.window.a() < 255 {
            Color32::TRANSPARENT
        } else {
            self.window
        }
    }

    pub fn dark() -> Self {
        Self {
            dark: true,
            style: Style::default(),
            window: Color32::from_rgb(0x0f, 0x11, 0x14),
            panel: Color32::from_rgb(0x15, 0x18, 0x1c),
            surface: Color32::from_rgb(0x1d, 0x21, 0x27),
            surface_hover: Color32::from_rgb(0x26, 0x2b, 0x33),
            surface_active: Color32::from_rgb(0x2f, 0x35, 0x3f),
            outline: Color32::from_rgb(0x2a, 0x30, 0x38),
            text: Color32::from_rgb(0xf2, 0xf4, 0xf6),
            secondary: Color32::from_rgb(0xa9, 0xb1, 0xbc),
            dim: Color32::from_rgb(0x6e, 0x77, 0x84),
            accent: Color32::from_rgb(0x1e, 0xd7, 0x60),
            accent_hover: Color32::from_rgb(0x3c, 0xe8, 0x7a),
            on_accent: Color32::from_rgb(0x0a, 0x14, 0x0e),
            danger: Color32::from_rgb(0xf5, 0x71, 0x7f),
            warning: Color32::from_rgb(0xf2, 0xb8, 0x5c),
            overlay: Color32::from_rgb(0x22, 0x27, 0x2e),
            shadow: Color32::from_black_alpha(140),
            tint: Color32::TRANSPARENT,
            player_bar: None,
            primary: None,
            primary_hover: None,
            primary_pressed: None,
            on_primary: None,
            success: None,
            info: None,
            focus: None,
            control_knob: None,
            on_image: None,
            artwork_background: None,
        }
    }

    pub fn light() -> Self {
        Self {
            dark: false,
            style: Style::default(),
            window: Color32::from_rgb(0xf8, 0xf9, 0xfb),
            panel: Color32::from_rgb(0xff, 0xff, 0xff),
            surface: Color32::from_rgb(0xee, 0xf0, 0xf3),
            surface_hover: Color32::from_rgb(0xe3, 0xe6, 0xeb),
            surface_active: Color32::from_rgb(0xd7, 0xdb, 0xe1),
            outline: Color32::from_rgb(0xdd, 0xe1, 0xe6),
            text: Color32::from_rgb(0x14, 0x17, 0x1a),
            secondary: Color32::from_rgb(0x53, 0x5b, 0x66),
            dim: Color32::from_rgb(0x8b, 0x93, 0x9e),
            accent: Color32::from_rgb(0x15, 0xa6, 0x4a),
            accent_hover: Color32::from_rgb(0x12, 0x8f, 0x40),
            on_accent: Color32::WHITE,
            danger: Color32::from_rgb(0xd6, 0x3b, 0x4c),
            warning: Color32::from_rgb(0xb8, 0x7a, 0x14),
            overlay: Color32::from_rgb(0xff, 0xff, 0xff),
            shadow: Color32::from_black_alpha(50),
            tint: Color32::TRANSPARENT,
            player_bar: None,
            primary: None,
            primary_hover: None,
            primary_pressed: None,
            on_primary: None,
            success: None,
            info: None,
            focus: None,
            control_knob: None,
            on_image: None,
            artwork_background: None,
        }
    }

    pub fn primary(&self) -> Color32 {
        self.primary.unwrap_or(self.accent)
    }
    pub fn primary_hover(&self) -> Color32 {
        self.primary_hover.unwrap_or_else(|| {
            if self.primary.is_some() {
                self.primary().lerp_to_gamma(self.on_primary(), 0.12)
            } else {
                self.accent_hover
            }
        })
    }
    pub fn primary_pressed(&self) -> Color32 {
        self.primary_pressed.unwrap_or_else(|| self.primary_hover())
    }
    pub fn on_primary(&self) -> Color32 {
        self.on_primary.unwrap_or(self.on_accent)
    }
    pub fn success(&self) -> Color32 {
        self.success.unwrap_or(self.accent)
    }
    pub fn info(&self) -> Color32 {
        self.info.unwrap_or(Color32::from_rgb(66, 133, 244))
    }
    pub fn focus(&self) -> Color32 {
        self.focus.unwrap_or(self.accent)
    }
    pub fn control_knob(&self) -> Color32 {
        self.control_knob.unwrap_or(Color32::WHITE)
    }
    pub fn on_image(&self) -> Color32 {
        self.on_image.unwrap_or(Color32::WHITE)
    }
    pub fn artwork_background(&self) -> Color32 {
        self.artwork_background
            .unwrap_or_else(|| Self::dark().window)
    }

    /// Artwork stays on a dark surface while action and status roles follow the selected theme.
    pub fn artwork_palette(&self) -> Self {
        Self {
            style: self.style,
            window: self.artwork_background(),
            text: self.on_image(),
            secondary: self.on_image().gamma_multiply(0.8),
            accent: self.accent,
            accent_hover: self.accent_hover,
            on_accent: self.on_accent,
            primary: self.primary,
            primary_hover: self.primary_hover,
            primary_pressed: self.primary_pressed,
            on_primary: self.on_primary,
            success: self.success,
            info: self.info,
            focus: self.focus,
            control_knob: self.control_knob,
            on_image: self.on_image,
            danger: self.danger,
            warning: self.warning,
            ..Self::dark()
        }
    }

    /// User accents affect actions and selection, while status colours retain their meaning.
    pub fn with_accent(mut self, rgb: [u8; 3]) -> Self {
        if !self.style.allows_accent_override() {
            return self;
        }
        let primary = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
        let ink = contrasting_ink(primary);
        let away = if ink == Color32::WHITE {
            Color32::BLACK
        } else {
            Color32::WHITE
        };
        let success = self.success();
        let backgrounds = [self.window, self.panel, self.surface];
        let mut accent = primary;
        for step in 0..=100 {
            accent = primary.lerp_to_gamma(self.text, step as f32 / 100.0);
            if backgrounds
                .iter()
                .all(|&background| contrast_ratio(accent, background) >= 4.5)
            {
                break;
            }
        }
        self.accent = accent;
        self.on_accent = contrasting_ink(accent);
        self.control_knob = Some(self.on_accent);
        let away_accent = if self.on_accent == Color32::WHITE {
            Color32::BLACK
        } else {
            Color32::WHITE
        };
        self.accent_hover = accent.lerp_to_gamma(away_accent, 0.08);
        self.primary = Some(primary);
        self.primary_hover = Some(primary.lerp_to_gamma(away, 0.08));
        self.primary_pressed = Some(primary.lerp_to_gamma(away, 0.16));
        self.on_primary = Some(ink);
        self.focus = Some(accent);
        self.success = Some(success);
        self
    }

    /// Accent text must also read over the darkest possible light-mode backdrop.
    pub fn with_lyrics_accent(self, rgb: [u8; 3]) -> Self {
        if self.dark {
            return self.with_accent(rgb);
        }
        let darkest = Color32::from_gray(LYRICS_LIGHT_VEIL_ALPHA);
        let mut palette = Self {
            window: darkest,
            panel: darkest,
            surface: darkest,
            ..self
        }
        .with_accent(rgb);
        palette.window = self.window;
        palette.panel = self.panel;
        palette.surface = self.surface;
        palette
    }

    pub fn with_material_artwork(mut self, rgb: [u8; 3]) -> Self {
        if self.style.accent_policy() == AccentPolicy::Theme {
            return self;
        }
        use material_colors::{color::Rgb, theme::ThemeBuilder};
        let theme = ThemeBuilder::with_source(Rgb::new(rgb[0], rgb[1], rgb[2])).build();
        let scheme = if self.dark {
            theme.schemes.dark
        } else {
            theme.schemes.light
        };
        let color = |rgb: Rgb| Color32::from_rgb(rgb.red, rgb.green, rgb.blue);
        self.window = color(scheme.surface);
        self.panel = color(scheme.surface_container_low);
        self.surface = color(scheme.surface_container);
        self.surface_hover = color(scheme.surface_container_high);
        self.surface_active = color(scheme.surface_container_highest);
        self.overlay = color(scheme.surface_container_high);
        self.text = color(scheme.on_surface);
        self.secondary = color(scheme.on_surface_variant);
        self.dim = color(scheme.on_surface_variant);
        self.outline = color(scheme.outline_variant);
        self.accent = color(scheme.primary);
        self.on_accent = color(scheme.on_primary);
        self.accent_hover = self.accent.lerp_to_gamma(self.text, 0.08);
        self.primary = Some(self.accent);
        self.primary_hover = Some(self.accent_hover);
        self.primary_pressed = Some(self.accent.lerp_to_gamma(self.text, 0.16));
        self.on_primary = Some(self.on_accent);
        self.focus = Some(self.accent);
        self.control_knob = Some(self.on_accent);
        self.danger = color(scheme.error);
        self.player_bar = Some(self.panel);
        self.tint = Color32::TRANSPARENT;
        self
    }

    /// A colour derived from album art, softened so it can sit behind text.
    pub fn tint_from_art(&self, rgb: [u8; 3]) -> Color32 {
        let [r, g, b] = rgb.map(|c| c as f32 / 255.0);
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let lightness = (max + min) / 2.0;
        let target = if self.dark { 0.30 } else { 0.72 };
        let (r, g, b) = if lightness < 0.01 {
            (target, target, target)
        } else {
            let scale = target / lightness;
            (
                (r * scale).min(1.0),
                (g * scale).min(1.0),
                (b * scale).min(1.0),
            )
        };
        Color32::from_rgb((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
    }
}

fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let luminance = |color: Color32| {
        let [r, g, b, _] = color.to_array();
        [r, g, b]
            .into_iter()
            .zip([0.2126, 0.7152, 0.0722])
            .map(|(value, weight)| {
                let value = f32::from(value) / 255.0;
                weight
                    * if value <= 0.04045 {
                        value / 12.92
                    } else {
                        ((value + 0.055) / 1.055).powf(2.4)
                    }
            })
            .sum::<f32>()
    };
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}
fn contrasting_ink(background: Color32) -> Color32 {
    if contrast_ratio(Color32::WHITE, background) >= contrast_ratio(Color32::BLACK, background) {
        Color32::WHITE
    } else {
        Color32::BLACK
    }
}

impl fastframe_theme::Palette for Palette {
    fn base(base: fastframe_theme::Base) -> Self {
        match base {
            fastframe_theme::Base::Dark => Self::dark(),
            fastframe_theme::Base::Light => Self::light(),
        }
    }

    fn set(&mut self, name: &str, color: Color32) -> bool {
        match name {
            "window" => self.window = color,
            "panel" => self.panel = color,
            "surface" => self.surface = color,
            "surface_hover" => self.surface_hover = color,
            "surface_active" => self.surface_active = color,
            "outline" => self.outline = color,
            "text" => self.text = color,
            "secondary" => self.secondary = color,
            "dim" => self.dim = color,
            "accent" => self.accent = color,
            "accent_hover" => self.accent_hover = color,
            "on_accent" => self.on_accent = color,
            "danger" => self.danger = color,
            "warning" | "warn" => self.warning = color,
            "primary" => self.primary = Some(color),
            "primary_hover" => self.primary_hover = Some(color),
            "primary_pressed" => self.primary_pressed = Some(color),
            "on_primary" => self.on_primary = Some(color),
            "success" => self.success = Some(color),
            "info" => self.info = Some(color),
            "focus" => self.focus = Some(color),
            "control_knob" => self.control_knob = Some(color),
            "on_image" => self.on_image = Some(color),
            "artwork_background" => self.artwork_background = Some(color),
            "overlay" => self.overlay = color,
            "shadow" => self.shadow = color,
            "tint" => self.tint = color,
            "player_bar" => self.player_bar = Some(color),
            _ => return false,
        }
        true
    }

    /// Menus, tooltips and dialogs follow a file's window when it leaves
    /// `overlay` out, as Omarchy's template and the shared palettes do:
    /// otherwise they kept Spotifast's own blue-grey on every other theme.
    /// The proportions are the built-in palettes': a step above the window
    /// toward the text in dark ones, the panel in light ones.
    fn derive(&mut self, given: &std::collections::BTreeSet<&str>) {
        if given.contains("overlay") || !given.contains("window") {
            return;
        }
        self.overlay = if self.dark {
            self.window.lerp_to_gamma(self.text, 0.08)
        } else {
            self.panel
        };
    }
}

impl fastframe_theme::PaletteBase for Palette {
    fn palette_base(&self) -> fastframe_theme::Base {
        fastframe_theme::Base::from_dark(self.dark)
    }
}

/// The palettes Follow system shows in light and dark mode.
pub type ThemePair = fastframe_theme::Pair<Palette>;

/// Adds the desktop's palettes to a normal launch: the eight shared palettes,
/// installed into the themes folder as files on the first launch, and
/// Omarchy's on Linux, with the packaged template and hook installed for the
/// user.
pub fn enable_desktop_themes(catalog: &mut Catalog) {
    catalog.enable_desktop_themes(fastframe_theme::DesktopThemes {
        slug: "spotifast",
        omarchy_template: include_str!("../contrib/omarchy/spotdesk.json.tpl"),
        // Upgrade only untouched copies of the original template.
        omarchy_previous_templates: &[include_str!("omarchy_template_v1.json.tpl")],
        presets: false,
    });
}

pub const BUNDLED_THEMES: [(&str, &str); 8] = [
    (
        "Catppuccin Latte.json",
        include_str!("../assets/themes/Catppuccin Latte.json"),
    ),
    (
        "Catppuccin.json",
        include_str!("../assets/themes/Catppuccin.json"),
    ),
    ("Nord.json", include_str!("../assets/themes/Nord.json")),
    (
        "Ristretto.json",
        include_str!("../assets/themes/Ristretto.json"),
    ),
    (
        "Rose Pine Dawn.json",
        include_str!("../assets/themes/Rose Pine Dawn.json"),
    ),
    (
        "Rose Pine Moon.json",
        include_str!("../assets/themes/Rose Pine Moon.json"),
    ),
    (
        "Rose Pine.json",
        include_str!("../assets/themes/Rose Pine.json"),
    ),
    (
        "Tokyo Night.json",
        include_str!("../assets/themes/Tokyo Night.json"),
    ),
];

pub const BUNDLED_MODE_THEMES: [(&str, &str); 19] = [
    (
        "Amber CRT.theme",
        include_str!("../assets/themes/Amber CRT.theme"),
    ),
    (
        "Amiga Workbench.theme",
        include_str!("../assets/themes/Amiga Workbench.theme"),
    ),
    ("BeOS.theme", include_str!("../assets/themes/BeOS.theme")),
    (
        "CDE Solaris.theme",
        include_str!("../assets/themes/CDE Solaris.theme"),
    ),
    (
        "Commodore 64.theme",
        include_str!("../assets/themes/Commodore 64.theme"),
    ),
    (
        "Flipper Zero.theme",
        include_str!("../assets/themes/Flipper Zero.theme"),
    ),
    (
        "Glassy.theme",
        include_str!("../assets/themes/Glassy.theme"),
    ),
    (
        "Green Phosphor.theme",
        include_str!("../assets/themes/Green Phosphor.theme"),
    ),
    (
        "Hazard Yellow.theme",
        include_str!("../assets/themes/Hazard Yellow.theme"),
    ),
    (
        "High Contrast.theme",
        include_str!("../assets/themes/High Contrast.theme"),
    ),
    (
        "Material You.theme",
        include_str!("../assets/themes/Material You.theme"),
    ),
    (
        "NeXTSTEP.theme",
        include_str!("../assets/themes/NeXTSTEP.theme"),
    ),
    ("Sepia.theme", include_str!("../assets/themes/Sepia.theme")),
    (
        "Spotify.theme",
        include_str!("../assets/themes/Spotify.theme"),
    ),
    (
        "Synthwave.theme",
        include_str!("../assets/themes/Synthwave.theme"),
    ),
    (
        "Windows XP Luna.theme",
        include_str!("../assets/themes/Windows XP Luna.theme"),
    ),
    (
        "Windows.theme",
        include_str!("../assets/themes/Windows.theme"),
    ),
    ("Zune.theme", include_str!("../assets/themes/Zune.theme")),
    ("macOS.theme", include_str!("../assets/themes/macOS.theme")),
];

pub fn display_name(filename: &str) -> &str {
    filename
        .strip_suffix(".theme")
        .unwrap_or_else(|| fastframe_theme::display_name(filename))
}

pub fn platform_theme_pair(platform: &str) -> ThemePair {
    let prefix = match platform {
        "windows" => "Windows",
        "macos" => "macOS",
        _ => return ThemePair::default(),
    };
    let filename = format!("{prefix}.theme");
    let (_, body) = BUNDLED_MODE_THEMES
        .iter()
        .find(|(name, _)| *name == filename)
        .expect("bundled platform theme exists");
    let modes = crate::theme::Modes::parse(body).expect("bundled theme is valid");
    let mut pair = ThemePair::default();
    for base in [fastframe_theme::Base::Light, fastframe_theme::Base::Dark] {
        let palette = modes
            .palette(base == fastframe_theme::Base::Dark)
            .expect("platform theme has both modes");
        pair.set(
            base,
            Some(&CustomTheme {
                filename: filename.clone(),
                palette,
            }),
        );
    }
    pair
}

/// Runs on the runtime's blocking pool; existing user theme files are never overwritten.
pub fn install_bundled_themes(directory: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(directory)?;
    for (name, body) in BUNDLED_THEMES.into_iter().chain(BUNDLED_MODE_THEMES) {
        let target = directory.join(name);
        if target.exists() {
            continue;
        }
        let temporary = directory.join(format!(".{name}.{}.tmp", std::process::id()));
        std::fs::write(&temporary, body)?;
        let result = std::fs::hard_link(&temporary, &target);
        let _ = std::fs::remove_file(&temporary);
        if let Err(error) = result
            && error.kind() != std::io::ErrorKind::AlreadyExists
        {
            return Err(error);
        }
    }
    Ok(())
}

/// The status line under the Theme setting, empty when all is well.
pub fn catalog_detail(
    catalog: &Catalog,
    locale: Locale,
    selected: Option<&str>,
) -> Cow<'static, str> {
    status_detail(catalog.status(selected), locale)
}

/// The status line under a Follow system light or dark theme setting.
pub fn pair_detail(
    catalog: &Catalog,
    locale: Locale,
    pair: &ThemePair,
    base: fastframe_theme::Base,
) -> Cow<'static, str> {
    status_detail(pair.status(base, catalog), locale)
}

fn status_detail(status: Option<fastframe_theme::Status>, locale: Locale) -> Cow<'static, str> {
    use fastframe_theme::{Problem, Status};
    let Some(status) = status else {
        return Cow::Borrowed("");
    };
    match status {
        Status::Loading => gettext(locale, "Loading local themes…"),
        Status::SelectedUnavailable => gettext(
            locale,
            "The selected theme is unavailable. Keeping the last usable appearance. See the log for details.",
        ),
        Status::Problem(Problem::Unreadable) => gettext(
            locale,
            "The themes folder could not be read. See the log for details.",
        ),
        Status::Problem(Problem::TooManyEntries) => gettext(
            locale,
            "The themes folder has more than 512 entries. Keep fewer files there to list the custom palettes.",
        ),
        Status::Problem(Problem::TooManyThemes) => gettext(
            locale,
            "Only 128 custom palettes can be listed. Keep fewer JSON files in the themes folder to see the rest.",
        ),
        Status::Problem(Problem::OmarchyUnreadable) => gettext(
            locale,
            "The Omarchy palette could not be loaded. Keeping the last usable appearance. See the log for details.",
        ),
        Status::Problem(_) => gettext(
            locale,
            "Custom themes could not be loaded. Run spotifast reload-themes to try again.",
        ),
    }
}

pub const RADIUS: u8 = 8;
pub const RADIUS_SMALL: u8 = 4;
pub const ROW_HEIGHT: f32 = 56.0;
pub const COMPACT_ROW_HEIGHT: f32 = 48.0;
/// The compact track list: one line, no cover.
pub const THIN_ROW_HEIGHT: f32 = 36.0;
pub const PLAYER_BAR_HEIGHT: f32 = 88.0;
/// The narrowest either right-hand panel goes. The queue and the lyrics
/// take the same edge and swap places there, so a width that suits one
/// has to suit the other, or the window would jump on the swap.
pub const SIDE_PANEL_MIN_WIDTH: f32 = 280.0;
pub const TOP_BAR_HEIGHT: f32 = 56.0;
pub const CUSTOM_TOP_BAR_HEIGHT: f32 = 48.0;

/// Keep the custom Windows header close to its 36-point caption controls.
/// Linux's custom title bar keeps the ordinary height.
pub fn top_bar_height() -> f32 {
    if cfg!(windows) && fastframe_titlebar::enabled() {
        CUSTOM_TOP_BAR_HEIGHT
    } else {
        TOP_BAR_HEIGHT
    }
}

/// macOS hides the titlebar and draws the window content all the way to the
/// top edge, so whatever sits at the top of the window has to leave room for
/// the traffic lights. Zero everywhere else, and in fullscreen, where the
/// buttons are gone.
pub fn titlebar_inset(ctx: &egui::Context) -> f32 {
    if cfg!(target_os = "macos") && !ctx.input(|input| input.viewport().fullscreen.unwrap_or(false))
    {
        28.0
    } else {
        0.0
    }
}

thread_local! {
    static FONT_STYLE: std::cell::Cell<(f32, bool)> = const { std::cell::Cell::new((1.0, false)) };
}
fn styled_font(size: f32, weight: fastframe_fonts::Weight) -> egui::FontId {
    FONT_STYLE.with(|style| {
        let (scale, monospace) = style.get();
        if monospace {
            egui::FontId::monospace(size * scale)
        } else {
            weight.font_id(size * scale)
        }
    })
}

pub fn regular(size: f32) -> egui::FontId {
    styled_font(size, fastframe_fonts::Weight::Regular)
}

pub fn medium(size: f32) -> egui::FontId {
    styled_font(size, fastframe_fonts::Weight::Medium)
}

pub fn semibold(size: f32) -> egui::FontId {
    styled_font(size, fastframe_fonts::Weight::SemiBold)
}

pub fn bold(size: f32) -> egui::FontId {
    styled_font(size, fastframe_fonts::Weight::Bold)
}

/// How the desktop renders text, read once per process.
///
/// Tests use the platform's default instead of asking the desktop, so they
/// neither wait on D-Bus nor depend on the machine's settings.
pub fn text_rendering() -> fastframe_text::TextRendering {
    static RENDERING: std::sync::OnceLock<fastframe_text::TextRendering> =
        std::sync::OnceLock::new();
    *RENDERING.get_or_init(|| {
        if cfg!(test) {
            fastframe_text::TextRendering::platform_default()
        } else {
            fastframe_text::detect()
        }
    })
}

/// Install fonts, icons, and the base style once.
pub fn install(ctx: &egui::Context) {
    FONT_STYLE.with(|font| font.set((1.0, false)));
    install_fonts(ctx);
    egui_extras::install_image_loaders(ctx);
    fastframe_icons::install::<Icon>(ctx);
    fastframe_titlebar::install(ctx);
    // Colour emoji over every text egui draws (see `crate::emoji`).
    ctx.add_plugin(fastframe_emoji::EmojiPlugin::default());
}

/// Applies the palette to egui's own widgets so dialogs, menus, and text
/// fields agree with the custom views.
pub fn apply(ctx: &egui::Context, palette: &Palette) {
    ctx.data_mut(|data| data.insert_temp(egui::Id::new("theme-control-style"), palette.style));
    let mut style = (*ctx.global_style()).clone();
    apply_to_style(&mut style, palette);
    ctx.set_global_style(style);
}

/// Applies a palette to this view and children without changing global style.
pub fn apply_local(ui: &mut egui::Ui, palette: &Palette) {
    apply_to_style(ui.style_mut(), palette);
}

fn apply_to_style(style: &mut egui::Style, palette: &Palette) {
    let metrics = palette.style;
    FONT_STYLE.with(|font| font.set((metrics.font_scale, metrics.monospace)));
    let visuals = &mut style.visuals;
    *visuals = if palette.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.dark_mode = palette.dark;
    // Glyph coverage, hinting and sub-pixel positions as the desktop draws
    // them: linear coverage in both themes on Linux, where egui's dark curve
    // (2c - c²) made text heavier than GTK's.
    text_rendering().apply_to_visuals(visuals);
    visuals.panel_fill = palette.panel;
    visuals.window_fill = palette.overlay;
    visuals.extreme_bg_color = palette.surface;
    visuals.faint_bg_color = palette.surface;
    visuals.code_bg_color = palette.surface;
    visuals.override_text_color = Some(palette.text);
    visuals.weak_text_color = Some(palette.secondary);
    visuals.hyperlink_color = palette.text;
    visuals.error_fg_color = palette.danger;
    visuals.warn_fg_color = palette.warning;
    visuals.selection.bg_fill = palette.accent.gamma_multiply(0.35);
    visuals.selection.stroke = Stroke::new(metrics.focus_width, palette.focus());
    visuals.window_stroke = Stroke::new(metrics.border_width, palette.outline);
    visuals.window_corner_radius = CornerRadius::same(metrics.dialog_radius.unwrap_or(RADIUS + 2));
    visuals.menu_corner_radius = CornerRadius::same(metrics.menu_radius);
    visuals.window_shadow = egui::epaint::Shadow {
        offset: [0, 6],
        blur: metrics.shadow_blur.unwrap_or(24),
        spread: 0,
        color: palette.shadow,
    };
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 4],
        blur: metrics.shadow_blur.unwrap_or(16),
        spread: 0,
        color: palette.shadow,
    };
    let corner = CornerRadius::same(metrics.input_radius.unwrap_or(RADIUS_SMALL + 2));
    for widget in [
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.corner_radius = corner;
        widget.bg_stroke = if palette.window.a() < 255 {
            Stroke::new(1.0, palette.outline)
        } else {
            Stroke::NONE
        };
        widget.fg_stroke = Stroke::new(1.0, palette.text);
        widget.expansion = 0.0;
    }
    visuals.widgets.noninteractive.corner_radius = corner;
    visuals.widgets.noninteractive.bg_fill = palette.panel;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, palette.outline);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, palette.text);
    visuals.widgets.inactive.bg_fill = palette.surface;
    visuals.widgets.inactive.weak_bg_fill = palette.surface;
    visuals.widgets.hovered.bg_fill = palette.surface_hover;
    visuals.widgets.hovered.weak_bg_fill = palette.surface_hover;
    visuals.widgets.active.bg_fill = palette.surface_active;
    visuals.widgets.active.weak_bg_fill = palette.surface_active;
    visuals.widgets.open.bg_fill = palette.surface_hover;
    visuals.widgets.open.weak_bg_fill = palette.surface_hover;
    visuals.text_cursor.stroke = Stroke::new(2.0, palette.accent);
    visuals.striped = false;
    visuals.slider_trailing_fill = true;
    visuals.handle_shape = egui::style::HandleShape::Circle;

    use egui::FontFamily::Monospace;
    use egui::{FontId, TextStyle};
    style.text_styles = [
        (TextStyle::Small, regular(11.5)),
        (TextStyle::Body, regular(14.0)),
        (TextStyle::Button, regular(14.0)),
        (TextStyle::Heading, regular(22.0)),
        (
            TextStyle::Monospace,
            FontId::new(13.0 * metrics.font_scale, Monospace),
        ),
    ]
    .into();
    style.spacing.item_spacing = Vec2::new(8.0, 6.0);
    style.spacing.button_padding = Style::padding(metrics.control_padding);
    style.spacing.interact_size = Vec2::new(40.0, 28.0);
    style.spacing.menu_margin = egui::Margin::same(metrics.menu_padding);
    style.spacing.window_margin = egui::Margin::same(metrics.dialog_padding.unwrap_or(16));
    style.spacing.scroll = egui::style::ScrollStyle {
        bar_width: 8.0,
        floating_width: 6.0,
        floating_allocated_width: 0.0,
        handle_min_length: 28.0,
        bar_inner_margin: 3.0,
        bar_outer_margin: 2.0,
        dormant_background_opacity: 0.0,
        dormant_handle_opacity: 0.0,
        active_background_opacity: 0.0,
        active_handle_opacity: 0.55,
        interact_handle_opacity: 0.85,
        foreground_color: true,
        ..egui::style::ScrollStyle::floating()
    };
    style.interaction.selectable_labels = false;
    style.interaction.tooltip_delay = 0.4;
    style.animation_time = crate::motion::ANIMATION_TIME;
    style.url_in_tooltip = false;
}

/// Inter at its four weights with the monochrome emoji face right behind it
/// (so every emoji wears the same style, ahead of egui's own pair), then the
/// installed faces for the scripts Inter lacks, drawn the way the desktop
/// renders text.
fn install_fonts(ctx: &egui::Context) {
    set_interface_font(ctx, None);
}

pub fn set_interface_font(ctx: &egui::Context, font: Option<fastframe_fonts::LocalFont>) {
    let emoji = egui::FontData::from_static(include_bytes!("../assets/fonts/NotoEmoji.ttf"));
    let mut setup =
        fastframe_fonts::FontSetup::default().companion("noto_emoji", std::sync::Arc::new(emoji));
    if let Some(font) = font {
        setup = setup.local_font(font);
    }
    let mut fonts = setup.definitions();
    fonts.font_data.insert(
        "spotdesk-default-font".into(),
        std::sync::Arc::new(egui::FontData::from_static(fastframe_fonts::INTER)),
    );
    fonts.families.insert(
        egui::FontFamily::Name("spotdesk-default-font".into()),
        vec![
            "spotdesk-default-font".into(),
            "inter".into(),
            "noto_emoji".into(),
        ],
    );

    text_rendering().apply_to(&mut fonts);
    ctx.set_fonts(fonts);
}

fastframe_icons::icons! {
    /// Every icon the interface draws. The shared Lucide icons come from
    /// fastframe-icons; the rest are SpotDesk's own files.
    pub enum Icon {
        prefix: "spotifast-icon-",
        directory: "../assets/icons/",
        ArrowLeft => lucide "arrow-left",
        ArrowRight => "arrow-right",
        AudioLines => "audio-lines",
        BadgeCheck => "badge-check",
        Bookmark => "bookmark",
        BookmarkFilled => "bookmark-filled",
        Car => "car",
        Cast => "cast",
        Check => lucide "check",
        Star => "star",
        ChevronDown => lucide "chevron-down",
        ChevronLeft => lucide "chevron-left",
        ChevronRight => lucide "chevron-right",
        ChevronUp => lucide "chevron-up",
        CircleAlert => lucide "circle-alert",
        TriangleAlert => "triangle-alert",
        Cookie => "cookie",
        CircleCheck => lucide "circle-check",
        CirclePlay => "circle-play",
        CirclePlus => "circle-plus",
        CircleX => lucide "circle-x",
        Clock => lucide "clock",
        Compass => "compass",
        Copy => lucide "copy",
        Disc => "disc-3",
        Ellipsis => lucide "ellipsis",
        Expand => "expand",
        Eye => "eye",
        EyeOff => "eye-off",
        ExternalLink => lucide "external-link",
        Folder => "folder",
        Gamepad => "gamepad-2",
        Globe => "globe",
        GripVertical => "grip-vertical",
        Headphones => "headphones",
        Heart => "heart",
        HeartFilled => "heart-filled",
        House => "house",
        Info => lucide "info",
        Laptop => "laptop",
        Library => "library",
        LibraryCollapse => "library-collapse",
        LibraryOpen => "library-open",
        LibraryExpand => "library-expand",
        LibraryRestore => "library-restore",
        LayoutGrid => "layout-grid",
        LayoutList => "layout-list",
        ListEnd => "list-end",
        ListFilter => "list-filter",
        ListMusic => "list-music",
        ListPlus => "list-plus",
        ListVideo => "list-video",
        Loader => "loader-circle",
        Lock => lucide "lock",
        LogOut => lucide "log-out",
        Mic => lucide "mic",
        Minus => lucide "minus",
        Monitor => lucide "monitor",
        MiniPlayer => "mini-player",
        Moon => lucide "moon",
        Music => "music",
        Pause => lucide "pause",
        PauseFilled => "pause-filled",
        PanelLeft => lucide "panel-left",
        Pin => lucide "pin",
        PinOff => lucide "pin-off",
        Pencil => lucide "pencil",
        Play => lucide "play",
        PlayFilled => "play-filled",
        Plus => lucide "plus",
        Radio => "radio",
        Refresh => lucide "refresh-cw",
        Repeat => "repeat",
        Repeat1 => "repeat-1",
        Search => lucide "search",
        Settings => lucide "settings",
        Share => "share",
        Shrink => "shrink",
        Shuffle => "shuffle",
        Spotify => "spotify",
        SkipBack => "skip-back",
        SkipBackFilled => "skip-back-filled",
        SkipForward => "skip-forward",
        SkipForwardFilled => "skip-forward-filled",
        Smartphone => lucide "smartphone",
        Sparkles => "sparkles",
        Speaker => "speaker",
        Square => "square",
        SquarePen => lucide "square-pen",
        Sun => lucide "sun",
        Tablet => "tablet",
        Trash => lucide "trash-2",
        TrendingUp => "trending-up",
        Tv => "tv",
        User => lucide "user",
        UserMinus => "user-minus",
        Users => lucide "users",
        Jam => "jam",
        Volume => "volume",
        Volume1 => "volume-1",
        Volume2 => lucide "volume-2",
        VolumeX => lucide "volume-x",
        Watch => "watch",
        WifiOff => "wifi-off",
        X => lucide "x",
        Zap => "zap",
    }
}

/// A static icon.
pub fn icon(ui: &mut egui::Ui, icon: Icon, size: f32, color: Color32) -> Response {
    ui.add(icon.image(color, size))
}

/// Paints an icon centred in `rect` without allocating space.
pub fn paint_icon(ui: &egui::Ui, icon: Icon, rect: egui::Rect, size: f32, color: Color32) {
    let icon_rect = egui::Rect::from_center_size(
        rect.center() + play_glyph_offset(icon, size),
        Vec2::splat(size),
    );
    icon.image(color, size).paint_at(ui, icon_rect);
}

/// Make keyboard focus visible without changing the control's layout.
pub fn focus_ring(ui: &egui::Ui, response: &Response) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect.expand(2.0),
            4.0,
            ui.visuals().selection.stroke,
            egui::StrokeKind::Outside,
        );
    }
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
}

/// The padding [`icon_button`] keeps around its glyph on every side. A
/// caller that places an icon button inside a fixed box must give the box
/// at least `size + ICON_BUTTON_PAD`: in a tighter one, egui clamps the
/// centered layout to the box's top edge and the glyph lands off-center.
pub const ICON_BUTTON_PAD: f32 = 12.0;

/// A frameless icon control whose colour lifts on hover.
pub fn icon_button(
    ui: &mut egui::Ui,
    icon: Icon,
    size: f32,
    color: Color32,
    hover: Color32,
    tooltip: &str,
) -> Response {
    let edge = size + ICON_BUTTON_PAD;
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(edge), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), tooltip)
    });
    if ui.is_rect_visible(rect) {
        let tint = if response.hovered() || response.has_focus() {
            hover
        } else {
            color
        };
        let scale = if response.is_pointer_button_down_on() {
            0.92
        } else {
            1.0
        };
        paint_icon(ui, icon, rect, size * scale, tint);
    }
    focus_ring(ui, &response);
    if tooltip.is_empty() {
        response
    } else {
        response.on_hover_text(tooltip)
    }
}

/// Horizontal offset that optically centers play triangles.
///
/// Lucide includes a 1/24-width shift; a measured 3% shift centers the icon at
/// SpotDesk's sizes. Use this everywhere instead of per-call adjustments.
pub fn play_glyph_offset(icon: Icon, icon_size: f32) -> Vec2 {
    if matches!(icon, Icon::PlayFilled | Icon::Play) {
        Vec2::new(icon_size * (0.03 - 1.0 / 24.0), 0.0)
    } else {
        Vec2::ZERO
    }
}

/// The app's mark, the same picture as the app icon: the polished green
/// disc with the play triangle, rasterised once per size by
/// `util::app_icon_rgba` and drawn wherever the app shows its logo.
pub fn logo(ui: &egui::Ui, center: egui::Pos2, diameter: f32) {
    let ppp = ui.ctx().pixels_per_point();
    let pixels = (diameter * ppp).ceil().max(1.0) as usize;
    let id = egui::Id::new(("spotdesk-logo", pixels));
    let texture = ui
        .ctx()
        .data(|data| data.get_temp::<egui::TextureHandle>(id))
        .unwrap_or_else(|| {
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [pixels, pixels],
                &crate::util::app_icon_rgba(pixels),
            );
            let texture =
                ui.ctx()
                    .load_texture("spotdesk-logo", image, egui::TextureOptions::LINEAR);
            ui.ctx()
                .data_mut(|data| data.insert_temp(id, texture.clone()));
            texture
        });
    let side = pixels as f32 / ppp;
    let rect = egui::Rect::from_center_size(center, Vec2::splat(side));
    ui.painter().image(
        texture.id(),
        rect,
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        Color32::WHITE,
    );
}

pub fn circle_button(
    ui: &mut egui::Ui,
    icon: Icon,
    diameter: f32,
    fill: Color32,
    fill_hover: Color32,
    icon_color: Color32,
    tooltip: &str,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), tooltip)
    });
    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let grow = if hovered { 1.05 } else { 1.0 };
        let radius = diameter / 2.0 * grow;
        let fill = if hovered { fill_hover } else { fill };
        ui.painter().circle_filled(rect.center(), radius, fill);
        let icon_size = diameter * 0.46;
        let offset = play_glyph_offset(icon, icon_size);
        let icon_rect =
            egui::Rect::from_center_size(rect.center() + offset, Vec2::splat(icon_size));
        icon.image(icon_color, icon_size).paint_at(ui, icon_rect);
    }
    focus_ring(ui, &response);
    if tooltip.is_empty() {
        response
    } else {
        response.on_hover_text(tooltip)
    }
}

/// A disc the size of a [`circle_button`] whose icon is replaced by a
/// spinner: the pressed play button itself shows that Spotify is reacting.
pub fn circle_spinner(
    ui: &mut egui::Ui,
    diameter: f32,
    fill: Color32,
    spin: Color32,
    tooltip: &str,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::hover());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::ProgressIndicator,
            ui.is_enabled(),
            tooltip,
        )
    });
    if ui.is_rect_visible(rect) {
        ui.painter()
            .circle_filled(rect.center(), diameter / 2.0, fill);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(
            egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
        ));
        spinner(&mut child, diameter * 0.55, spin);
    }
    if tooltip.is_empty() {
        response
    } else {
        response.on_hover_text(tooltip)
    }
}

/// A pill-shaped text button: filled for the primary action, outlined otherwise.
pub fn pill_button(ui: &mut egui::Ui, palette: &Palette, label: &str, primary: bool) -> Response {
    pill_button_icon(ui, palette, label, primary, None)
}

pub fn pill_button_icon(
    ui: &mut egui::Ui,
    palette: &Palette,
    label: &str,
    primary: bool,
    icon: Option<Icon>,
) -> Response {
    pill_button_style(ui, palette, label, primary, icon, None)
}

pub fn follow_button(ui: &mut egui::Ui, palette: &Palette, label: &str) -> Response {
    let mut colors = *palette;
    colors.text = palette.accent;
    let response = pill_button_outline(ui, &colors, label, None, palette.accent);
    if response.hovered() {
        ui.painter().rect_filled(
            response.rect.shrink(1.0),
            response.rect.height() / 2.0,
            palette.accent.gamma_multiply(0.15),
        );
    }
    response
}

pub fn pill_button_outline(
    ui: &mut egui::Ui,
    palette: &Palette,
    label: &str,
    icon: Option<Icon>,
    border: Color32,
) -> Response {
    pill_button_style(ui, palette, label, false, icon, Some([border, border]))
}

/// An unfilled destructive action, highlighted only while hovered.
pub fn pill_button_danger(ui: &mut egui::Ui, palette: &Palette, label: &str) -> Response {
    pill_button_style(
        ui,
        palette,
        label,
        false,
        None,
        Some([palette.outline, palette.danger]),
    )
}

fn pill_button_style(
    ui: &mut egui::Ui,
    palette: &Palette,
    label: &str,
    primary: bool,
    icon: Option<Icon>,
    border: Option<[Color32; 2]>,
) -> Response {
    let font = semibold(13.0);
    let destructive = border == Some([palette.danger, palette.danger]);
    let color = if primary {
        palette.on_primary()
    } else if destructive {
        palette.danger
    } else {
        palette.text
    };
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, color);
    let padding = Style::padding(palette.style.button_padding);
    let icon_width = if icon.is_some() { 22.0 } else { 0.0 };
    let size = galley.size() + padding * 2.0 + vec2(icon_width, 0.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let hover_ink = border
            .filter(|colors| colors[0] != colors[1] && hovered)
            .map(|colors| colors[1]);
        let danger_fill = destructive && (hovered || response.is_pointer_button_down_on());
        let color = if danger_fill {
            contrasting_ink(palette.danger)
        } else {
            hover_ink.unwrap_or(color)
        };
        let radius = palette
            .style
            .button_radius
            .map(f32::from)
            .unwrap_or(rect.height() / 2.0);
        if danger_fill {
            ui.painter().rect_filled(rect, radius, palette.danger);
        } else if primary {
            let fill = if response.is_pointer_button_down_on() {
                palette.primary_pressed()
            } else if hovered {
                palette.primary_hover()
            } else {
                palette.primary()
            };
            ui.painter().rect_filled(rect, radius, fill);
            glass_control_edge(ui, palette, rect, radius);
        } else {
            let stroke_color = border
                .map(|colors| colors[usize::from(hovered)])
                .unwrap_or(if hovered { palette.text } else { palette.dim });
            ui.painter().rect_stroke(
                rect,
                radius,
                Stroke::new(palette.style.border_width, stroke_color),
                egui::StrokeKind::Inside,
            );
        }
        if let Some(icon) = icon {
            let icon_rect = Rect::from_center_size(
                pos2(rect.left() + padding.x + 8.0, rect.center().y),
                Vec2::splat(16.0),
            );
            paint_icon(ui, icon, icon_rect, 16.0, color);
        }
        let pos = rect.center() - galley.size() / 2.0 + vec2(icon_width / 2.0, 0.0);
        if hover_ink.is_some() || danger_fill {
            ui.painter()
                .galley_with_override_text_color(pos, galley, color);
        } else {
            ui.painter().galley(pos, galley, color);
        }
    }
    focus_ring(ui, &response);
    response
}

/// A muted button with an icon and label, for row and header actions.
pub fn soft_button(
    ui: &mut egui::Ui,
    palette: &Palette,
    icon: Option<Icon>,
    label: &str,
    active: bool,
) -> Response {
    soft_button_inner(ui, palette, icon, label, active, false, None).0
}

pub fn soft_button_outline(
    ui: &mut egui::Ui,
    palette: &Palette,
    label: &str,
    active: bool,
) -> Response {
    soft_button_inner(
        ui,
        palette,
        None,
        label,
        active,
        false,
        Some(if active {
            palette.accent
        } else {
            palette.secondary
        }),
    )
    .0
}

/// A [`soft_button`] whose icon turns into a cross on hover, allowing the
/// entry to be dismissed. The returned flag reports clicks on that cross.
pub fn soft_button_dismiss(
    ui: &mut egui::Ui,
    palette: &Palette,
    icon: Icon,
    label: &str,
) -> (Response, bool) {
    soft_button_inner(ui, palette, Some(icon), label, false, true, None)
}

/// The width `soft_button` gives a button without an icon, for laying out
/// a row of them before drawing it.
pub fn soft_button_width(ui: &egui::Ui, label: &str) -> f32 {
    let galley = crate::bidi::layout_line(ui.painter(), label, medium(13.0), Color32::WHITE);
    galley.size().x
        + ui.ctx()
            .data(|data| data.get_temp::<Style>(egui::Id::new("theme-control-style")))
            .unwrap_or_default()
            .chip_padding[0]
            * 2.0
}

fn glass_control_edge(ui: &egui::Ui, palette: &Palette, rect: Rect, radius: f32) {
    if palette.window.a() == 255 {
        return;
    }
    let edge = if palette.dark {
        Color32::from_white_alpha(70)
    } else {
        Color32::from_black_alpha(35)
    };
    ui.painter().rect_stroke(
        rect,
        radius,
        Stroke::new(1.0, edge),
        egui::StrokeKind::Inside,
    );
    let inset = rect.shrink(1.0);
    ui.painter().rect_stroke(
        inset,
        (radius - 1.0).max(0.0),
        Stroke::new(
            1.0,
            Color32::from_white_alpha(if palette.dark { 45 } else { 170 }),
        ),
        egui::StrokeKind::Inside,
    );
}

fn soft_button_inner(
    ui: &mut egui::Ui,
    palette: &Palette,
    icon: Option<Icon>,
    label: &str,
    active: bool,
    dismissible: bool,
    border: Option<Color32>,
) -> (Response, bool) {
    let font = medium(13.0);
    let color = if border.is_some() && active {
        palette.accent
    } else if active && palette.window.a() == 255 {
        palette.window
    } else {
        palette.text
    };
    let galley = crate::bidi::layout_line(ui.painter(), label, font, color);
    let icon_size = palette.style.icon_size * 15.0 / 16.0;
    let icon_width = if icon.is_some() { icon_size + 6.0 } else { 0.0 };
    let padding = Style::padding(palette.style.chip_padding);
    let size = Vec2::new(galley.size().x + icon_width, galley.size().y) + padding * 2.0;
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.left() + padding.x + icon_size / 2.0, rect.center().y),
        Vec2::splat(icon_size),
    );
    // Claimed after the button, so the cross sits on top and keeps its own click.
    let dismiss = (dismissible && icon.is_some()).then(|| {
        let dismiss = ui.interact(
            icon_rect.expand(3.0),
            response.id.with("dismiss"),
            Sense::click(),
        );
        dismiss.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Button,
                ui.is_enabled(),
                format!("Remove {label}"),
            )
        });
        dismiss
    });
    let dismissed = dismiss.as_ref().is_some_and(Response::clicked);
    let over_dismiss = dismiss
        .as_ref()
        .is_some_and(|dismiss| dismiss.hovered() || dismiss.has_focus());
    if ui.is_rect_visible(rect) {
        let hovered = response.hovered() || over_dismiss;
        let fill = if active && palette.window.a() < 255 {
            palette.surface_active
        } else if active {
            palette.text
        } else if hovered {
            palette.surface_hover
        } else {
            palette.surface
        };
        let radius = palette
            .style
            .chip_radius
            .map(f32::from)
            .unwrap_or(rect.height() / 2.0);
        if let Some(border) = border {
            ui.painter().rect_stroke(
                rect,
                radius,
                Stroke::new(palette.style.border_width.max(1.0), border),
                egui::StrokeKind::Inside,
            );
        } else {
            ui.painter().rect_filled(rect, radius, fill);
            glass_control_edge(ui, palette, rect, radius);
        }
        let mut x = rect.left() + padding.x;
        if let Some(icon) = icon {
            let icon = if dismiss.is_some() && hovered {
                Icon::X
            } else {
                icon
            };
            icon.image(color, icon_size).paint_at(ui, icon_rect);
            x += icon_width;
        }
        let pos = egui::pos2(x, rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(pos, galley, color);
    }
    focus_ring(ui, &response);
    if let Some(dismiss) = dismiss {
        focus_ring(ui, &dismiss);
    }
    (response, dismissed)
}

/// Asks for the next frame `interval` from now.
///
/// egui takes one predicted frame off every delayed repaint, and egui-winit
/// leaves that prediction at 1/60 s whatever the display, so asking egui for
/// 33 ms brought the frame back after 16 ms. The prediction is added back
/// here, for animations that mean to run slower than the display.
pub fn repaint_after(ctx: &egui::Context, interval: std::time::Duration) {
    let predicted = ctx.input(|input| input.predicted_dt);
    ctx.request_repaint_after(interval + std::time::Duration::from_secs_f32(predicted));
}

/// Asks for a moving visualiser's next frame at `rate` frames a second, from
/// [`crate::power::visualiser_fps`]: 0 is the display's own rate, and `None`
/// asks for nothing, since nobody can see it.
pub fn visualiser_frame(ctx: &egui::Context, rate: Option<u32>) {
    let Some(rate) = rate else {
        return;
    };
    if rate == 0 {
        // The display paces it, through the vsync swap or, on Wayland, the
        // compositor's frame callback that eframe waits for.
        ctx.request_repaint();
        return;
    }
    let interval = 1.0 / f64::from(rate);
    let id = egui::Id::new("visualiser-frame-due");
    let now = ctx.input(|input| input.time);
    let pass = ctx.cumulative_pass_nr();
    let (mut due, seen) = ctx
        .data(|data| data.get_temp::<(f64, u64)>(id))
        .unwrap_or((now, u64::MAX));
    // Count each pass once, however many visualisers it draws.
    if seen != pass {
        due = next_beat(due, now, interval);
    }
    ctx.data_mut(|data| data.insert_temp(id, (due, pass)));
    let wait = due - now;
    if wait <= 0.0 {
        ctx.request_repaint();
    } else {
        repaint_after(ctx, std::time::Duration::from_secs_f64(wait));
    }
}

/// When the frame after one drawn at `now` is due, when this one was `due`.
///
/// Frames are due on a fixed beat, each one interval after the last was due
/// rather than after it was drawn, so a rate the display does not divide
/// evenly (60 on a 144 Hz screen) still averages out to the rate asked for,
/// and a rate equal to the display's does not slip to every other refresh.
/// A frame up to a millisecond early counts as on time; one drawn before
/// that (something else asked for it) keeps the beat; and after a pause
/// the beat starts again from now rather than rushing to catch up.
fn next_beat(due: f64, now: f64, interval: f64) -> f64 {
    if now + 0.001 < due {
        due
    } else if now - due > interval {
        now + interval
    } else {
        due + interval
    }
}

/// An animated busy indicator paced independently of the graphics driver.
pub fn spinner(ui: &mut egui::Ui, size: f32, color: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(33));
        let radius = size / 2.0 - 2.0;
        let start = ui.input(|input| input.time) * std::f64::consts::TAU * 1.2;
        let sweep = 250_f64.to_radians();
        let points = (0..20)
            .map(|index| {
                let angle = start + sweep * f64::from(index) / 19.0;
                let (sin, cos) = angle.sin_cos();
                rect.center() + radius * egui::vec2(cos as f32, sin as f32)
            })
            .collect();
        ui.painter()
            .add(egui::Shape::line(points, Stroke::new(2.0, color)));
    }
    response
}

/// Truncated single-line text in a given font and colour.
pub fn text(
    ui: &mut egui::Ui,
    text: impl Into<String>,
    font: egui::FontId,
    color: Color32,
) -> Response {
    let text = text.into();
    if crate::bidi::is_rtl(&text) {
        // Laid out here so a cut lands at the reading end, on the left.
        let galley = crate::bidi::layout(
            ui.painter(),
            &text,
            font,
            color,
            ui.available_width(),
            1,
            Some(crate::bidi::ELLIPSIS),
        );
        return ui.add(egui::Label::new(galley).selectable(false));
    }
    ui.add(
        egui::Label::new(egui::RichText::new(text).font(font).color(color))
            .truncate()
            .selectable(false),
    )
}

/// Single-line text that acts like a link: underlines on hover, clickable.
pub fn link(
    ui: &mut egui::Ui,
    text: impl Into<String>,
    font: egui::FontId,
    color: Color32,
) -> Response {
    let text = text.into();
    let response = if crate::bidi::is_rtl(&text) {
        let galley = crate::bidi::layout(
            ui.painter(),
            &text,
            font,
            color,
            ui.available_width(),
            1,
            Some(crate::bidi::ELLIPSIS),
        );
        ui.add(
            egui::Label::new(galley)
                .selectable(false)
                .sense(Sense::click()),
        )
    } else {
        ui.add(
            egui::Label::new(egui::RichText::new(text.clone()).font(font).color(color))
                .truncate()
                .selectable(false)
                .sense(Sense::click()),
        )
    };
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Link, ui.is_enabled(), &text));
    focus_ring(ui, &response);
    if response.hovered() {
        let rect = response.rect;
        ui.painter()
            .hline(rect.x_range(), rect.bottom() - 1.0, Stroke::new(1.0, color));
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn section_title(ui: &mut egui::Ui, palette: &Palette, label: &str) -> Response {
    text(ui, label, bold(17.0), palette.text)
}

pub fn subtle(ui: &mut egui::Ui, palette: &Palette, label: &str) -> Response {
    text(ui, label, regular(13.0), palette.secondary)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translucent_controls_keep_their_edges_without_a_bright_top_line() {
        for dark in [false, true] {
            let ctx = egui::Context::default();
            let mut palette = if dark {
                Palette::dark()
            } else {
                Palette::light()
            };
            palette.window = palette.window.gamma_multiply(0.7);
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                glass_control_edge(
                    ui,
                    &palette,
                    egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(80.0, 30.0)),
                    14.0,
                );
            });
            assert!(
                !output
                    .shapes
                    .iter()
                    .any(|shape| matches!(shape.shape, egui::Shape::LineSegment { .. }))
            );
            assert_eq!(
                output
                    .shapes
                    .iter()
                    .filter(|shape| matches!(shape.shape, egui::Shape::Rect(_)))
                    .count(),
                2
            );
            output.textures_delta.clear();
        }
    }

    #[test]
    fn fullscreen_light_accent_reads_over_dark_art_without_losing_the_selected_fill() {
        for rgb in [
            [30, 215, 96],
            [255, 220, 0],
            [180, 60, 210],
            [240, 240, 240],
        ] {
            let palette = super::Palette::light().with_lyrics_accent(rgb);
            assert!(
                super::contrast_ratio(
                    palette.accent,
                    super::Color32::from_gray(super::LYRICS_LIGHT_VEIL_ALPHA)
                ) >= 4.5
            );
            assert_eq!(
                palette.primary(),
                super::Color32::from_rgb(rgb[0], rgb[1], rgb[2])
            );
            assert_eq!(palette.window, super::Palette::light().window);
        }
    }

    /// The logo drawn in the app is the app icon's own picture, not a
    /// disc in the theme's accent colour: it uploads the icon's pixels.
    #[test]
    fn the_logo_in_the_app_is_the_app_icon() {
        // #given the logo drawn 40 points wide at twice the pixel density
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(2.0);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            logo(ui, egui::pos2(40.0, 40.0), 40.0);
        });

        // #then the frame uploads the icon rasterised at that size
        let uploaded = output
            .textures_delta
            .set
            .values()
            .flat_map(|deltas| deltas.iter())
            .find_map(|delta| match &delta.image {
                egui::ImageData::Color(image) if image.size == [80, 80] => Some(image.clone()),
                _ => None,
            });
        output.textures_delta.clear();
        let uploaded = uploaded.expect("the logo's texture");
        let icon = crate::util::app_icon_rgba(80);
        for (x, y) in [(42, 10), (47, 42), (42, 4)] {
            let expected = &icon[(y * 80 + x) * 4..(y * 80 + x) * 4 + 4];
            let expected =
                Color32::from_rgba_unmultiplied(expected[0], expected[1], expected[2], expected[3]);
            assert_eq!(uploaded.pixels[y * 80 + x], expected, "pixel {x},{y}");
        }
    }

    /// Palette files name the sixteen colours every app shares and
    /// SpotDesk's own `tint`, and only those: a typo is an invalid file,
    /// not an ignored colour.
    #[test]
    fn palette_files_set_every_base_colour() {
        use fastframe_theme::Palette as _;
        for name in fastframe_theme::BASE_COLORS.iter().chain(&["tint"]) {
            let mut palette = Palette::dark();
            assert!(palette.set(name, Color32::from_rgb(1, 2, 3)), "{name}");
            assert_ne!(palette, Palette::dark(), "{name}");
        }
        assert!(!Palette::dark().set("typo", Color32::RED));
        assert_eq!(Palette::dark().tint, Color32::TRANSPARENT);
        assert_eq!(Palette::light().tint, Color32::TRANSPARENT);
        let light: Palette =
            fastframe_theme::parse_palette(r##"{"base":"light","colors":{"accent":"#8c3fa5"}}"##)
                .unwrap();
        assert!(!light.dark);
        assert_eq!(light.accent, Color32::from_rgb(140, 63, 165));
        assert_eq!(light.window, Palette::light().window);
    }

    /// Ristretto's brown window must not open blue-grey menus.
    #[test]
    fn menus_follow_a_palette_that_leaves_overlay_out() {
        let shared: Palette = fastframe_theme::presets::themes()
            .find(|theme: &CustomTheme| theme.filename == "Ristretto.json")
            .unwrap()
            .palette;
        let [r, _, b, _] = shared.overlay.to_array();
        assert!(r > b, "{:?}", shared.overlay);
        assert_ne!(shared.overlay, Palette::dark().overlay);

        let latte: Palette = fastframe_theme::parse_palette(
            r##"{"base":"light","colors":{"window":"#eff1f5","panel":"#edeff3"}}"##,
        )
        .unwrap();
        assert_eq!(latte.overlay, latte.panel);

        let own: Palette = fastframe_theme::parse_palette(
            r##"{"colors":{"window":"#2c2525","overlay":"#010203"}}"##,
        )
        .unwrap();
        assert_eq!(own.overlay, Color32::from_rgb(1, 2, 3));
        let accent_only: Palette =
            fastframe_theme::parse_palette(r##"{"colors":{"accent":"#8c3fa5"}}"##).unwrap();
        assert_eq!(accent_only.overlay, Palette::dark().overlay);
    }

    /// Compared line by line: a Windows checkout may turn the files' line
    /// endings into CRLF, which no Linux package ships.
    #[test]
    fn the_shipped_omarchy_files_are_the_shared_ones() {
        let lines = |text: &str| text.replace("\r\n", "\n");
        assert_eq!(
            lines(include_str!("../contrib/omarchy/spotdesk-theme")),
            lines(&fastframe_theme::omarchy::hook_script("spotdesk"))
        );
        assert_eq!(
            lines(include_str!("omarchy_template_v1.json.tpl")),
            lines(fastframe_theme::omarchy::BASE_TEMPLATE)
        );
    }

    /// SpotDesk's own template takes Omarchy's semantic shades: the panels
    /// its darker background, selections its selection, outlines its muted
    /// colour, menus its lighter background.
    #[test]
    fn the_omarchy_template_uses_the_themes_own_shades() {
        let colors = "accent\t#7fbbb3\nbackground\t#2d353b\ndark_background\t#21272c\n\
            darker_background\t#181d20\nlighter_background\t#343f44\nforeground\t#d3c6aa\n\
            muted\t#475258\nselection\t#3d484d\nred\t#e67e80\nyellow\t#dbbc7f\nmode\tdark\n";
        let text = fastframe_theme::omarchy::render_seed::<Palette>(
            include_str!("../contrib/omarchy/spotdesk.json.tpl"),
            colors,
        )
        .unwrap();
        let palette: Palette = fastframe_theme::parse_palette(&text).unwrap();
        assert!(palette.dark);
        assert_eq!(palette.window, Color32::from_rgb(0x2d, 0x35, 0x3b));
        assert_eq!(palette.panel, Color32::from_rgb(0x21, 0x27, 0x2c));
        assert_eq!(palette.surface_active, Color32::from_rgb(0x3d, 0x48, 0x4d));
        assert_eq!(palette.outline, Color32::from_rgb(0x3a, 0x44, 0x4a));
        assert_eq!(palette.accent, Color32::from_rgb(0x7f, 0xbb, 0xb3));
        assert!(palette.tint.a() > 0 && palette.tint.a() < 64);
        assert!(palette.shadow.a() < 255);
    }

    #[test]
    fn every_catalog_problem_has_a_sentence() {
        let catalog = Catalog::default();
        assert_eq!(catalog_detail(&catalog, Locale::English, None), "");
        assert!(
            catalog_detail(&catalog, Locale::English, Some("gone.json")).contains("last usable")
        );
    }

    /// A palette replaces egui's visuals, which must not take back the
    /// desktop's text rendering: on Linux, linear coverage in both themes.
    #[test]
    fn palettes_keep_the_desktops_text_rendering() {
        for palette in [Palette::dark(), Palette::light()] {
            let ctx = egui::Context::default();
            apply(&ctx, &palette);
            let options = ctx.global_style().visuals.text_options;
            assert_eq!(
                options.color_transfer_function,
                text_rendering().color_transfer_function(palette.dark),
                "dark: {}",
                palette.dark
            );
            if cfg!(target_os = "linux") {
                assert_eq!(
                    options.color_transfer_function,
                    egui::epaint::FontColorTransferFunction::Off
                );
            }
            assert!(options.subpixel_binning);
        }
    }

    /// Native desktop apps keep the arrow over buttons and switch to the
    /// hand only over links (#508).
    #[test]
    fn only_links_show_the_hand_cursor() {
        let ctx = egui::Context::default();
        install(&ctx);
        let palette = Palette::dark();
        let draw = |ctx: &egui::Context, pointer: Option<egui::Pos2>| {
            let mut rects = (egui::Rect::NOTHING, egui::Rect::NOTHING);
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(400.0, 200.0),
                )),
                events: pointer
                    .map(|at| vec![egui::Event::PointerMoved(at)])
                    .unwrap_or_default(),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                rects.0 = pill_button(ui, &palette, "Play", true).rect;
                rects.1 = link(ui, "Bonobo", regular(14.0), palette.text).rect;
            });
            output.textures_delta.clear();
            (rects, output.platform_output.cursor_icon)
        };
        draw(&ctx, None);
        let ((button, link_rect), _) = draw(&ctx, None);
        let (_, over_button) = draw(&ctx, Some(button.center()));
        assert_eq!(over_button, egui::CursorIcon::Default);
        let (_, over_link) = draw(&ctx, Some(link_rect.center()));
        assert_eq!(over_link, egui::CursorIcon::PointingHand);
    }

    #[test]
    fn a_local_palette_keeps_spotifasts_widget_style_local() {
        let ctx = egui::Context::default();
        apply(&ctx, &Palette::light());
        let dark = Palette::dark();
        let mut output = ctx.run_ui(Default::default(), |ui| {
            apply_local(ui, &dark);
            let style = ui.style();
            assert!(style.visuals.dark_mode);
            assert_eq!(
                style.visuals.widgets.inactive.corner_radius,
                CornerRadius::same(RADIUS_SMALL + 2)
            );
            assert_eq!(
                style.visuals.selection.stroke,
                Stroke::new(1.0, dark.accent)
            );
            assert_eq!(style.spacing.button_padding, Vec2::new(12.0, 6.0));
        });
        output.textures_delta.clear();
        assert!(!ctx.global_style().visuals.dark_mode);
    }

    #[test]
    fn fonts_install_and_layout_emojis() {
        let ctx = egui::Context::default();
        install(&ctx);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let galley = ui.painter().layout_no_wrap(
                "Rosewood 🔥 Otomo 🎵 ❤️ 🚀".to_string(),
                regular(14.0),
                Color32::WHITE,
            );
            assert!(galley.rows[0].glyphs.len() >= 5);
        });
        output.textures_delta.clear();
    }

    /// The monochrome emoji face comes right after Inter at every weight
    /// and in the monospace family, ahead of egui's own emoji pair.
    #[test]
    fn the_emoji_face_follows_inter_everywhere() {
        let ctx = egui::Context::default();
        install(&ctx);
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        let fonts = ctx.fonts(|fonts| fonts.definitions().clone());
        for weight in fastframe_fonts::Weight::ALL {
            let family = &fonts.families[&weight.family()];
            assert_eq!(family[..2], [weight.name(), "noto_emoji"], "{weight:?}");
        }
        assert_eq!(
            fonts.families[&egui::FontFamily::Monospace][1],
            "noto_emoji"
        );
    }

    #[test]
    fn fonts_install_and_layout_mixed_cjk() {
        let ctx = egui::Context::default();
        install(&ctx);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let galley = ui.painter().layout_no_wrap(
                "Track 87: 恋におちて -Fall in love- (Live)".to_string(),
                regular(14.0),
                Color32::WHITE,
            );
            assert!(!galley.rows.is_empty());
            assert!(galley.rows[0].glyphs.len() >= 10);
        });
        output.textures_delta.clear();
    }

    /// An animation asking for its next frame in 33 ms gets it in 33 ms, not
    /// in the 16 ms left after egui's predicted frame.
    #[test]
    fn a_timed_repaint_waits_the_whole_interval() {
        let ctx = egui::Context::default();
        let delays = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let seen = std::sync::Arc::clone(&delays);
        ctx.set_request_repaint_callback(move |info| seen.lock().unwrap().push(info.delay));
        repaint_after(&ctx, std::time::Duration::from_millis(33));
        let delays = delays.lock().unwrap();
        assert_eq!(delays.len(), 1);
        let ms = delays[0].as_secs_f64() * 1_000.0;
        assert!((ms - 33.0).abs() < 0.5, "{ms} ms");
    }

    /// A visualiser nobody can see asks for no frames at all.
    #[test]
    fn an_unseen_visualiser_asks_for_no_frame() {
        let ctx = egui::Context::default();
        let asked = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let seen = std::sync::Arc::clone(&asked);
        ctx.set_request_repaint_callback(move |_| {
            seen.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        });
        visualiser_frame(&ctx, None);
        assert_eq!(asked.load(std::sync::atomic::Ordering::Relaxed), 0);
        visualiser_frame(&ctx, Some(30));
        assert_eq!(asked.load(std::sync::atomic::Ordering::Relaxed), 1);
    }

    /// Frames drawn in one second of a display refreshing `hz` times, when
    /// the visualiser asks for `rate`: each frame lands on the first refresh
    /// at or after it is due.
    fn frames_in_a_second(hz: u32, rate: u32) -> u32 {
        let refresh = 1.0 / f64::from(hz);
        let interval = 1.0 / f64::from(rate);
        let mut due = 0.0;
        let mut drawn = 0;
        for tick in 0..hz {
            let now = f64::from(tick) * refresh;
            if now + 0.001 >= due {
                drawn += 1;
                due = next_beat(due, now, interval);
            }
        }
        drawn
    }

    /// The beat holds the rate asked for whether or not the display divides
    /// it, and a rate equal to the display's draws every refresh.
    #[test]
    fn the_visualiser_keeps_its_beat_on_any_display() {
        assert_eq!(frames_in_a_second(144, 144), 144, "no slipped refreshes");
        assert_eq!(frames_in_a_second(60, 60), 60);
        assert_eq!(frames_in_a_second(144, 72), 72);
        let sixty = frames_in_a_second(144, 60);
        assert!((59..=61).contains(&sixty), "60 on 144 Hz drew {sixty}");
        let thirty = frames_in_a_second(165, 30);
        assert!((29..=31).contains(&thirty), "30 on 165 Hz drew {thirty}");
        assert_eq!(frames_in_a_second(60, 144), 60, "never above the display");
    }

    /// A frame something else asked for keeps the beat, and a pause starts
    /// it again from now instead of rushing frames to catch up.
    #[test]
    fn the_visualiser_beat_ignores_extra_frames_and_restarts_after_a_pause() {
        let interval = 1.0 / 60.0;
        assert_eq!(next_beat(1.0, 0.99, interval), 1.0, "early frame");
        assert_eq!(next_beat(1.0, 1.0, interval), 1.0 + interval);
        assert_eq!(
            next_beat(1.0, 5.0, interval),
            5.0 + interval,
            "after a pause"
        );
    }
}

#[cfg(test)]
mod bundled_theme_tests {
    use super::*;
    #[test]
    fn shipped_theme_policies_lock_the_intended_source_and_typography() {
        for body in [
            include_str!("../assets/themes/Spotify.theme"),
            include_str!("../assets/themes/Glassy.theme"),
        ] {
            let palette = Modes::parse(body).unwrap().dark.unwrap();
            assert_eq!(palette.style.accent_policy(), AccentPolicy::Theme);
            assert_eq!(palette.with_accent([255, 0, 0]), palette);
        }
        let palette = Modes::parse(include_str!("../assets/themes/Material You.theme"))
            .unwrap()
            .dark
            .unwrap();
        assert_eq!(palette.style.accent_policy(), AccentPolicy::Artwork);
        assert_ne!(palette.with_material_artwork([255, 0, 0]), palette);
        assert_eq!(palette.with_accent([255, 0, 0]), palette);
        for body in [
            include_str!("../assets/themes/Flipper Zero.theme"),
            include_str!("../assets/themes/Commodore 64.theme"),
        ] {
            let palette = Modes::parse(body).unwrap().dark.unwrap();
            assert!(!palette.style.allow_font_override);
            assert!(palette.style.monospace);
        }
    }

    #[test]
    fn glassy_selection_keeps_a_translucent_surface_and_neutral_ink() {
        let modes = Modes::parse(include_str!("../assets/themes/Glassy.theme")).unwrap();
        assert!(modes.light.is_none());
        assert!(!modes.both());
        assert!(
            BUNDLED_MODE_THEMES
                .iter()
                .any(|(name, _)| *name == "Glassy.theme")
        );
        for palette in modes.light.into_iter().chain(modes.dark) {
            let ctx = egui::Context::default();
            install(&ctx);
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let _ = soft_button(ui, &palette, None, "Selected", true);
            });
            output.textures_delta.clear();
            assert!(output.shapes.iter().any(|shape| matches!(&shape.shape,
                egui::Shape::Rect(rect) if rect.fill == palette.surface_active
            )));
            assert!(!output.shapes.iter().any(|shape| matches!(&shape.shape,
                egui::Shape::Rect(rect) if rect.fill == palette.text
            )));
            assert!(palette.surface_active.a() < 255);
        }
    }

    #[test]
    fn style_metrics_reach_native_widgets_and_shared_buttons() {
        let ctx = egui::Context::default();
        install(&ctx);
        let mut palette = Palette::dark();
        let draw = |palette: &Palette| {
            apply(&ctx, palette);
            let mut size = Vec2::ZERO;
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                size = pill_button(ui, palette, "Save changes", true).rect.size();
            });
            output.textures_delta.clear();
            size
        };
        let original = draw(&palette);
        palette.style = Style::parse(
            br#"{"button_padding":[22,12],"button_radius":4,
            "menu_radius":3,"input_radius":2,"control_padding":[8,5],
            "font_scale":1.2,"monospace":true}"#,
        )
        .unwrap();
        let changed = draw(&palette);
        assert!(changed.y > original.y);
        assert!(changed.x > original.x);
        assert_eq!(
            ctx.global_style().visuals.menu_corner_radius,
            CornerRadius::same(3)
        );
        assert_eq!(ctx.global_style().spacing.button_padding, vec2(8.0, 5.0));
        assert_eq!(regular(14.0).family, egui::FontFamily::Monospace);
        assert!((regular(14.0).size - 16.8).abs() < 0.01);
        let cached = serde_json::to_value(palette).unwrap();
        assert_eq!(
            serde_json::from_value::<Palette>(cached).unwrap().style,
            palette.style
        );
        let mut invalid = serde_json::to_value(palette).unwrap();
        invalid["style"]["font_scale"] = serde_json::json!(10);
        assert!(serde_json::from_value::<Palette>(invalid).is_err());
        apply(&ctx, &Palette::dark());
    }

    #[test]
    fn user_accents_keep_foregrounds_readable_and_status_roles_intact() {
        for base in [Palette::light(), Palette::dark()] {
            for rgb in [
                [0, 0, 0],
                [255, 255, 255],
                [255, 240, 0],
                [190, 30, 220],
                [0, 100, 255],
            ] {
                let palette = base.with_accent(rgb);
                assert_eq!(palette.primary(), Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
                for background in [
                    palette.primary(),
                    palette.primary_hover(),
                    palette.primary_pressed(),
                ] {
                    assert!(super::contrast_ratio(palette.on_primary(), background) >= 4.5);
                }
                for background in [base.window, base.panel, base.surface] {
                    assert!(super::contrast_ratio(palette.accent, background) >= 4.5);
                }
                assert!(super::contrast_ratio(palette.control_knob(), palette.accent) >= 4.5);
                assert_eq!(palette.success(), base.success());
                assert_eq!(palette.danger, base.danger);
                assert_eq!(palette.warning, base.warning);
                assert_eq!(palette.info(), base.info());
            }
        }
    }

    #[test]
    fn outlined_recent_button_keeps_a_transparent_fill_in_both_states() {
        for palette in [Palette::dark(), Palette::light()] {
            for active in [false, true] {
                let ctx = egui::Context::default();
                install(&ctx);
                apply(&ctx, &palette);
                let mut rect = Rect::NOTHING;
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 200.0))),
                        ..Default::default()
                    },
                    |ui| {
                        rect = soft_button_outline(ui, &palette, "Recent", active).rect;
                    },
                );
                output.textures_delta.clear();
                fn outlined(shape: &egui::Shape, rect: Rect) -> bool {
                    match shape {
                        egui::Shape::Rect(shape) if shape.rect == rect => {
                            assert_eq!(shape.fill, Color32::TRANSPARENT);
                            shape.stroke.width >= 1.0
                        }
                        egui::Shape::Vec(shapes) => {
                            shapes.iter().any(|shape| outlined(shape, rect))
                        }
                        _ => false,
                    }
                }
                assert!(
                    output
                        .shapes
                        .iter()
                        .any(|shape| outlined(&shape.shape, rect))
                );
            }
        }
    }

    #[test]
    fn semantic_roles_inherit_legacy_palettes_and_survive_old_caches() {
        let legacy: Palette = fastframe_theme::parse_palette(
            r##"{"colors":{"accent":"#123456","accent_hover":"#234567","on_accent":"#ffffff"}}"##,
        )
        .unwrap();
        assert_eq!(legacy.primary(), legacy.accent);
        assert_eq!(legacy.primary_hover(), legacy.accent_hover);
        assert_eq!(legacy.on_primary(), legacy.on_accent);
        assert_eq!(legacy.success(), legacy.accent);
        assert_eq!(legacy.focus(), legacy.accent);
        let cached = serde_json::to_value(legacy).unwrap();
        assert!(cached.get("primary").is_none());
        let restored: Palette = serde_json::from_value(cached).unwrap();
        assert_eq!(restored, legacy);
        assert_eq!(restored.primary(), legacy.accent);
    }

    #[test]
    fn semantic_roles_are_independent_and_follow_artwork_views() {
        let palette: Palette = fastframe_theme::parse_palette(
            r##"{"colors":{
            "accent":"#112233","primary":"#445566","primary_hover":"#556677",
            "primary_pressed":"#667788","on_primary":"#ffffff","success":"#227744",
            "info":"#225588","focus":"#ffcc00","control_knob":"#eeeeee",
            "on_image":"#dddddd","artwork_background":"#010203","warn":"#ddaa11"
        }}"##,
        )
        .unwrap();
        assert_ne!(palette.primary(), palette.accent);
        assert_eq!(palette.primary(), Color32::from_rgb(0x44, 0x55, 0x66));
        assert_eq!(palette.primary_hover(), Color32::from_rgb(0x55, 0x66, 0x77));
        assert_eq!(
            palette.primary_pressed(),
            Color32::from_rgb(0x66, 0x77, 0x88)
        );
        assert_ne!(palette.success(), palette.info());
        assert_eq!(palette.warning, Color32::from_rgb(0xdd, 0xaa, 0x11));
        let art = palette.artwork_palette();
        assert_eq!(art.text, palette.on_image());
        assert_eq!(art.window, palette.artwork_background());
        assert_eq!(art.primary(), palette.primary());
        assert_eq!(art.accent, palette.accent);
        assert_eq!(art.focus(), palette.focus());
        let cached: Palette =
            serde_json::from_str(&serde_json::to_string(&palette).unwrap()).unwrap();
        assert_eq!(cached, palette);
    }

    #[test]
    fn spotify_surfaces_and_player_bar_have_separate_colors() {
        let spotify = super::Modes::parse(include_str!("../assets/themes/Spotify.theme"))
            .unwrap()
            .dark
            .unwrap();
        assert_eq!(spotify.panel, egui::Color32::from_rgb(24, 24, 24));
        assert_eq!(spotify.player_bar, Some(egui::Color32::BLACK));
        let legacy: super::Palette =
            fastframe_theme::parse_palette(r##"{"colors":{"panel":"#123456"}}"##).unwrap();
        assert_eq!(legacy.player_bar, None);
    }

    #[test]
    fn installing_bundled_themes_preserves_user_edits() {
        let root = std::env::temp_dir().join(format!("spotdesk-themes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        super::install_bundled_themes(&root).unwrap();
        assert!(!root.join("Windows Light.json").exists());
        for (name, body) in super::BUNDLED_THEMES
            .into_iter()
            .chain(super::BUNDLED_MODE_THEMES)
        {
            assert_eq!(std::fs::read_to_string(root.join(name)).unwrap(), body);
        }
        assert!(!root.join("macOS Settings.theme").exists());
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 27);
        assert!(!root.join("Liquid Glass.theme").exists());
        assert!(root.join("Glassy.theme").exists());
        let style = root.join("macOS.theme");
        assert!(style.exists());
        std::fs::write(&style, "user edited style").unwrap();
        let custom = root.join("Windows.theme");
        std::fs::write(&custom, "user edited palette").unwrap();
        super::install_bundled_themes(&root).unwrap();
        assert_eq!(
            std::fs::read_to_string(custom).unwrap(),
            "user edited palette"
        );
        assert_eq!(std::fs::read_to_string(style).unwrap(), "user edited style");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn bundled_themes_parse_and_platform_pairs_match_appearance() {
        for (_, body) in super::BUNDLED_THEMES {
            fastframe_theme::parse_palette::<super::Palette>(body).unwrap();
        }
        for (name, body) in super::BUNDLED_MODE_THEMES {
            crate::theme::Modes::parse(body).unwrap_or_else(|error| panic!("{name}: {error}"));
        }
        for platform in ["windows", "macos"] {
            let pair = super::platform_theme_pair(platform);
            assert!(!pair.palette(fastframe_theme::Base::Light).dark);
            assert!(pair.palette(fastframe_theme::Base::Dark).dark);
            assert!(
                pair.filename(fastframe_theme::Base::Light)
                    .unwrap()
                    .ends_with(".theme")
            );
            assert!(pair.filename(fastframe_theme::Base::Dark).is_some());
        }
        assert!(super::platform_theme_pair("linux").is_default());
    }
    #[test]
    fn locked_themes_keep_their_palette_for_manual_and_artwork_accents() {
        for mut palette in [Palette::light(), Palette::dark()] {
            palette.style.allow_accent_override = false;
            assert_eq!(palette.with_accent([255, 0, 255]), palette);
            assert_eq!(palette.with_material_artwork([255, 0, 255]), palette);
            let encoded = serde_json::to_string(&palette).unwrap();
            let restored: Palette = serde_json::from_str(&encoded).unwrap();
            assert!(!restored.style.allow_accent_override);
        }
    }
}
