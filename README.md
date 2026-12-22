# ❄ Snowy

Interactive click-through snowfall for **MangoWC** (C++20, Wayland layer-shell, EGL + OpenGL ES 3.0).

Based on [tocendence-source/hyprsnow](https://github.com/tocendence-source/hyprsnow) (with the Niri Rust backend by `//meow`), adapted for **MangoWC** with native IPC tracking, Waybar occlusion, slower accumulation, and live-switchable snow modes.

[По-русски](#по-русски)

## Features on MangoWC

- **Native MangoWC IPC** — connects directly to `MANGO_INSTANCE_SIGNATURE` (or `$XDG_RUNTIME_DIR/mango-*.sock`) using `watch all-clients` / `watch all-monitors` streams with `get` fallback.
- **Interactive snowdrifts & icicles** — snow settles on tiled and floating windows, sheds when you move, resize, or close them, and scatters when you sweep the cursor through a drift.
- **Respects your desktop**:
  - Reads `border_radius` and `gap_outer_vertical` from `~/.config/mango/config.conf`.
  - Automatically occludes **Waybar** using `~/.config/waybar/config.jsonc` (or `config`) so flakes don't cover bar text.
  - Runs on `LAYER_TOP` so `overlay` surfaces like `fuzzel`, `swaylock`, and `slurp` stay above the snow.
  - Preserves snow on hidden tags and pauses automatically on fullscreen monitors.
- **7 live snow modes** — switch on the fly via `SIGUSR1` without restarting.
- **Balanced accumulation** — tuned slower buildup (`accum_rate`), configurable live via `inotify`.
- **Click-through** — mouse clicks and keyboard input pass straight through.
- Still compatible with **Hyprland**, **Niri** (`WITH_NIRI=1`), and generic layer-shell Wayland compositors (`--generic`).

## Quick start (Arch Linux)

```sh
git clone https://github.com/Lorti444/snowy.git
cd snowy
make -j4
make check
make install
hyprsnow --toggle
```

> The built executable is currently named `hyprsnow` (installed to `~/.local/bin/hyprsnow`). Make sure `~/.local/bin` is in your `PATH`.

### Dependencies

A C++20 compiler, GNU Make, `pkg-config`, `wayland-client`, `wayland-egl`, `wayland-protocols`, `wayland-scanner`, `EGL`, and `GLES 3.0`.

On Debian/Ubuntu:

```sh
sudo apt install build-essential pkg-config libwayland-dev libwayland-bin wayland-protocols libegl-dev libgles-dev
make -j4
./hyprsnow
```

## MangoWC keybinds

Add to `~/.config/mango/config.conf`:

```ini
bind=SUPER+SHIFT,S,spawn,hyprsnow --toggle
bind=SUPER+ALT,S,spawn,hyprsnow --next-mode
bind=SUPER+CTRL,S,spawn,hyprsnow --pick-mode
bind=SUPER+SHIFT,C,spawn,hyprsnow --clear
```

## Snow modes

Switch modes live while running (with desktop notifications via `notify-send`):

```sh
hyprsnow --list-modes      # list modes (current marked with *)
hyprsnow --pick-mode       # open fuzzel/wofi/rofi/dmenu picker (includes clear)
hyprsnow --mode blizzard   # switch immediately via SIGUSR1
hyprsnow --next-mode       # cycle to the next mode
hyprsnow --clear           # drop all snowdrifts and icicles (SIGUSR2)
hyprsnow --current-mode    # print the active mode
```

| Mode | Aliases | Description |
| --- | --- | --- |
| `default` | `normal`, `classic` | Balanced winter snowfall (`accum_rate = 0.22`) |
| `gentle` | `light`, `calm` | Calm light snow, soft large flakes, low wind |
| `flurry` | `heavy`, `squall` | Dense fluffy snowfall with tall snowdrifts |
| `blizzard` | `storm` | Strong wind, gusts, turbulence, heavy drift, cool blue tint |
| `cozy` | `holiday`, `christmas` | Warm golden-pastel evening snow with bright glint |
| `arctic` | `frost`, `ice` | Cold crystalline frost with long icicles and sparkle |
| `powder` | `ambient`, `minimal` | Minimal ambient snowfall without drifts or icicles |

## Configuration

Copy the example config once and edit it live (reloaded automatically via `inotify`):

```sh
dir="${XDG_CONFIG_HOME:-$HOME/.config}/hyprsnow"
mkdir -p "$dir"
cp -n hyprsnow.conf "$dir/hyprsnow.conf"
```

Useful options in `hyprsnow.conf`:

```ini
mode        = default   ; preset name
accumulate  = true      ; pile snow on windows
accum_rate  = 0.22      ; accumulation speed multiplier (0.0..3.0, lower = slower)
top_margin  = auto      ; auto-detect top bar height, or set px manually
fps         = 60        ; 30..240
mouse       = true      ; cursor interaction
```

Explicit settings placed **below** `mode = ...` override the preset. Live switching via `--mode` / `--next-mode` preserves your `fps`, `mouse`, `top_margin`, and `ignore_layers`.

## Diagnostics

```sh
hyprsnow --check          # check MangoWC/Niri IPC, monitors, clients, topMargin, cursor
hyprsnow --check-layers   # inspect detected top/overlay layers and occlusion status
hyprsnow --generic        # force simple snowfall without compositor IPC
```

---

## По-русски

Интерактивный снег поверх рабочего стола для **MangoWC** (C++20, Wayland layer-shell, EGL + OpenGL ES 3.0). Форк/переработка [tocendence-source/hyprsnow](https://github.com/tocendence-source/hyprsnow) (бэкенд Niri на Rust от `//meow`).

### Что умеет на MangoWC
- Работает напрямую через Unix-сокет MangoWC (`MANGO_INSTANCE_SIGNATURE` или `$XDG_RUNTIME_DIR/mango-*.sock`), слушает `watch all-clients` / `watch all-monitors` с fallback на `get`.
- Снег оседает на тайловых и плавающих окнах, осыпается при перемещении/ресайзе/закрытии, сгребается курсором.
- Читает `border_radius` и `gap_outer_vertical` из `~/.config/mango/config.conf`.
- Не перекрывает **Waybar** (берёт размеры и отступы из `~/.config/waybar/config.jsonc` / `config`).
- Рисуется на `LAYER_TOP`, чтобы `fuzzel`, `swaylock` и `slurp` всегда оставались поверх снега.
- Сохраняет сугробы на скрытых тегах и автоматически ставится на паузу при `fullscreen`.
- 7 режимов снега с мгновенным переключением без перезапуска.
- Настраиваемая скорость накопления `accum_rate` (по умолчанию замедлено до `0.22`).
- Клики и клавиатура полностью проходят сквозь оверлей.

### Установка и запуск

```sh
git clone https://github.com/Lorti444/snowy.git
cd snowy
make -j4
make check
make install
hyprsnow --toggle
```

### Бинд в `~/.config/mango/config.conf`

```ini
bind=SUPER+SHIFT,S,spawn,hyprsnow --toggle
bind=SUPER+ALT,S,spawn,hyprsnow --next-mode
bind=SUPER+CTRL,S,spawn,hyprsnow --pick-mode
bind=SUPER+SHIFT,C,spawn,hyprsnow --clear
```

### Режимы снега

```sh
hyprsnow --list-modes
hyprsnow --pick-mode     # меню режимов в fuzzel (+ пункт clear)
hyprsnow --mode blizzard # с уведомлением через notify-send
hyprsnow --next-mode
hyprsnow --clear         # сбросить все сугробы и сосульки
hyprsnow --current-mode
```

Доступные режимы: `default`, `gentle`, `flurry`, `blizzard`, `cozy`, `arctic`, `powder` (фоновый снег без сугробов и сосулек).

### Настройка

Скопируй [hyprsnow.conf](hyprsnow.conf) в `~/.config/hyprsnow/hyprsnow.conf` и меняй параметры на лету — например, `accum_rate = 0.08` для совсем медленного накопления или `fps = 30` для экономии батареи.

## Credits

- Original project: [tocendence-source/hyprsnow](https://github.com/tocendence-source/hyprsnow)
- Niri Rust backend (`nirisnow/`): `//meow`
- MangoWC backend, Waybar occlusion, snow modes & accumulation tuning: [Lorti444/snowy](https://github.com/Lorti444/snowy)

See [COMPATIBILITY.md](COMPATIBILITY.md) for details on other compositors and shells.
