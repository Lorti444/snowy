# ❄ Snowy

Interactive click-through snowfall for **MangoWC** (C++20, Wayland layer-shell, EGL + OpenGL ES 3.0).

Based on [tocendence-source/hyprsnow](https://github.com/tocendence-source/hyprsnow), trimmed down and adapted for **MangoWC** with native IPC tracking, Waybar occlusion, slower accumulation, particle budget optimization, and live snow modes.

[По-русски](#по-русски)

## Features

- **Native MangoWC IPC** — connects directly to `MANGO_INSTANCE_SIGNATURE` (or `$XDG_RUNTIME_DIR/mango-*.sock`) using `watch all-clients` / `watch all-monitors` streams.
- **Interactive snowdrifts & icicles** — snow piles up on tiled and floating windows, sheds on move/resize/close, and scatters when you sweep the cursor through a drift.
- **Respects your desktop**:
  - Reads `border_radius` and `gap_outer_vertical` from `~/.config/mango/config.conf`.
  - Automatically occludes **Waybar** using `~/.config/waybar/config.jsonc` (or `config`) so flakes don't cover bar text.
  - Runs on `LAYER_TOP` so `overlay` surfaces like `fuzzel`, `swaylock`, and `slurp` stay above the snow.
  - Preserves snow on hidden tags and pauses automatically on fullscreen monitors.
- **7 live snow modes** — switch on the fly via `SIGUSR1` with `notify-send` notifications and a `fuzzel --dmenu` picker (`--pick-mode`).
- **One-key clear** — `--clear` drops all snowdrifts and icicles in an avalanche without restarting (`SIGUSR2`).
- **Tuned for everyday use** — slower buildup (`accum_rate`), lower particle budgets per mode, and reduced idle IPC polling.
- **Click-through** — mouse clicks and keyboard input pass straight through.
- Also works on **Hyprland** and generic layer-shell Wayland compositors (`--generic`).

## Project layout

```text
snowy/
├── main.cpp                         # Wayland/EGL/GLES3 renderer, physics, IPC, CLI
├── tests.cpp                        # Unit tests (sockets, MangoWC, modes, layers, physics)
├── snowy.conf                       # Example config (~/.config/snowy/snowy.conf)
├── snowy.desktop                    # Desktop entry
├── wlr-layer-shell-unstable-v1.xml  # Bundled layer-shell protocol
├── Makefile
└── PKGBUILD
```

## Quick start (Arch Linux)

```sh
git clone https://github.com/Lorti444/snowy.git
cd snowy
make -j4
make check
make install
snowy --toggle
```

> Make sure `~/.local/bin` is in your `PATH`.

### Dependencies

A C++20 compiler, GNU Make, `pkg-config`, `wayland-client`, `wayland-egl`, `wayland-protocols`, `wayland-scanner`, `EGL`, and `GLES 3.0`.
Optional: `fuzzel` (or `wofi`/`rofi`/`dmenu`) for `--pick-mode`, `libnotify` (`notify-send`) for mode notifications.

On Debian/Ubuntu:

```sh
sudo apt install build-essential pkg-config libwayland-dev libwayland-bin wayland-protocols libegl-dev libgles-dev
make -j4
./snowy
```

## MangoWC keybinds

Add to `~/.config/mango/config.conf`:

```ini
bind=SUPER+SHIFT,S,spawn,snowy --toggle
bind=SUPER+ALT,S,spawn,snowy --next-mode
bind=SUPER+CTRL,S,spawn,snowy --pick-mode
bind=SUPER+SHIFT,C,spawn,snowy --clear
```

## Snow modes

```sh
snowy --list-modes      # list modes (current marked with *)
snowy --pick-mode       # open fuzzel/wofi/rofi/dmenu picker (includes clear)
snowy --mode blizzard   # switch immediately via SIGUSR1
snowy --next-mode       # cycle to the next mode
snowy --clear           # drop all snowdrifts and icicles (SIGUSR2)
snowy --current-mode    # print the active mode
```

| Mode | Aliases | Particles | Description |
| --- | --- | --- | --- |
| `default` | `normal`, `classic` | `3500` | Balanced winter snowfall (`accum_rate = 0.22`) |
| `gentle` | `light`, `calm` | `1500` | Calm light snow, soft large flakes, low wind |
| `flurry` | `heavy`, `squall` | `5500` | Dense fluffy snowfall with tall snowdrifts |
| `blizzard` | `storm` | `7500` | Strong wind, gusts, turbulence, heavy drift, cool blue tint |
| `cozy` | `holiday`, `christmas` | `3000` | Warm golden-pastel evening snow with bright glint |
| `arctic` | `frost`, `ice` | `3500` | Cold crystalline frost with long icicles and sparkle |
| `powder` | `ambient`, `minimal` | `1200` | Minimal ambient snowfall without drifts or icicles |

## Configuration

Copy the example config once and edit it live (reloaded automatically via `inotify`):

```sh
dir="${XDG_CONFIG_HOME:-$HOME/.config}/snowy"
mkdir -p "$dir"
cp -n snowy.conf "$dir/snowy.conf"
```

*(Falls back to `~/.config/hyprsnow/hyprsnow.conf` if `snowy.conf` doesn't exist.)*

Useful options:

```ini
mode           = default  ; preset name
accumulate     = true     ; pile snow on windows
accum_rate     = 0.22     ; accumulation speed multiplier (0.0..3.0, lower = slower)
max_particles  = 3500     ; particle budget
top_margin     = auto     ; auto-detect top bar height, or set px manually
fps            = 60       ; 30..240
mouse          = true     ; cursor interaction
```

Explicit settings placed **below** `mode = ...` override the preset. Live switching via `--mode` / `--next-mode` / `--pick-mode` preserves `fps`, `mouse`, `top_margin`, and `ignore_layers`.

## Diagnostics

```sh
snowy --check          # check MangoWC IPC, monitors, clients, topMargin, cursor
snowy --check-layers   # inspect detected top/overlay layers and occlusion status
snowy --generic        # force simple snowfall without compositor IPC
```

---

## По-русски

Интерактивный снег поверх рабочего стола для **MangoWC** (C++20, Wayland layer-shell, EGL + OpenGL ES 3.0). Основано на [tocendence-source/hyprsnow](https://github.com/tocendence-source/hyprsnow), очищено от лишнего и переработано под MangoWC.

### Возможности
- Прямая работа через Unix-сокет MangoWC (`MANGO_INSTANCE_SIGNATURE` или `$XDG_RUNTIME_DIR/mango-*.sock`) с потоками `watch all-clients` / `watch all-monitors`.
- Снег оседает на тайловых и плавающих окнах, осыпается при перемещении/ресайзе/закрытии и сгребается курсором.
- Читает `border_radius` и `gap_outer_vertical` из `~/.config/mango/config.conf`.
- Не перекрывает **Waybar** (берёт размеры и отступы из `~/.config/waybar/config.jsonc` / `config`).
- Рисуется на `LAYER_TOP` — `fuzzel`, `swaylock` и `slurp` всегда поверх снега.
- Сохраняет сугробы на скрытых тегах и автоматически ставится на паузу при `fullscreen`.
- 7 режимов снега, меню в `fuzzel` (`--pick-mode`), уведомления через `notify-send` и сброс сугробов (`--clear`).
- Замедленное накопление (`accum_rate`), сниженные лимиты частиц и минимум лишнего IPC-опроса.

### Установка и запуск

```sh
git clone https://github.com/Lorti444/snowy.git
cd snowy
make -j4
make check
make install
snowy --toggle
```

### Бинды в `~/.config/mango/config.conf`

```ini
bind=SUPER+SHIFT,S,spawn,snowy --toggle
bind=SUPER+ALT,S,spawn,snowy --next-mode
bind=SUPER+CTRL,S,spawn,snowy --pick-mode
bind=SUPER+SHIFT,C,spawn,snowy --clear
```

### Управление

```sh
snowy --list-modes      # список режимов
snowy --pick-mode       # меню режимов в fuzzel (+ пункт clear)
snowy --mode blizzard   # переключить на лету с уведомлением
snowy --next-mode       # следующий режим по кругу
snowy --clear           # сбросить все сугробы и сосульки
snowy --current-mode    # текущий режим
```

### Настройка

Скопируй [snowy.conf](snowy.conf) в `~/.config/snowy/snowy.conf` и меняй параметры без перезапуска (например, `accum_rate = 0.08` или `fps = 30`).

## Credits

- Based on [tocendence-source/hyprsnow](https://github.com/tocendence-source/hyprsnow) (original license: `LicenseRef-All-Rights-Reserved` — see upstream repository).
- MangoWC backend, Waybar occlusion, snow modes, `--pick-mode`, `--clear`, notifications, accumulation & particle tuning: [Lorti444/snowy](https://github.com/Lorti444/snowy).
