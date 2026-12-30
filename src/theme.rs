use std::path::{Path, PathBuf};

use ratatui::style::{Color, Modifier, Style};
use serde::Deserialize;

pub const FILE_NAME: &str = "theme.json";
pub const ENV: &str = "MDV_THEME";

const DEFAULT: &str = include_str!("../theme.json");
const TOO_DARK: u32 = 96;
const LIGHT_GREY: Color = Color::Rgb(176, 178, 186);

#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub name: String,
    pub primary: Color,
    pub muted_text: Color,
    pub warning: Color,
    pub danger: Color,
    pub destructive: Color,
    pub success: Color,
    pub surface: Color,
    pub border: Color,
    pub focus_border: Color,
    pub background: Color,
    pub text: Color,
}

#[derive(Debug, Clone)]
pub struct Loaded {
    pub theme: Theme,
    pub warning: Option<String>,
}

impl Theme {
    pub fn dark() -> Self {
        Self {
            name: "dark blue".to_string(),
            primary: Color::Rgb(122, 162, 247),
            muted_text: Color::Rgb(120, 127, 146),
            warning: Color::Rgb(223, 142, 29),
            danger: Color::Rgb(230, 100, 100),
            destructive: Color::Rgb(168, 76, 76),
            success: Color::Rgb(163, 190, 140),
            surface: Color::Rgb(34, 34, 34),
            border: Color::Rgb(60, 66, 82),
            focus_border: Color::Rgb(122, 162, 247),
            background: Color::Rgb(15, 15, 20),
            text: Color::Rgb(220, 220, 220),
        }
    }

    pub fn light() -> Self {
        Self {
            name: "light blue".to_string(),
            primary: Color::Rgb(29, 78, 216),
            muted_text: Color::Rgb(71, 85, 105),
            warning: Color::Rgb(180, 83, 9),
            danger: Color::Rgb(185, 28, 28),
            destructive: Color::Rgb(139, 0, 0),
            success: Color::Rgb(21, 128, 61),
            surface: Color::Rgb(226, 232, 240),
            border: Color::Rgb(148, 163, 184),
            focus_border: Color::Rgb(29, 78, 216),
            background: Color::Rgb(248, 250, 252),
            text: Color::Rgb(30, 30, 40),
        }
    }

    pub fn color(&self, key: &str) -> Color {
        match key {
            "primary" => self.primary,
            "muted_text" => self.muted_text,
            "warning" => self.warning,
            "danger" => self.danger,
            "destructive" => self.destructive,
            "success" => self.success,
            "surface" => self.surface,
            "border" => self.border,
            "focus_border" => self.focus_border,
            "background" => self.background,
            _ => self.text,
        }
    }

    pub fn set_color(&mut self, key: &str, color: Color) {
        match key {
            "primary" => self.primary = color,
            "muted_text" => self.muted_text = color,
            "warning" => self.warning = color,
            "danger" => self.danger = color,
            "destructive" => self.destructive = color,
            "success" => self.success = color,
            "surface" => self.surface = color,
            "border" => self.border = color,
            "focus_border" => self.focus_border = color,
            "background" => self.background = color,
            _ => self.text = color,
        }
    }

    pub fn color_hex(&self, key: &str) -> String {
        color_hex(self.color(key))
    }

    pub fn is_light(&self) -> bool {
        luminance(self.background) >= TOO_DARK
    }

    pub fn text_over(&self, background: Color) -> Color {
        if luminance(background) < TOO_DARK {
            LIGHT_GREY
        } else {
            self.background
        }
    }

    pub fn primary_style(&self) -> Style {
        Style::default()
            .fg(self.primary)
            .add_modifier(Modifier::BOLD)
    }

    pub fn muted_text_style(&self) -> Style {
        Style::default().fg(self.muted_text)
    }
}

pub fn load() -> Loaded {
    match source() {
        Some(path) => load_from(&path),
        None => Loaded {
            theme: default_theme(),
            warning: None,
        },
    }
}

