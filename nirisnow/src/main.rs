//! nirisnow: снегопад поверх niri с сугробами на окнах.

mod config;
mod niri;
mod physics;
mod renderer;

use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, FrameCallbackData, Region},
    delegate_registry,
    output::{OutputHandler, OutputState},
    reexports::{
        calloop::{
            channel,
            timer::{TimeoutAction, Timer},
            EventLoop,
        },
        calloop_wayland_source::WaylandSource,
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    shell::{
        wlr_layer::{
            Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
            LayerSurfaceConfigure,
        },
        WaylandSurface,
    },
};
use wayland_client::{
    globals::registry_queue_init,
    protocol::{wl_output, wl_surface},
    Connection, Proxy, QueueHandle,
};

use crate::{
    config::Config,
    niri::{State, Tracker},
    physics::{Cap, Snow, Sprite},
    renderer::{Renderer, Target},
};

/// Всё, что относится к одному монитору.
struct Screen {
    output: wl_output::WlOutput,
    layer: LayerSurface,
    scale: i32,
    /// Логический размер из configure; `None`, пока композитор не ответил.
    size: Option<(u32, u32)>,
    target: Option<Target>,
    snow: Option<Snow>,
    outlines: Vec<niri::Rect>,
    paused: bool,
    /// Ошибки рендера подряд: одиночный сбой переживаем, серию нет.
    failures: u32,
    /// Прозрачный кадр при паузе уже отправлен.
    cleared: bool,
    waiting_frame: Option<Instant>,
    last_step: Instant,
}

struct App {
    cfg: Config,
    registry: RegistryState,
    outputs: OutputState,
    compositor: CompositorState,
    layer_shell: LayerShell,
    renderer: Renderer,
    screens: Vec<Screen>,
    niri: State,
    tracker: Tracker,
    mode_reported: bool,
    sprites: Vec<Sprite>,
}

impl App {
    fn add_screen(&mut self, qh: &QueueHandle<Self>, output: wl_output::WlOutput) {
        if self.screens.iter().any(|s| s.output == output) {
            return;
        }
        let surface = self.compositor.create_surface(qh);
        // Пустой input region: все клики и скролл проходят сквозь снег.
        match Region::new(&self.compositor) {
            Ok(region) => surface.set_input_region(Some(region.wl_region())),
            Err(e) => {
                // Без него оверлей перехватывал бы мышь — лучше не показываться вовсе.
                eprintln!("nirisnow: нет wl_region ({e}), монитор пропущен");
                return;
            }
        }
        let layer = self.layer_shell.create_layer_surface(
            qh,
            surface,
            Layer::Overlay,
            Some("nirisnow"),
            Some(&output),
        );
        layer.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.set_size(0, 0);
        layer.commit();

        self.screens.push(Screen {
            output,
            layer,
            scale: 1,
            size: None,
            target: None,
            snow: None,
            outlines: Vec::new(),
            paused: false,
            failures: 0,
            cleared: false,
            waiting_frame: None,
            last_step: Instant::now(),
        });
    }

    fn remove_screen(&mut self, index: usize) {
        let mut screen = self.screens.remove(index);
        if let Some(target) = screen.target.take() {
            self.renderer.destroy_target(target);
        }
    }

    /// Пересчитывает окна на всех мониторах (после событий niri или смены размера).
    fn refresh_scenes(&mut self) {
        self.tracker.update_mode(&self.niri);
        for screen in &mut self.screens {
            let (Some(snow), Some(info)) =
                (screen.snow.as_mut(), self.outputs.info(&screen.output))
            else {
                continue;
            };
            let name = info.name.unwrap_or_default();
            let scene = self
                .tracker
                .scene(&self.niri, &name, snow.size(), &self.cfg.layout);
            if screen.paused && !scene.fullscreen {
                screen.last_step = Instant::now();
                screen.cleared = false;
            }
            if screen.paused != scene.fullscreen {
                eprintln!("nirisnow: {name}: fullscreen = {}", scene.fullscreen);
            }
            screen.paused = scene.fullscreen;
            screen.outlines = if self.cfg.debug_outlines {
                scene.windows.iter().map(|w| w.rect).collect()
            } else {
                Vec::new()
            };
            snow.set_scene(&scene, &self.cfg);
            snow.forget_closed(|id| self.niri.windows.contains_key(&id));
        }
        if !self.mode_reported && !self.niri.windows.is_empty() {
            self.mode_reported = true;
            if self.tracker.exact {
                eprintln!("nirisnow: niri отдаёт позиции окон — точный режим");
            } else {
                eprintln!(
                    "nirisnow: этот niri не отдаёт позиции тайловых окон — приближённый режим.\n\
                     nirisnow: проверьте секцию [layout] в конфиге (debug_outlines = true поможет)"
                );
            }
        }
    }

