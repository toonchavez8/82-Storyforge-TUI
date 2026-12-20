//! Terminal accessibility preferences and presentation conversions.

use std::{
    collections::{BTreeMap, HashMap},
    env, fs, io,
    path::PathBuf,
};

use clap::ValueEnum;
use ratatui::{buffer::Buffer, style::Color};
use serde::{Deserialize, Serialize};

/// Supported terminal color depths.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, ValueEnum, Serialize, Deserialize)]
pub(crate) enum ColorMode {
    /// Use the full RGB theme.
    #[default]
    TrueColor,
    /// Approximate colors with the xterm 256-color palette.
    Ansi256,
    /// Approximate colors with the sixteen named terminal colors.
    Ansi16,
    /// Use the terminal's default foreground and background.
    NoColor,
}

/// Border and glyph presentation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, ValueEnum, Serialize, Deserialize)]
pub(crate) enum BorderMode {
    /// Use the standard Unicode interface.
    #[default]
    Unicode,
    /// Replace non-ASCII terminal glyphs with ASCII equivalents.
    Ascii,
}

/// Presentation preference for a content tag.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(crate) enum ContentPreference {
    /// Show the authored scene.
    #[default]
    Allow,
    /// Show alternate prose when the author provides it.
    Reduce,
    /// Offer the authored skip choice for optional scenes.
    Skip,
}

/// Preferences are stored separately from campaign saves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each accessibility preference is independently configurable"
)]
pub(crate) struct AccessibilitySettings {
    /// Terminal color depth.
    pub color_mode: ColorMode,
    /// Glyph presentation.
    pub border_mode: BorderMode,
    /// Show animation results immediately.
    pub reduced_motion: bool,
    /// Show text immediately when a text reveal is available.
    pub instant_text: bool,
    /// Show general navigation hints.
    pub persistent_hints: bool,
    /// Ask before executing a combat action.
    pub confirm_combat_actions: bool,
    /// Per-tag choices, keyed by the campaign's content tag ID.
    pub content: BTreeMap<String, ContentPreference>,
}

impl Default for AccessibilitySettings {
    fn default() -> Self {
        Self {
            color_mode: ColorMode::TrueColor,
            border_mode: BorderMode::Unicode,
            reduced_motion: false,
            instant_text: true,
            persistent_hints: true,
            confirm_combat_actions: false,
            content: BTreeMap::new(),
        }
    }
}