pub fn candidates() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        paths.push(cwd.join(FILE_NAME));
    }
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
    {
        paths.push(dir.join(FILE_NAME));
    }
    paths
}

fn source() -> Option<PathBuf> {
    if let Some(value) = std::env::var_os(ENV).filter(|value| !value.is_empty()) {
        return Some(PathBuf::from(value));
    }
    candidates().into_iter().find(|path| path.is_file())
}

fn load_from(path: &Path) -> Loaded {
    match read(path) {
        Ok(theme) => Loaded {
            theme,
            warning: None,
        },
        Err(error) => Loaded {
            theme: default_theme(),
            warning: Some(error),
        },
    }
}

pub fn read(path: &Path) -> Result<Theme, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("Cannot read {}: {error}", path.display()))?;
    parse(&text).map_err(|error| format!("{}: {error}", path.display()))
}

pub fn parse(text: &str) -> Result<Theme, String> {
    let file: ThemeFile =
        serde_json::from_str(text).map_err(|error| format!("invalid theme file: {error}"))?;
    file.into_theme()
}

pub fn default_theme() -> Theme {
    parse(DEFAULT).unwrap_or_else(|_| Theme::dark())
}

pub fn color_hex(color: Color) -> String {
    match color {
        Color::Rgb(red, green, blue) => format!("{red:02x}{green:02x}{blue:02x}"),
        _ => "000000".to_string(),
    }
}

pub fn parse_color(value: &str) -> Option<Color> {
    parse_hex_color(value).or_else(|| {
        let parts: Vec<&str> = value
            .split([',', ' '])
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .collect();
        if parts.len() != 3 {
            return None;
        }
        let red = parts[0].parse::<u8>().ok()?;
        let green = parts[1].parse::<u8>().ok()?;
        let blue = parts[2].parse::<u8>().ok()?;
        Some(Color::Rgb(red, green, blue))
    })
}

pub fn parse_hex_color(value: &str) -> Option<Color> {
    let hex = value.strip_prefix('#').unwrap_or(value);
    if hex.len() != 6 || !hex.chars().all(|character| character.is_ascii_hexdigit()) {
        return None;
    }
    let red = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let green = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let blue = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some(Color::Rgb(red, green, blue))
}

fn luminance(color: Color) -> u32 {
    match color {
        Color::Rgb(red, green, blue) => {
            (u32::from(red) * 2126 + u32::from(green) * 7152 + u32::from(blue) * 722) / 10000
        }
        _ => u32::MAX,
    }
}

#[derive(Debug, Default, Deserialize)]
struct ThemeFile {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    primary: Option<String>,
    #[serde(default)]
    muted_text: Option<String>,
    #[serde(default)]
    warning: Option<String>,
    #[serde(default)]
    danger: Option<String>,
    #[serde(default)]
    destructive: Option<String>,
    #[serde(default)]
    success: Option<String>,
    #[serde(default)]
    surface: Option<String>,
    #[serde(default)]
    border: Option<String>,
    #[serde(default)]
    focus_border: Option<String>,
    #[serde(default)]
    background: Option<String>,
    #[serde(default)]
    text: Option<String>,
}

impl ThemeFile {
    fn into_theme(self) -> Result<Theme, String> {
        let mut theme = Theme::dark();
        if let Some(name) = self.name.filter(|name| !name.trim().is_empty()) {
            theme.name = name.trim().to_string();
        }
        for (key, value) in [
            ("primary", self.primary),
            ("muted_text", self.muted_text),
            ("warning", self.warning),
            ("danger", self.danger),
            ("destructive", self.destructive),
            ("success", self.success),
            ("surface", self.surface),
            ("border", self.border),
            ("focus_border", self.focus_border),
            ("background", self.background),
            ("text", self.text),
        ] {
            let Some(value) = value else { continue };
            let color = parse_color(value.trim())
                .ok_or_else(|| format!("{key} is not an RGB colour: {value:?}"))?;
            theme.set_color(key, color);
        }
        Ok(theme)
    }
}
