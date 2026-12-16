//! Снежинки, шапки на окнах и осыпание. Всё в логических пикселях монитора.

use std::{collections::HashMap, f32::consts::TAU};

use fastrand::Rng;

use crate::{
    config::Config,
    niri::{Rect, Scene},
};

/// Ширина ячейки карты высот, px.
const CELL: f32 = 3.0;
/// Сдвиг окна больше этого срывает снег.
const MOVE_THRESHOLD: f32 = 1.5;
/// Пока niri анимирует переезд окна, снег на новом месте не копится.
const SETTLE_TIME: f32 = 0.35;
const GRAVITY: f32 = 650.0;
const MAX_DEBRIS: usize = 2500;

/// Одна точка для отрисовки.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sprite {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub alpha: f32,
}

struct Flake {
    x: f32,
    y: f32,
    radius: f32,
    alpha: f32,
    speed: f32,
    phase: f32,
    freq: f32,
}

struct Debris {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    radius: f32,
    life: f32,
}

/// Сосулька под нижней кромкой окна.
#[derive(Debug, Clone, Copy)]
pub struct Icicle {
    /// Положение от левого края окна, px.
    pub x: f32,
    /// Ширина у основания, px.
    pub w: f32,
    /// Текущая длина, px.
    pub len: f32,
    /// Во сколько раз эта сосулька короче максимальной (0.35..1).
    pub scale: f32,
}

pub struct Cap {
    pub icicles: Vec<Icicle>,
    icicles_ready: bool,
    pub rect: Rect,
    pub floating: bool,
    pub heights: Vec<f32>,
    /// Ячейки, накрытые плавающим окном: там не копим и не рисуем.
    pub hidden: Vec<bool>,
    /// Радиус скругления верхних углов окна, px.
    pub corner: f32,
    /// Развёрнутое окно: снег на нём не копится.
    pub no_snow: bool,
    settle: f32,
}

impl Cap {
    fn new(rect: Rect, floating: bool, settle: f32, corner: f32, no_snow: bool) -> Self {
        let n = (rect.w / CELL).ceil().max(1.0) as usize;
        Cap {
            icicles: Vec::new(),
            icicles_ready: false,
            rect,
            floating,
            heights: vec![0.0; n],
            hidden: vec![false; n],
            corner: Self::clamp_corner(corner, rect),
            no_snow,
            settle,
        }
    }

    /// Раскладывает места для сосулек вдоль нижней кромки (один раз на окно).
    fn place_icicles(&mut self, rng: &mut Rng, corner_margin: f32) {
        self.icicles_ready = true;
        let (lo, hi) = (corner_margin + 4.0, self.rect.w - corner_margin - 4.0);
        let mut x = lo;
        while x < hi {
            self.icicles.push(Icicle {
                x,
                w: range(rng, 2.5, 5.0),
                len: 0.0,
                scale: range(rng, 0.35, 1.0),
            });
            x += range(rng, 14.0, 34.0);
        }
    }

    /// Высота снега над сосулькой: чем толще шапка, тем длиннее сосулька.
    fn snow_above(&self, x: f32) -> f32 {
        let i = ((x / CELL) as usize).min(self.heights.len() - 1);
        let lo = i.saturating_sub(3);
        let hi = (i + 4).min(self.heights.len());
        self.heights[lo..hi].iter().sum::<f32>() / (hi - lo) as f32
    }

    fn clamp_corner(corner: f32, rect: Rect) -> f32 {
        corner.min(rect.w / 2.0).min(rect.h / 2.0).max(0.0)
    }

    /// На сколько верхняя кромка окна опускается из-за скругления угла
    /// в точке `local` (px от левого края окна). Снег лежит на этой кривой.
    pub fn drop_at(&self, local: f32) -> f32 {
        let edge = local.min(self.rect.w - local).max(0.0);
        if edge >= self.corner {
            return 0.0;
        }
        let k = self.corner - edge;
        self.corner - (self.corner * self.corner - k * k).max(0.0).sqrt()
    }