    fn tick(&mut self, qh: &QueueHandle<Self>) {
        let now = Instant::now();
        let palette = self.cfg.palette();
        for screen in &mut self.screens {
            let (Some(size), Some(snow)) = (screen.size, screen.snow.as_mut()) else {
                continue;
            };
            // Ждём, пока композитор попросит следующий кадр. Таймаут — на случай,
            // если callback потерялся (например, после выключения монитора).
            if screen
                .waiting_frame
                .is_some_and(|t| now - t < Duration::from_secs(1))
            {
                continue;
            }
            if screen.paused && screen.cleared {
                continue;
            }
            let physical = (size.0 as i32 * screen.scale, size.1 as i32 * screen.scale);
            let surface = screen.layer.wl_surface();
            if screen.target.is_none() {
                match self.renderer.create_target(surface, physical.0, physical.1) {
                    Ok(t) => screen.target = Some(t),
                    Err(e) => {
                        eprintln!("nirisnow: {e:#}");
                        std::process::exit(1);
                    }
                }
            }
            let Some(target) = screen.target.as_mut() else {
                continue;
            };

            let dt = (now - screen.last_step).as_secs_f32().min(0.05);
            screen.last_step = now;

            let mut caps: Vec<&Cap> = Vec::new();
            if screen.paused {
                self.sprites.clear();
            } else {
                snow.step(dt, &self.cfg);
                snow.sprites(&mut self.sprites);
                caps.extend(snow.caps.values());
            }
            let outlines: &[niri::Rect] = if screen.paused { &[] } else { &screen.outlines };

            surface.set_buffer_scale(screen.scale);
            surface.frame(qh, FrameCallbackData(surface.clone()));
            screen.waiting_frame = Some(now);
            match self.renderer.draw(
                target,
                snow.size(),
                physical,
                &palette,
                &self.sprites,
                &caps,
                outlines,
            ) {
                Ok(()) => {
                    screen.failures = 0;
                    screen.cleared = screen.paused;
                }
                Err(e) => {
                    screen.failures += 1;
                    eprintln!(
                        "nirisnow: ошибка рендера ({} подряд): {e:#}",
                        screen.failures
                    );
                    if screen.failures >= 30 {
                        eprintln!("nirisnow: рендер не восстанавливается, выхожу");
                        std::process::exit(1);
                    }
                }
            }
        }
    }

    fn screen_of(&mut self, surface: &wl_surface::WlSurface) -> Option<&mut Screen> {
        self.screens
            .iter_mut()
            .find(|s| s.layer.wl_surface().id() == surface.id())
    }
}

impl CompositorHandler for App {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        surface: &wl_surface::WlSurface,
        factor: i32,
    ) {
        if let Some(screen) = self.screen_of(surface) {
            screen.scale = factor.max(1);
            screen.cleared = false;
        }
    }

    fn frame(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        surface: &wl_surface::WlSurface,
        _: u32,
    ) {
        if let Some(screen) = self.screen_of(surface) {
            screen.waiting_frame = None;
        }
    }

    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: wl_output::Transform,
    ) {
    }

    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }

    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
}

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }

    fn new_output(&mut self, _: &Connection, qh: &QueueHandle<Self>, output: wl_output::WlOutput) {
        self.add_screen(qh, output);
    }

    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {
        self.refresh_scenes();
    }

    fn output_destroyed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        output: wl_output::WlOutput,
    ) {
        if let Some(i) = self.screens.iter().position(|s| s.output == output) {
            self.remove_screen(i);
        }
    }
}

impl LayerShellHandler for App {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        if let Some(i) = self
            .screens
            .iter()
            .position(|s| s.layer.wl_surface() == layer.wl_surface())
        {
            self.remove_screen(i);
        }
    }

    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        layer: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _: u32,
    ) {
        let (w, h) = configure.new_size;
        if w == 0 || h == 0 {
            return;
        }
        let Some(i) = self
            .screens
            .iter()
            .position(|s| s.layer.wl_surface() == layer.wl_surface())
        else {
            return;
        };
        let screen = &mut self.screens[i];
        if screen.size != Some((w, h)) {
            screen.size = Some((w, h));
            screen.snow = Some(Snow::new(w as f32, h as f32, &self.cfg, fastrand::u64(..)));
            screen.cleared = false;
            self.refresh_scenes();
        }
    }
}

impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState];
}

delegate_registry!(App);
smithay_client_toolkit::delegate_dispatch2!(App);

