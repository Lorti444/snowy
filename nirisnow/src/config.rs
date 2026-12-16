//! Конфиг `~/.config/nirisnow/config.toml`.

use std::{fs, path::PathBuf};

use anyhow::{bail, Context, Result};
use serde::Deserialize;

const DEFAULT_CONFIG: &str = r##"# nirisnow. Изменения применяются после перезапуска.

flake_count = 500          # снежинок на каждый монитор
fall_speed = 60.0          # средняя скорость падения, px/с
wind_strength = 25.0       # сила ветра и покачивания, px/с (0 = без ветра)
max_snow_height = 14.0     # максимальная высота шапки на окне, px (0 = без шапок)
fps = 60
snow_color = "#FFFFFFE6"   # #RRGGBB или #RRGGBBAA

catch_chance = 0.35        # доля снежинок, застревающих на верхней кромке (0..1)
color_top = "#FFF6F0"      # цвет гребня сугроба, #RRGGBB
color_shadow = "#BFD7F2"   # цвет низа сугроба, холодная тень
crest_glint = 0.5          # блик на гребнях: 0 = выкл, до 2
icicles = true             # сосульки под окнами, на которых лежит снег
icicle_max_len = 12.0      # макс. длина сосулек, px (дальше ограничена местом под окном)
corner_radius = 12.0       # радиус скругления окон в niri: шапка сходит на нет к углам
debug_outlines = false     # true = красные рамки там, где программа «видит» окна

# Нужно ТОЛЬКО для релизного niri (26.04 и старее), который не отдаёт позиции тайловых окон.
# Значения должны совпадать с вашим config.kdl, иначе шапки будут стоять мимо окон.
[layout]
gaps = 16.0                          # layout { gaps }
reserved_top = 0.0                   # панель сверху; 0 = определить автоматически
reserved_bottom = 0.0
reserved_left = 0.0
reserved_right = 0.0
center_focused_column = "never"      # "never" или "always"
always_center_single_column = false
"##;

/// Цвета для рендера: `flake` ещё и «середина» сугроба, верх и низ мешаются с ним.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub flake: [f32; 4],
    pub top: [f32; 3],
    pub shadow: [f32; 3],
    pub glint: f32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub flake_count: usize,
    pub fall_speed: f32,
    pub wind_strength: f32,
    pub max_snow_height: f32,
    pub fps: u32,
    pub snow_color: String,
    pub catch_chance: f32,
    pub color_top: String,
    pub color_shadow: String,
    pub crest_glint: f32,
    pub icicles: bool,
    pub icicle_max_len: f32,
    pub corner_radius: f32,
    pub debug_outlines: bool,
    pub layout: LayoutConfig,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LayoutConfig {
    pub gaps: f32,
    pub reserved_top: f32,
    pub reserved_bottom: f32,
    pub reserved_left: f32,
    pub reserved_right: f32,
    pub center_focused_column: String,
    pub always_center_single_column: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            flake_count: 500,
            fall_speed: 60.0,
            wind_strength: 25.0,
            max_snow_height: 14.0,
            fps: 60,
            snow_color: "#FFFFFFE6".into(),
            catch_chance: 0.35,
            color_top: "#FFF6F0".into(),
            color_shadow: "#BFD7F2".into(),
            crest_glint: 0.5,
            icicles: true,
            icicle_max_len: 12.0,
            corner_radius: 12.0,
            debug_outlines: false,
            layout: LayoutConfig::default(),
        }
    }
}

impl Default for LayoutConfig {
    fn default() -> Self {
        Self {
            gaps: 16.0,
            reserved_top: 0.0,
            reserved_bottom: 0.0,
            reserved_left: 0.0,
            reserved_right: 0.0,
            center_focused_column: "never".into(),
            always_center_single_column: false,
        }
    }
}

impl Config {
    pub fn path() -> Result<PathBuf> {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .context("не заданы ни XDG_CONFIG_HOME, ни HOME")?;
        Ok(base.join("nirisnow/config.toml"))
    }

    /// Читает конфиг; если файла нет, создаёт его с настройками по умолчанию.
    pub fn load() -> Result<Self> {
        let path = Self::path()?;
        if !path.exists() {
            if let Some(dir) = path.parent() {
                fs::create_dir_all(dir).with_context(|| format!("не создать {}", dir.display()))?;
            }
            fs::write(&path, DEFAULT_CONFIG)
                .with_context(|| format!("не записать {}", path.display()))?;
            eprintln!("nirisnow: создан конфиг {}", path.display());
        }
        let text = fs::read_to_string(&path)
            .with_context(|| format!("не прочитать {}", path.display()))?;
        Self::parse(&text).with_context(|| format!("ошибка в {}", path.display()))
    }

    pub fn parse(text: &str) -> Result<Self> {
        let mut c: Config = toml::from_str(text)?;
        parse_color(&c.snow_color)?;
        parse_color(&c.color_top)?;
        parse_color(&c.color_shadow)?;
        if !matches!(c.layout.center_focused_column.as_str(), "never" | "always") {
            bail!("center_focused_column должен быть \"never\" или \"always\"");
        }
        let floats = [
            c.fall_speed,
            c.wind_strength,
            c.max_snow_height,
            c.catch_chance,
            c.crest_glint,
            c.icicle_max_len,
            c.corner_radius,
        ];
        if floats.iter().any(|v| !v.is_finite()) {
            bail!("числа в конфиге должны быть конечными");
        }
        c.flake_count = c.flake_count.min(5000);
        c.fall_speed = c.fall_speed.clamp(5.0, 1000.0);
        c.wind_strength = c.wind_strength.clamp(0.0, 500.0);
        c.max_snow_height = c.max_snow_height.clamp(0.0, 64.0);
        c.fps = c.fps.clamp(10, 240);
        c.catch_chance = c.catch_chance.clamp(0.0, 1.0);
        c.crest_glint = c.crest_glint.clamp(0.0, 2.0);
        c.icicle_max_len = c.icicle_max_len.clamp(0.0, 40.0);
        c.corner_radius = c.corner_radius.clamp(0.0, 100.0);
        Ok(c)
    }

    pub fn palette(&self) -> Palette {
        // Строки уже проверены в `parse`.
        let rgb = |s: &str, d: [f32; 3]| parse_color(s).map_or(d, |c| [c[0], c[1], c[2]]);
        Palette {
            flake: parse_color(&self.snow_color).unwrap_or([1.0, 1.0, 1.0, 0.9]),
            top: rgb(&self.color_top, [1.0, 0.97, 0.94]),
            shadow: rgb(&self.color_shadow, [0.75, 0.84, 0.95]),
            glint: self.crest_glint,
        }
    }
}

fn parse_color(s: &str) -> Result<[f32; 4]> {
    let hex = s.strip_prefix('#').unwrap_or(s);
    if !(hex.len() == 6 || hex.len() == 8) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        bail!("snow_color: ожидается #RRGGBB или #RRGGBBAA, получено {s:?}");
    }
    let mut out = [1.0; 4];
    for (i, v) in out.iter_mut().enumerate().take(hex.len() / 2) {
        *v = f32::from(u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16)?) / 255.0;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_file_matches_default_struct() {
        let c = Config::parse(DEFAULT_CONFIG).unwrap();
        assert_eq!(format!("{c:?}"), format!("{:?}", Config::default()));
    }

    #[test]
    fn bad_color_is_rejected() {
        assert!(Config::parse("snow_color = \"#zzzzzz\"").is_err());
        assert!(Config::parse("snow_color = \"ффф\"").is_err());
    }
}