    /// Горизонтальная середина ячейки.
    pub fn cell_x(&self, i: usize) -> f32 {
        self.rect.x + ((i as f32 + 0.5) * CELL).min(self.rect.w)
    }

    /// Предел высоты: у скруглённых углов сугроб сходит на нет.
    fn limit(&self, i: usize, max: f32) -> f32 {
        let from_left = (i as f32 + 0.5) * CELL;
        let edge = from_left.min(self.rect.w - from_left).max(0.0);
        let t = (edge / (self.corner + max * 1.5).max(1.0)).min(1.0);
        max * t * (2.0 - t)
    }

    fn deposit(&mut self, i: usize, amount: f32, max: f32) {
        for (offset, share) in [(-2i32, 0.1), (-1, 0.22), (0, 0.36), (1, 0.22), (2, 0.1)] {
            let j = i as i32 + offset;
            if j >= 0 && (j as usize) < self.heights.len() {
                let j = j as usize;
                let limit = self.limit(j, max);
                self.heights[j] = (self.heights[j] + amount * share).min(limit);
            }
        }
    }

    /// Диффузия между соседями: вместо «пилы» получаются плавные склоны.
    fn smooth(&mut self, k: f32, max: f32) {
        for i in 1..self.heights.len() {
            let flow = (self.heights[i - 1] - self.heights[i]) * k;
            self.heights[i - 1] -= flow;
            self.heights[i] += flow;
        }
        // Диффузия не знает про углы и дотекает до самого края: срезаем лишнее,
        // иначе сугроб выходит за скруглённый контур окна.
        for i in 0..self.heights.len() {
            let limit = self.limit(i, max);
            self.heights[i] = self.heights[i].min(limit);
        }
    }
}

pub struct Snow {
    width: f32,
    height: f32,
    time: f32,
    rng: Rng,
    flakes: Vec<Flake>,
    debris: Vec<Debris>,
    pub caps: HashMap<u64, Cap>,
    /// Шапки окон с других воркспейсов ждут возвращения.
    stored: HashMap<(u64, u64), Cap>,
    workspace: Option<u64>,
}

fn range(rng: &mut Rng, lo: f32, hi: f32) -> f32 {
    lo + rng.f32() * (hi - lo)
}

fn new_flake(rng: &mut Rng, width: f32, y: f32, fall_speed: f32) -> Flake {
    // depth: дальние снежинки мельче, бледнее и медленнее.
    let depth = rng.f32() * rng.f32();
    Flake {
        x: rng.f32() * width,
        y,
        radius: 1.0 + depth * 2.6,
        alpha: 0.35 + depth * 0.6,
        speed: fall_speed * (0.55 + depth) * range(rng, 0.85, 1.15),
        phase: rng.f32() * TAU,
        freq: range(rng, 0.5, 1.6),
    }
}

impl Snow {
    pub fn new(width: f32, height: f32, cfg: &Config, seed: u64) -> Self {
        let mut rng = Rng::with_seed(seed);
        let flakes = (0..cfg.flake_count)
            .map(|_| {
                let y = rng.f32() * height;
                new_flake(&mut rng, width, y, cfg.fall_speed)
            })
            .collect();
        Snow {
            width,
            height,
            time: 0.0,
            rng,
            flakes,
            debris: Vec::new(),
            caps: HashMap::new(),
            stored: HashMap::new(),
            workspace: None,
        }
    }

    pub fn size(&self) -> (f32, f32) {
        (self.width, self.height)
    }

    /// Забывает отложенные шапки окон, которых больше нет.
    pub fn forget_closed(&mut self, alive: impl Fn(u64) -> bool) {
        self.stored.retain(|&(_, id), _| alive(id));
    }