/// Диагностика: что программа видит через IPC.
fn check(cfg: &Config) -> Result<()> {
    let version = niri::request("Version")?;
    println!("niri: {}", version["Version"].as_str().unwrap_or("?"));

    let mut state = State::default();
    let workspaces = niri::request("Workspaces")?;
    state.apply(
        &serde_json::json!({"WorkspacesChanged": {"workspaces": workspaces["Workspaces"]}}),
    )?;
    let windows = niri::request("Windows")?;
    state.apply(&serde_json::json!({"WindowsChanged": {"windows": windows["Windows"]}}))?;
    let outputs = niri::request("Outputs")?;

    let mut tracker = Tracker::default();
    tracker.update_mode(&state);
    println!(
        "режим: {}",
        if tracker.exact {
            "точный (niri отдаёт позиции тайлов)"
        } else {
            "приближённый (позиции тайлов вычисляются по [layout])"
        }
    );
    for (name, output) in outputs["Outputs"]
        .as_object()
        .context("нет списка мониторов")?
    {
        let logical = &output["logical"];
        let (Some(w), Some(h)) = (logical["width"].as_f64(), logical["height"].as_f64()) else {
            println!("{name}: выключен");
            continue;
        };
        let scene = tracker.scene(&state, name, (w as f32, h as f32), &cfg.layout);
        println!("{name}: {w}x{h}, fullscreen: {}", scene.fullscreen);
        for win in scene.windows {
            let r = win.rect;
            println!("  окно {}: x={} y={} {}x{}", win.id, r.x, r.y, r.w, r.h);
        }
    }
    Ok(())
}

fn run(cfg: Config) -> Result<()> {
    let conn = Connection::connect_to_env().context("нет Wayland-сессии")?;
    let (globals, queue) = registry_queue_init(&conn)?;
    let qh = queue.handle();

    // SAFETY: соединение `conn` живёт дольше, чем `app` с рендером.
    let renderer = unsafe { Renderer::new(conn.backend().display_ptr().cast())? };
    let mut app = App {
        registry: RegistryState::new(&globals),
        outputs: OutputState::new(&globals, &qh),
        compositor: CompositorState::bind(&globals, &qh).context("нет wl_compositor")?,
        layer_shell: LayerShell::bind(&globals, &qh)
            .context("композитор не поддерживает wlr-layer-shell")?,
        renderer,
        screens: Vec::new(),
        niri: State::default(),
        tracker: Tracker::default(),
        mode_reported: false,
        sprites: Vec::new(),
        cfg,
    };

    let mut event_loop: EventLoop<App> = EventLoop::try_new()?;
    let handle = event_loop.handle();
    WaylandSource::new(conn.clone(), queue)
        .insert(handle.clone())
        .map_err(|e| anyhow::anyhow!("{e}"))?;

    let (tx, rx) = channel::channel();
    niri::spawn(tx)?;
    handle
        .insert_source(rx, |event, _, app: &mut App| {
            if let channel::Event::Msg(state) = event {
                app.niri = state;
                app.refresh_scenes();
            }
        })
        .map_err(|e| anyhow::anyhow!("{e}"))?;

    let frame = Duration::from_secs_f64(1.0 / f64::from(app.cfg.fps));
    let tick_qh = qh.clone();
    handle
        .insert_source(Timer::immediate(), move |deadline, _, app: &mut App| {
            app.tick(&tick_qh);
            // Отсчитываем от прошлого срока, чтобы FPS не «уплывал».
            let next = (deadline + frame).max(Instant::now());
            TimeoutAction::ToInstant(next)
        })
        .map_err(|e| anyhow::anyhow!("{e}"))?;

    loop {
        event_loop.dispatch(None, &mut app)?;
    }
}

/// Автозапуск из niri теряет stderr, и причину вылета не узнать.
/// Если вывод не в терминал, пишем его в `~/.local/state/nirisnow/nirisnow.log`.
fn log_to_file_unless_tty() {
    use std::os::fd::AsRawFd;
    // SAFETY: isatty безопасен для любого дескриптора.
    if unsafe { libc::isatty(2) } == 1 {
        return;
    }
    let Some(dir) = std::env::var_os("XDG_STATE_HOME")
        .filter(|v| !v.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/state"))
        })
        .map(|d| d.join("nirisnow"))
    else {
        return;
    };
    let file = std::fs::create_dir_all(&dir)
        .and_then(|()| std::fs::File::create(dir.join("nirisnow.log")));
    if let Ok(file) = file {
        // SAFETY: fd файла валиден, 2 это stderr.
        unsafe { libc::dup2(file.as_raw_fd(), 2) };
    }
}

fn main() -> Result<()> {
    let arg = std::env::args().nth(1);
    match arg.as_deref() {
        None => {
            log_to_file_unless_tty();
            eprintln!("nirisnow: запуск, pid {}", std::process::id());
            let result = run(Config::load()?);
            if let Err(e) = &result {
                eprintln!("nirisnow: аварийное завершение: {e:#}");
            }
            result
        }
        Some("--check") => check(&Config::load()?),
        Some("--help" | "-h") => {
            println!(
                "nirisnow — снег для niri\n\n  nirisnow          запустить\n  \
                 nirisnow --check  показать, какие окна и где программа видит\n\n\
                 Конфиг: {}",
                Config::path()?.display()
            );
            Ok(())
        }
        Some(other) => anyhow::bail!("неизвестный аргумент {other}, см. --help"),
    }
}