impl AccessibilitySettings {
    /// Finds the preference file without depending on a campaign directory.
    pub(crate) fn path() -> io::Result<PathBuf> {
        if let Some(path) = env::var_os("STORYFORGE_SETTINGS") {
            return Ok(path.into());
        }
        let root = if cfg!(windows) {
            env::var_os("APPDATA").map(PathBuf::from)
        } else {
            env::var_os("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        };
        root.map(|path| path.join("Storyforge").join("settings.ron"))
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no settings directory"))
    }

    /// Loads preferences, using defaults when the file does not exist.
    pub(crate) fn load() -> io::Result<Self> {
        match fs::read_to_string(Self::path()?) {
            Ok(text) => ron::from_str(&text).map_err(io::Error::other),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error),
        }
    }

    /// Writes preferences to the user settings file.
    pub(crate) fn save(&self) -> io::Result<()> {
        let path = Self::path()?;
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        let text = ron::ser::to_string_pretty(&self, ron::ser::PrettyConfig::default())
            .map_err(io::Error::other)?;
        fs::write(path, text)
    }

    /// Converts the completed frame so all widgets follow the same preferences.
    pub(crate) fn apply(&self, buffer: &mut Buffer) {
        if self.border_mode == BorderMode::Unicode && self.color_mode == ColorMode::TrueColor {
            return;
        }
        let mut colors = HashMap::new();
        for cell in &mut buffer.content {
            if self.border_mode == BorderMode::Ascii && !cell.symbol().is_ascii() {
                let replacement = ascii_symbol(cell.symbol());
                cell.set_char(replacement);
            }
            cell.fg = *colors
                .entry(cell.fg)
                .or_insert_with(|| convert_color(cell.fg, self.color_mode));
            cell.bg = *colors
                .entry(cell.bg)
                .or_insert_with(|| convert_color(cell.bg, self.color_mode));
        }
    }

    /// Returns the strongest preference among the scene's tags.
    pub(crate) fn preference(&self, tags: &[storyforge_core::ContentId]) -> ContentPreference {
        tags.iter()
            .filter_map(|tag| self.content.get(tag.as_str()).copied())
            .max()
            .unwrap_or_default()
    }
}

fn ascii_symbol(symbol: &str) -> char {
    match symbol.chars().next().unwrap_or(' ') {
        '─' | '━' | '═' | '—' | '–' => '-',
        '│' | '┃' | '║' => '|',
        '┌'..='╿' => '+',
        '█' | '▓' => '#',
        '▒' | '░' => '.',
        '↑' | '▲' => '^',
        '↓' | '▼' => 'v',
        '◄' | '←' => '<',
        '►' | '→' => '>',
        '•' | '·' => '*',
        '‘' | '’' => '\'',
        '“' | '”' => '"',
        _ => '?',
    }
}

const ANSI16: [(u8, u8, u8); 16] = [
    (0, 0, 0),
    (128, 0, 0),
    (0, 128, 0),
    (128, 128, 0),
    (0, 0, 128),
    (128, 0, 128),
    (0, 128, 128),
    (192, 192, 192),
    (128, 128, 128),
    (255, 0, 0),
    (0, 255, 0),
    (255, 255, 0),
    (0, 0, 255),
    (255, 0, 255),
    (0, 255, 255),
    (255, 255, 255),
];

fn palette_rgb(index: u8) -> (u8, u8, u8) {
    match index {
        0..=15 => ANSI16[usize::from(index)],
        16..=231 => {
            let levels = [0, 95, 135, 175, 215, 255];
            let value = usize::from(index - 16);
            (levels[value / 36], levels[value / 6 % 6], levels[value % 6])
        }
        _ => {
            let gray = 8 + (index - 232) * 10;
            (gray, gray, gray)
        }
    }
}

fn nearest_color(rgb: (u8, u8, u8), count: u16) -> u8 {
    (0..count)
        .min_by_key(|index| {
            let (r, g, b) = palette_rgb(u8::try_from(*index).expect("palette index fits u8"));
            let distance = |a: u8, b: u8| (i32::from(a) - i32::from(b)).pow(2);
            distance(rgb.0, r) + distance(rgb.1, g) + distance(rgb.2, b)
        })
        .and_then(|index| u8::try_from(index).ok())
        .unwrap_or(0)
}

fn named_color(index: u8) -> Color {
    [
        Color::Black,
        Color::Red,
        Color::Green,
        Color::Yellow,
        Color::Blue,
        Color::Magenta,
        Color::Cyan,
        Color::Gray,
        Color::DarkGray,
        Color::LightRed,
        Color::LightGreen,
        Color::LightYellow,
        Color::LightBlue,
        Color::LightMagenta,
        Color::LightCyan,
        Color::White,
    ][usize::from(index.min(15))]
}

fn convert_color(color: Color, mode: ColorMode) -> Color {
    if mode == ColorMode::NoColor {
        return Color::Reset;
    }
    let rgb = match color {
        Color::Rgb(r, g, b) => (r, g, b),
        Color::Indexed(index) if mode == ColorMode::Ansi16 => palette_rgb(index),
        _ => return color,
    };
    match mode {
        ColorMode::TrueColor => color,
        ColorMode::Ansi256 => Color::Indexed(nearest_color(rgb, 256)),
        ColorMode::Ansi16 => named_color(nearest_color(rgb, 16)),
        ColorMode::NoColor => Color::Reset,
    }
}

#[cfg(test)]
mod tests {
    use ratatui::{buffer::Buffer, layout::Rect, style::Color};

    use super::{AccessibilitySettings, BorderMode, ColorMode, convert_color};

    #[test]
    fn ascii_and_no_color_apply_to_every_cell() {
        let mut buffer = Buffer::empty(Rect::new(0, 0, 4, 1));
        buffer.set_string(
            0,
            0,
            "┌─↑é",
            ratatui::style::Style::default().fg(Color::Red),
        );
        AccessibilitySettings {
            color_mode: ColorMode::NoColor,
            border_mode: BorderMode::Ascii,
            ..AccessibilitySettings::default()
        }
        .apply(&mut buffer);
        let text: String = buffer
            .content
            .iter()
            .map(ratatui::buffer::Cell::symbol)
            .collect();
        assert_eq!(text, "+-^?");
        assert!(
            buffer
                .content
                .iter()
                .all(|cell| cell.fg == Color::Reset && cell.bg == Color::Reset)
        );
    }

    #[test]
    fn colors_fit_the_selected_palette() {
        assert_eq!(
            convert_color(Color::Rgb(255, 0, 0), ColorMode::Ansi16),
            Color::LightRed
        );
        assert_eq!(
            convert_color(Color::Rgb(255, 0, 0), ColorMode::Ansi256),
            Color::Indexed(9)
        );
        assert_eq!(
            convert_color(Color::Indexed(196), ColorMode::Ansi16),
            Color::LightRed
        );
    }
}