    /// Сравнивает окна с прошлым состоянием и срывает снег там, где что-то сдвинулось.
    pub fn set_scene(&mut self, scene: &Scene, cfg: &Config) {
        if scene.fullscreen {
            return;
        }
        let same_workspace = scene.workspace == self.workspace;
        if !same_workspace {
            // Переключение воркспейса — это не движение окон.
            if let Some(old) = self.workspace {
                for (id, cap) in self.caps.drain() {
                    self.stored.insert((old, id), cap);
                }
            }
            self.caps.clear();
            self.workspace = scene.workspace;
        }

        let mut next = HashMap::with_capacity(scene.windows.len());
        for w in &scene.windows {
            let old = self.caps.remove(&w.id).or_else(|| {
                scene
                    .workspace
                    .and_then(|ws| self.stored.remove(&(ws, w.id)))
            });
            let cap = match old {
                Some(mut cap) => {
                    let (dx, dy) = (w.rect.x - cap.rect.x, w.rect.y - cap.rect.y);
                    let dw = w.rect.w - cap.rect.w;
                    if dx.abs().max(dy.abs()).max(dw.abs()) > MOVE_THRESHOLD {
                        self.shed(&cap, dx + dw * 0.5, cfg);
                        Cap::new(
                            w.rect,
                            w.floating,
                            SETTLE_TIME,
                            cfg.corner_radius,
                            w.maximized,
                        )
                    } else {
                        cap.rect = w.rect;
                        cap.floating = w.floating;
                        cap.corner = Cap::clamp_corner(cfg.corner_radius, w.rect);
                        cap.no_snow = w.maximized;
                        cap.heights
                            .resize((w.rect.w / CELL).ceil().max(1.0) as usize, 0.0);
                        cap.hidden.resize(cap.heights.len(), false);
                        cap
                    }
                }
                None => Cap::new(
                    w.rect,
                    w.floating,
                    SETTLE_TIME,
                    cfg.corner_radius,
                    w.maximized,
                ),
            };
            next.insert(w.id, cap);
        }

        // Окно закрыли или увезли за край экрана: его снег падает вниз.
        let gone: Vec<Cap> = self.caps.drain().map(|(_, c)| c).collect();
        for cap in &gone {
            self.shed(cap, 0.0, cfg);
        }
        self.caps = next;

        // Плавающие окна лежат поверх тайлов и закрывают их шапки.
        let floating: Vec<(u64, Rect)> = scene
            .windows
            .iter()
            .filter(|w| w.floating)
            .map(|w| (w.id, w.rect))
            .collect();
        for (id, cap) in &mut self.caps {
            for i in 0..cap.hidden.len() {
                let x = cap.cell_x(i);
                let y = cap.rect.y;
                cap.hidden[i] = !cap.floating
                    && floating.iter().any(|(fid, r)| {
                        fid != id && x >= r.x && x <= r.x + r.w && y >= r.y && y <= r.y + r.h
                    });
            }
        }
    }

    /// Превращает шапку в падающие комья с импульсом против движения окна.
    fn shed(&mut self, cap: &Cap, dx: f32, cfg: &Config) {
        let against = if dx.abs() > MOVE_THRESHOLD {
            -dx.signum()
        } else {
            0.0
        };
        // Сосульки обламываются и падают льдинками с кончика.
        let bottom = cap.rect.y + cap.rect.h;
        for ic in cap.icicles.iter().filter(|ic| ic.len >= 1.5) {
            if self.debris.len() >= MAX_DEBRIS {
                break;
            }
            let rng = &mut self.rng;
            self.debris.push(Debris {
                x: cap.rect.x + ic.x,
                y: bottom + ic.len,
                vx: against * range(rng, 10.0, 50.0) + range(rng, -10.0, 10.0),
                vy: range(rng, 0.0, 40.0),
                radius: range(rng, 0.9, 1.5),
                life: range(rng, 0.9, 1.6),
            });
        }
        let mut carry = 0.0;
        for (i, &h) in cap.heights.iter().enumerate() {
            if cap.hidden[i] || h < 0.5 {
                continue;
            }
            // Одна частица примерно на 12 px² снега.
            carry += h * CELL / 12.0;
            while carry >= 1.0 && self.debris.len() < MAX_DEBRIS {
                carry -= 1.0;
                let rng = &mut self.rng;
                self.debris.push(Debris {
                    x: cap.cell_x(i) + range(rng, -CELL, CELL),
                    y: cap.rect.y - rng.f32() * h,
                    vx: against * range(rng, 40.0, 160.0)
                        + range(rng, -25.0, 25.0)
                        + cfg.wind_strength * 0.3,
                    vy: -range(rng, 20.0, 110.0),
                    radius: range(rng, 1.0, 2.6),
                    life: range(rng, 1.4, 2.8),
                });
            }
        }
    }

