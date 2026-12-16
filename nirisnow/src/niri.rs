//! IPC niri: поток событий из `$NIRI_SOCKET` и вычисление видимых окон.
//!
//! JSON разбирается своими структурами: крейт `niri-ipc` жёстко привязан к версии niri,
//! а здесь неизвестные поля и события просто пропускаются.

use std::{
    collections::{BTreeMap, HashMap},
    io::{BufRead, BufReader, Write},
    os::unix::net::UnixStream,
    thread,
    time::Duration,
};

use anyhow::{bail, Context, Result};
use serde::Deserialize;
use serde_json::Value;
use smithay_client_toolkit::reexports::calloop::channel::Sender;

use crate::config::LayoutConfig;

#[derive(Debug, Clone, Deserialize)]
pub struct WindowLayout {
    #[serde(default)]
    pub pos_in_scrolling_layout: Option<(usize, usize)>,
    pub tile_size: (f64, f64),
    #[serde(default)]
    pub tile_pos_in_workspace_view: Option<(f64, f64)>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Window {
    pub id: u64,
    #[serde(default)]
    pub workspace_id: Option<u64>,
    #[serde(default)]
    pub is_floating: bool,
    pub layout: WindowLayout,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Workspace {
    pub id: u64,
    #[serde(default)]
    pub output: Option<String>,
    #[serde(default)]
    pub is_active: bool,
    #[serde(default)]
    pub active_window_id: Option<u64>,
}

#[derive(Debug, Clone, Default)]
pub struct State {
    pub windows: HashMap<u64, Window>,
    pub workspaces: HashMap<u64, Workspace>,
    pub overview_open: bool,
}

fn field<T: serde::de::DeserializeOwned>(v: &Value, name: &str) -> Result<T> {
    let inner = v.get(name).with_context(|| format!("нет поля {name}"))?;
    serde_json::from_value(inner.clone()).with_context(|| format!("поле {name}"))
}

impl State {
    /// Применяет одно событие. `Ok(true)`, если состояние могло измениться.
    pub fn apply(&mut self, event: &Value) -> Result<bool> {
        let Some((name, body)) = event.as_object().and_then(|o| o.iter().next()) else {
            return Ok(false);
        };
        match name.as_str() {
            "WorkspacesChanged" => {
                let list: Vec<Workspace> = field(body, "workspaces")?;
                self.workspaces = list.into_iter().map(|w| (w.id, w)).collect();
            }
            "WindowsChanged" => {
                let list: Vec<Window> = field(body, "windows")?;
                self.windows = list.into_iter().map(|w| (w.id, w)).collect();
            }
            "WindowOpenedOrChanged" => {
                let w: Window = field(body, "window")?;
                self.windows.insert(w.id, w);
            }
            "WindowClosed" => {
                let id: u64 = field(body, "id")?;
                self.windows.remove(&id);
            }
            "WindowLayoutsChanged" => {
                let changes: Vec<(u64, WindowLayout)> = field(body, "changes")?;
                for (id, layout) in changes {
                    if let Some(w) = self.windows.get_mut(&id) {
                        w.layout = layout;
                    }
                }
            }
            "WorkspaceActivated" => {
                let id: u64 = field(body, "id")?;
                let Some(output) = self.workspaces.get(&id).map(|w| w.output.clone()) else {
                    return Ok(false);
                };
                for ws in self.workspaces.values_mut() {
                    if ws.output == output {
                        ws.is_active = ws.id == id;
                    }
                }
            }
            "WorkspaceActiveWindowChanged" => {
                let id: u64 = field(body, "workspace_id")?;
                let active: Option<u64> = field(body, "active_window_id")?;
                if let Some(ws) = self.workspaces.get_mut(&id) {
                    ws.active_window_id = active;
                }
            }
            "OverviewOpenedOrClosed" => self.overview_open = field(body, "is_open")?,
            // Фокус нам не нужен: активное окно берём из воркспейса.
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Отдаёт ли этот niri позиции тайловых окон.
    pub fn has_tile_positions(&self) -> bool {
        self.windows
            .values()
            .any(|w| !w.is_floating && w.layout.tile_pos_in_workspace_view.is_some())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VisibleWindow {
    pub id: u64,
    pub rect: Rect,
    pub floating: bool,
    /// Тайл занимает всю ширину рабочей области (Win+F, maximize-column и шире):
    /// на таком окне снег не копится.
    pub maximized: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Scene {
    pub workspace: Option<u64>,
    pub fullscreen: bool,
    pub windows: Vec<VisibleWindow>,
}

/// Помнит прокрутку ленты для релизного niri, где её нет в IPC.
#[derive(Default)]
pub struct Tracker {
    /// Как только увидели хоть одну позицию тайла, верим только niri.
    pub exact: bool,
    /// workspace -> (окно-якорь, позиция вида относительно его колонки)
    views: HashMap<u64, (u64, f32)>,
}

impl Tracker {
    pub fn update_mode(&mut self, state: &State) {
        self.exact |= state.has_tile_positions();
    }

    /// Окна активного воркспейса монитора `output` размером `size` (логические px).
    pub fn scene(
        &mut self,
        state: &State,
        output: &str,
        size: (f32, f32),
        cfg: &LayoutConfig,
    ) -> Scene {
        let Some(ws) = state
            .workspaces
            .values()
            .find(|w| w.is_active && w.output.as_deref() == Some(output))
        else {
            return Scene::default();
        };

        // Отдельного признака fullscreen в IPC нет: полноэкранный тайл равен монитору.
        let fullscreen = ws
            .active_window_id
            .and_then(|id| state.windows.get(&id))
            .is_some_and(|w| {
                w.layout.tile_size.0 >= f64::from(size.0) - 1.0
                    && w.layout.tile_size.1 >= f64::from(size.1) - 1.0
            });

        let mut scene = Scene {
            workspace: Some(ws.id),
            fullscreen,
            windows: Vec::new(),
        };
        if fullscreen || state.overview_open {
            return scene;
        }

        let mut windows: Vec<&Window> = state
            .windows
            .values()
            .filter(|w| w.workspace_id == Some(ws.id))
            .collect();
        windows.sort_by_key(|w| (w.is_floating, w.layout.pos_in_scrolling_layout, w.id));

        let guessed = if self.exact {
            HashMap::new()
        } else {
            let mut cfg = cfg.clone();
            if cfg.reserved_top == 0.0 {
                cfg.reserved_top = detect_reserved_top(state, output, size, &cfg);
            }
            self.guess_tiles(ws, &windows, size, &cfg)
        };

        for w in windows {
            let (tw, th) = (w.layout.tile_size.0 as f32, w.layout.tile_size.1 as f32);
            let pos = w
                .layout
                .tile_pos_in_workspace_view
                .map(|(x, y)| (x as f32, y as f32))
                .or_else(|| guessed.get(&w.id).copied());
            let Some((x, y)) = pos else { continue };
            if x + tw <= 0.0 || x >= size.0 || y >= size.1 || y + th <= 0.0 {
                continue;
            }
            scene.windows.push(VisibleWindow {
                id: w.id,
                rect: Rect { x, y, w: tw, h: th },
                floating: w.is_floating,
                maximized: !w.is_floating && tw >= size.0 - 2.0 * cfg.gaps - 1.0,
            });
        }
        scene
    }

    /// Восстанавливает позиции тайлов так же, как их раскладывает сам niri.
    fn guess_tiles(
        &mut self,
        ws: &Workspace,
        windows: &[&Window],
        size: (f32, f32),
        cfg: &LayoutConfig,
    ) -> HashMap<u64, (f32, f32)> {
        let mut columns: BTreeMap<usize, Vec<&Window>> = BTreeMap::new();
        for w in windows.iter().filter(|w| !w.is_floating) {
            if let Some((col, _)) = w.layout.pos_in_scrolling_layout {
                columns.entry(col).or_default().push(w);
            }
        }
        if columns.is_empty() {
            return HashMap::new();
        }

        let gaps = cfg.gaps;
        let area_x = cfg.reserved_left;
        let area_w = size.0 - cfg.reserved_left - cfg.reserved_right;
        let area_h = size.1 - cfg.reserved_top - cfg.reserved_bottom;

        // (левый край колонки на ленте, ширина, окна)
        let mut strip = Vec::with_capacity(columns.len());
        let mut x = 0.0f32;
        for tiles in columns.into_values() {
            let width = tiles
                .iter()
                .map(|w| w.layout.tile_size.0 as f32)
                .fold(0.0, f32::max);
            strip.push((x, width, tiles));
            x += width + gaps;
        }

        let col_of = |id: u64| strip.iter().position(|c| c.2.iter().any(|w| w.id == id));
        let previous = self.views.get(&ws.id).copied();
        // Если активно плавающее окно, лента остаётся там, где была.
        let active = ws
            .active_window_id
            .and_then(col_of)
            .or_else(|| previous.and_then(|(id, _)| col_of(id)))
            .unwrap_or(0);
        let current_view = previous
            .and_then(|(id, off)| col_of(id).map(|i| strip[i].0 + off))
            .unwrap_or(-area_x - gaps);

        let (col_x, width, _) = strip[active];
        let center = cfg.center_focused_column == "always"
            || (cfg.always_center_single_column && strip.len() == 1);
        let view = if width >= size.0 - 1.0 {
            col_x // fullscreen-колонка
        } else if center && width < area_w {
            col_x - (area_w - width) / 2.0 - area_x
        } else {
            fit_view(current_view + area_x, area_w, col_x, width, gaps) - area_x
        };

        let anchor = strip[active].2[0].id;
        self.views.insert(ws.id, (anchor, view - col_x));

        let mut out = HashMap::new();
        for (col_x, _, tiles) in &strip {
            let total: f32 = tiles.iter().map(|w| w.layout.tile_size.1 as f32).sum();
            // Колонка-вкладки: тайлы вместе не помещаются, виден только один.
            let tabbed = tiles.len() > 1 && total > area_h * 1.1;
            let shown = tiles
                .iter()
                .find(|w| Some(w.id) == ws.active_window_id)
                .map_or(tiles[0].id, |w| w.id);
            // Развёрнутое до краёв окно стоит вплотную к панели, без отступа.
            let maximized = tiles
                .iter()
                .any(|w| w.layout.tile_size.0 as f32 >= size.0 - 1.0);
            let mut y = cfg.reserved_top + if maximized { 0.0 } else { gaps };
            for w in tiles {
                if tabbed {
                    if w.id == shown {
                        out.insert(w.id, (col_x - view, y));
                    }
                } else {
                    out.insert(w.id, (col_x - view, y));
                    y += w.layout.tile_size.1 as f32 + gaps;
                }
            }
        }
        out
    }
}

/// Высота панели сверху. Позиции панелей IPC не отдаёт, но обычная колонка
/// занимает всю рабочую область минус два `gaps`: остаток монитора и есть панель.
/// Считаем, что она сверху, если в конфиге не задан `reserved_bottom`.
fn detect_reserved_top(state: &State, output: &str, size: (f32, f32), cfg: &LayoutConfig) -> f32 {
    // Развёрнутое до краёв окно высотой ровно «монитор минус панель».
    let maximized = state.windows.values().find(|w| {
        !w.is_floating
            && w.workspace_id
                .and_then(|id| state.workspaces.get(&id))
                .is_some_and(|ws| ws.output.as_deref() == Some(output))
            && w.layout.tile_size.0 as f32 >= size.0 - 1.0
            && (w.layout.tile_size.1 as f32) < size.1 - 1.0
    });
    if let Some(w) = maximized {
        let reserved = size.1 - w.layout.tile_size.1 as f32 - cfg.reserved_bottom;
        return reserved.clamp(0.0, 150.0);
    }
    let on_output = |w: &&Window| {
        !w.is_floating
            && w.workspace_id
                .and_then(|id| state.workspaces.get(&id))
                .is_some_and(|ws| ws.output.as_deref() == Some(output))
            // Fullscreen и развёрнутые до краёв окна живут по другим правилам.
            && (w.layout.tile_size.0 as f32) < size.0 - 1.0
    };
    let mut columns: HashMap<(u64, usize), Vec<f32>> = HashMap::new();
    for w in state.windows.values().filter(on_output) {
        if let (Some(ws), Some((col, _))) = (w.workspace_id, w.layout.pos_in_scrolling_layout) {
            columns
                .entry((ws, col))
                .or_default()
                .push(w.layout.tile_size.1 as f32);
        }
    }
    let tallest = columns
        .values()
        .map(|heights| {
            let stacked: f32 = heights.iter().sum::<f32>() + cfg.gaps * (heights.len() - 1) as f32;
            if stacked > size.1 {
                // Вкладки: все тайлы во всю высоту, но виден один.
                heights.iter().copied().fold(0.0, f32::max)
            } else {
                stacked
            }
        })
        .fold(0.0, f32::max);
    let reserved = size.1 - tallest - 2.0 * cfg.gaps - cfg.reserved_bottom;
    // Слишком большой остаток — это уменьшенное вручную окно, а не панель.
    if tallest > 0.0 && reserved > 0.0 && reserved <= 150.0 {
        reserved
    } else {
        0.0
    }
}

/// Позиция вида (без учёта левого отступа), аналог `compute_new_view_offset` из niri.
fn fit_view(cur_x: f32, view_w: f32, col_x: f32, col_w: f32, gaps: f32) -> f32 {
    if view_w <= col_w {
        return col_x;
    }
    let pad = ((view_w - col_w) / 2.0).clamp(0.0, gaps.max(0.0));
    let left = col_x - pad;
    let right = col_x + col_w + pad;
    if cur_x <= left && right <= cur_x + view_w {
        cur_x
    } else if (cur_x - left).abs() <= (cur_x + view_w - right).abs() {
        left
    } else {
        col_x - (view_w - pad - col_w)
    }
}

fn connect() -> Result<UnixStream> {
    let path = std::env::var_os("NIRI_SOCKET")
        .context("переменная NIRI_SOCKET не задана: запускайте из сессии niri")?;
    UnixStream::connect(&path).with_context(|| format!("не подключиться к {path:?}"))
}

/// Один запрос-ответ (используется в `--check`).
pub fn request(name: &str) -> Result<Value> {
    let mut stream = connect()?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    writeln!(stream, "\"{name}\"")?;
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line)?;
    let mut reply: Value = serde_json::from_str(&line).context("niri ответил не JSON")?;
    match reply.get_mut("Ok") {
        Some(ok) => Ok(ok.take()),
        None => bail!("niri вернул ошибку: {reply}"),
    }
}

fn open_stream() -> Result<BufReader<UnixStream>> {
    let mut stream = connect()?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    writeln!(stream, "\"EventStream\"")?;
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let reply: Value = serde_json::from_str(&line).context("niri ответил не JSON")?;
    if reply.get("Ok").is_none() {
        bail!("niri отклонил EventStream: {reply}");
    }
    // An idle subscription is healthy; only the handshake is time limited.
    reader.get_ref().set_read_timeout(None)?;
    Ok(reader)
}

/// Фоновый поток: в начале потока niri сам присылает полное состояние,
/// дальше приходят изменения. В канал уходят готовые снимки.
pub fn spawn(tx: Sender<State>) -> Result<()> {
    let mut reader = open_stream()?;
    thread::Builder::new()
        .name("niri-ipc".into())
        .spawn(move || loop {
            let mut state = State::default();
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {}
                }
                match serde_json::from_str::<Value>(&line)
                    .map_err(anyhow::Error::from)
                    .and_then(|v| state.apply(&v))
                {
                    Ok(true) => {
                        if tx.send(state.clone()).is_err() {
                            return;
                        }
                    }
                    Ok(false) => {}
                    Err(e) => eprintln!("nirisnow: непонятное событие niri: {e:#}"),
                }
            }
            // Связь потеряна: пробуем переподключиться, затем сдаёмся.
            let mut next = None;
            for _ in 0..10 {
                thread::sleep(Duration::from_millis(500));
                if let Ok(r) = open_stream() {
                    next = Some(r);
                    break;
                }
            }
            match next {
                Some(r) => reader = r,
                None => {
                    eprintln!("nirisnow: niri пропал, выхожу");
                    std::process::exit(0);
                }
            }
        })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn win(id: u64, col: usize, row: usize, w: f64, h: f64) -> Value {
        json!({"id": id, "workspace_id": 1, "is_floating": false, "layout": {
            "pos_in_scrolling_layout": [col, row], "tile_size": [w, h],
            "tile_pos_in_workspace_view": null }})
    }

    fn state(windows: Vec<Value>, active: u64) -> State {
        let mut s = State::default();
        s.apply(&json!({"WorkspacesChanged": {"workspaces": [
            {"id": 1, "output": "DP-1", "is_active": true, "active_window_id": active}]}}))
            .unwrap();
        s.apply(&json!({"WindowsChanged": {"windows": windows}}))
            .unwrap();
        s
    }

    fn xs(scene: &Scene) -> Vec<(u64, f32)> {
        scene.windows.iter().map(|w| (w.id, w.rect.x)).collect()
    }

    #[test]
    fn release_niri_scrolls_like_niri() {
        let cfg = LayoutConfig::default();
        let mut t = Tracker::default();
        let cols = || {
            (1..=3)
                .map(|i| win(i, i as usize, 1, 936.0, 1048.0))
                .collect()
        };
        let size = (1920.0, 1080.0);

        let a = t.scene(&state(cols(), 1), "DP-1", size, &cfg);
        assert_eq!(xs(&a), vec![(1, 16.0), (2, 968.0)]);
        // Фокус вправо на третью колонку: она прижимается к правому краю.
        let b = t.scene(&state(cols(), 3), "DP-1", size, &cfg);
        assert_eq!(xs(&b), vec![(2, 16.0), (3, 968.0)]);
        // Назад на вторую: она уже видна, лента не двигается.
        let c = t.scene(&state(cols(), 2), "DP-1", size, &cfg);
        assert_eq!(xs(&c), xs(&b));
    }

    #[test]
    fn panel_height_is_detected() {
        // Замер с реальной сессии: 1920x1080, панель 34 px, окно 936x1014.
        let mut t = Tracker::default();
        let s = state(vec![win(1, 1, 1, 936.0, 1014.0)], 1);
        let scene = t.scene(&s, "DP-1", (1920.0, 1080.0), &LayoutConfig::default());
        assert_eq!(
            (scene.windows[0].rect.x, scene.windows[0].rect.y),
            (16.0, 50.0)
        );

        // Два окна друг над другом в колонке дают тот же ответ.
        let mut t = Tracker::default();
        let s = state(
            vec![win(1, 1, 1, 936.0, 499.0), win(2, 1, 2, 936.0, 499.0)],
            1,
        );
        let scene = t.scene(&s, "DP-1", (1920.0, 1080.0), &LayoutConfig::default());
        assert_eq!(scene.windows[0].rect.y, 50.0);
        assert_eq!(scene.windows[1].rect.y, 565.0);

        // Одно развёрнутое до краёв окно.
        let mut t = Tracker::default();
        let s = state(vec![win(1, 1, 1, 1920.0, 1046.0)], 1);
        let scene = t.scene(&s, "DP-1", (1920.0, 1080.0), &LayoutConfig::default());
        assert_eq!(
            (scene.windows[0].rect.x, scene.windows[0].rect.y),
            (0.0, 34.0)
        );
    }

    #[test]
    fn full_width_windows_are_marked_maximized() {
        let mut t = Tracker::default();
        let size = (1920.0, 1080.0);
        let s = state(vec![win(1, 1, 1, 1888.0, 1014.0)], 1); // Win+F
        assert!(t.scene(&s, "DP-1", size, &LayoutConfig::default()).windows[0].maximized);
        let s = state(vec![win(1, 1, 1, 936.0, 1014.0)], 1);
        assert!(!t.scene(&s, "DP-1", size, &LayoutConfig::default()).windows[0].maximized);
    }

    #[test]
    fn fullscreen_pauses_and_unknown_events_are_ignored() {
        let mut t = Tracker::default();
        let mut s = state(vec![win(1, 1, 1, 1920.0, 1080.0)], 1);
        assert!(!s.apply(&json!({"SomethingNew": {"x": 1}})).unwrap());
        let scene = t.scene(&s, "DP-1", (1920.0, 1080.0), &LayoutConfig::default());
        assert!(scene.fullscreen);
    }
}