    pub fn step(&mut self, dt: f32, cfg: &Config) {
        self.time += dt;
        let t = self.time;
        // Общий порывистый ветер плюс личное покачивание каждой снежинки.
        let gust = cfg.wind_strength * (0.6 * (t * 0.21).sin() + 0.4 * (t * 0.57 + 1.7).sin());

        for cap in self.caps.values_mut() {
            cap.settle = (cap.settle - dt).max(0.0);
        }

        // Сосульки растут там, где наметён снег; длину ограничивает край экрана.
        let max_len = cfg.icicle_max_len;
        let enabled = cfg.icicles && max_len > 0.5 && cfg.max_snow_height > 0.0;
        for cap in self.caps.values_mut() {
            if !enabled || cap.no_snow {
                cap.icicles.clear();
                cap.icicles_ready = false;
                continue;
            }
            if !cap.icicles_ready {
                cap.place_icicles(&mut self.rng, cap.corner);
            }
            let room = (self.height - (cap.rect.y + cap.rect.h) - 1.0).max(0.0);
            let width = cap.rect.w;
            let full = cfg.max_snow_height * 0.5;
            for i in 0..cap.icicles.len() {
                let ic = cap.icicles[i];
                if ic.x >= width {
                    continue;
                }
                let fill = (cap.snow_above(ic.x) / full).clamp(0.0, 1.0);
                // Пока шапка тонкая, сосульки нет совсем.
                let want = if fill < 0.3 {
                    0.0
                } else {
                    max_len * ic.scale * fill
                }
                .min(room);
                let ic = &mut cap.icicles[i];
                if ic.len < want {
                    ic.len = (ic.len + 2.0 * dt).min(want);
                } else {
                    ic.len = want.max(ic.len - 6.0 * dt).min(ic.len);
                }
            }
            cap.icicles.retain(|ic| ic.x < width);
        }

        for flake in &mut self.flakes {
            let prev_y = flake.y;
            flake.y += flake.speed * dt;
            let sway = (t * flake.freq + flake.phase).sin() * cfg.wind_strength * 0.6;
            flake.x = (flake.x + (gust + sway) * dt).rem_euclid(self.width.max(1.0));

            // Пересекла ли снежинка поверхность чьей-то шапки? Берём самую верхнюю.
            let mut hit: Option<(u64, usize, f32)> = None;
            for (&id, cap) in &self.caps {
                let local = flake.x - cap.rect.x;
                // Окно у самого верха экрана: шапку всё равно не видно.
                if cap.settle > 0.0
                    || cap.no_snow
                    || local < 0.0
                    || local >= cap.rect.w
                    || cap.rect.y < 2.0
                {
                    continue;
                }
                let i = ((local / CELL) as usize).min(cap.heights.len() - 1);
                let surface = cap.rect.y + cap.drop_at((i as f32 + 0.5) * CELL) - cap.heights[i];
                if !cap.hidden[i]
                    && prev_y < surface
                    && flake.y >= surface
                    && hit.is_none_or(|h| surface < h.2)
                {
                    hit = Some((id, i, surface));
                }
            }

            let mut respawn = flake.y > self.height + flake.radius;
            if let Some((id, i, _)) = hit {
                if cfg.max_snow_height > 0.0 && self.rng.f32() < cfg.catch_chance {
                    if let Some(cap) = self.caps.get_mut(&id) {
                        let amount = flake.radius * 6.0;
                        cap.deposit(i, amount, cfg.max_snow_height);
                        respawn = true;
                    }
                }
            }
            if respawn {
                *flake = new_flake(&mut self.rng, self.width, -4.0, cfg.fall_speed);
            }
        }

        // Коэффициент диффузии не зависит от FPS и остаётся устойчивым (< 0.5).
        let k = (dt * 4.0).min(0.25);
        for cap in self.caps.values_mut() {
            cap.smooth(k, cfg.max_snow_height);
        }

        let height = self.height;
        for p in &mut self.debris {
            p.vy = (p.vy + GRAVITY * dt).min(420.0);
            p.vx *= 1.0 - (1.4 * dt).min(0.9);
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.life -= dt;
        }
        self.debris.retain(|p| p.life > 0.0 && p.y < height + 4.0);
    }

    pub fn sprites(&self, out: &mut Vec<Sprite>) {
        out.clear();
        out.extend(self.flakes.iter().map(|f| Sprite {
            x: f.x,
            y: f.y,
            radius: f.radius,
            alpha: f.alpha,
        }));
        out.extend(self.debris.iter().map(|p| Sprite {
            x: p.x,
            y: p.y,
            radius: p.radius,
            alpha: (p.life * 1.5).min(0.95),
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::niri::VisibleWindow;

    fn scene(x: f32) -> Scene {
        Scene {
            workspace: Some(1),
            fullscreen: false,
            windows: vec![VisibleWindow {
                id: 7,
                rect: Rect {
                    x,
                    y: 300.0,
                    w: 600.0,
                    h: 500.0,
                },
                floating: false,
                maximized: false,
            }],
        }
    }

    #[test]
    fn snow_piles_up_then_falls_off_when_window_moves() {
        let cfg = Config {
            wind_strength: 5.0,
            ..Config::default()
        };
        let mut snow = Snow::new(1920.0, 1080.0, &cfg, 1);
        snow.set_scene(&scene(100.0), &cfg);
        for _ in 0..3600 {
            snow.step(1.0 / 60.0, &cfg);
        }
        let cap = &snow.caps[&7];
        let max = cap.heights.iter().copied().fold(0.0, f32::max);
        assert!(
            max > 4.0 && max <= cfg.max_snow_height + 0.01,
            "max = {max}"
        );
        // Ни одна ячейка не выше своего предела: у скруглённых углов снега почти нет.
        for i in 0..cap.heights.len() {
            let limit = cap.limit(i, cfg.max_snow_height);
            assert!(
                cap.heights[i] <= limit + 1e-3,
                "ячейка {i}: {} > {limit}",
                cap.heights[i]
            );
        }
        assert!(cap.heights[cap.heights.len() - 1] < 2.0 && cap.heights[0] < 2.0);
        let corner = cap.heights[0];
        assert!(
            corner < cfg.max_snow_height / 2.0 && corner < max,
            "у угла: {corner}, max {max}"
        );

        snow.set_scene(&scene(100.5), &cfg); // дрожание в пределах порога
        assert!(snow.debris.is_empty());
        snow.set_scene(&scene(400.0), &cfg);
        assert!(snow.debris.len() > 50);
        assert!(snow.caps[&7].heights.iter().all(|&h| h == 0.0));
        // Окно уехало вправо — комья в среднем летят влево.
        let vx: f32 = snow.debris.iter().map(|p| p.vx).sum();
        assert!(vx < 0.0);
    }

    #[test]
    fn maximized_window_gets_no_snow_and_shed_on_the_way() {
        let cfg = Config::default();
        let mut snow = Snow::new(1920.0, 1080.0, &cfg, 3);
        snow.set_scene(&scene(100.0), &cfg);
        for _ in 0..3600 {
            snow.step(1.0 / 60.0, &cfg);
        }
        assert!(snow.caps[&7].heights.iter().any(|&h| h > 1.0));
        // Win+F: окно стало шире и развёрнуто. Старый сугроб осыпался, новый не растёт.
        let mut wide = scene(16.0);
        wide.windows[0].rect.w = 1888.0;
        wide.windows[0].maximized = true;
        snow.set_scene(&wide, &cfg);
        assert!(!snow.debris.is_empty());
        for _ in 0..7200 {
            snow.step(1.0 / 60.0, &cfg);
        }
        assert!(snow.caps[&7].heights.iter().all(|&h| h == 0.0));
    }

    #[test]
    fn corner_curve_matches_a_circle() {
        let rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 400.0,
            h: 300.0,
        };
        let cap = Cap::new(rect, false, 0.0, 12.0, false);
        assert!((cap.drop_at(0.0) - 12.0).abs() < 1e-4);
        assert!((cap.drop_at(400.0) - 12.0).abs() < 1e-4);
        assert_eq!(cap.drop_at(12.0), 0.0);
        assert_eq!(cap.drop_at(200.0), 0.0);
        let (x, d) = (3.0_f32, cap.drop_at(3.0));
        // Точка (x, d) лежит на окружности с центром (12, 12).
        assert!(((12.0 - x).powi(2) + (12.0 - d).powi(2) - 144.0).abs() < 1e-3);
    }

    #[test]
    fn workspace_switch_keeps_the_cap() {
        let cfg = Config::default();
        let mut snow = Snow::new(1920.0, 1080.0, &cfg, 2);
        snow.set_scene(&scene(100.0), &cfg);
        snow.caps.get_mut(&7).unwrap().heights[50] = 9.0;
        snow.set_scene(
            &Scene {
                workspace: Some(2),
                ..Scene::default()
            },
            &cfg,
        );
        assert!(snow.caps.is_empty() && snow.debris.is_empty());
        snow.set_scene(&scene(100.0), &cfg);
        assert_eq!(snow.caps[&7].heights[50], 9.0);
    }

    #[test]
    fn icicles_grow_under_snow_and_fall_with_the_cap() {
        let cfg = Config::default();
        let mut snow = Snow::new(1920.0, 1080.0, &cfg, 3);
        snow.set_scene(&scene(100.0), &cfg);
        for _ in 0..(60 * 60) {
            snow.step(1.0 / 60.0, &cfg);
        }
        let cap = &snow.caps[&7];
        let longest = cap.icicles.iter().map(|ic| ic.len).fold(0.0, f32::max);
        assert!(!cap.icicles.is_empty());
        assert!(longest > 3.0, "сосульки не выросли: {longest}");
        assert!(
            longest <= cfg.icicle_max_len + 0.01,
            "слишком длинная: {longest}"
        );
        // Сосульки не выходят за скруглённые углы.
        let w = cap.rect.w;
        assert!(cap
            .icicles
            .iter()
            .all(|ic| ic.x > cap.corner && ic.x < w - cap.corner));

        let before = snow.debris.len();
        snow.set_scene(&scene(400.0), &cfg);
        assert!(snow.debris.len() > before);
        assert!(
            snow.caps[&7].icicles.is_empty()
                || snow.caps[&7].icicles.iter().all(|ic| ic.len == 0.0)
        );
    }

    #[test]
    fn icicles_can_be_turned_off() {
        let cfg = Config {
            icicles: false,
            ..Config::default()
        };
        let mut snow = Snow::new(1920.0, 1080.0, &cfg, 3);
        snow.set_scene(&scene(100.0), &cfg);
        for _ in 0..600 {
            snow.step(1.0 / 60.0, &cfg);
        }
        assert!(snow.caps[&7].icicles.is_empty());
    }
}
