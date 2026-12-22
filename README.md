# ❄ Hyprsnow

Snow falls across your Wayland desktop. On Hyprland it piles up on tiled and floating windows, tumbles off as you resize them, and scatters when you sweep the pointer through a drift. On Niri, the Rust backend by `//meow` tracks scrolling columns and sheds snow when tiles move. Clicks and keyboard input pass through the overlay.

[Watch the Hyprland demo (30 s, MP4)](https://github.com/tocendence-source/hyprsnow/releases/download/v0.2.0/hyprsnow-v0.2.0-full-showcase.mp4) · [Download source ZIP](https://github.com/tocendence-source/hyprsnow/archive/refs/heads/main.zip) · [По-русски](#установка)

## Quick start

On Arch Linux, extract the source ZIP and run these commands in the directory containing `PKGBUILD`:

~~~sh
sudo pacman -S --needed base-devel
makepkg -si
hyprsnow
~~~

Press Ctrl+C to stop. For everyday use, launch **Hyprsnow** from the applications menu or bind `hyprsnow --toggle` to a shortcut. Launching it again turns the snow off. Use `sudo pacman -R hyprsnow-interactive` to uninstall the package.

### Other Linux distributions

Install a C++20 compiler, GNU Make, pkg-config, Wayland development libraries and scanner, wayland-protocols, EGL and GLES development libraries. On Debian/Ubuntu:

~~~sh
sudo apt install build-essential pkg-config libwayland-dev libwayland-bin wayland-protocols libegl-dev libgles-dev
make -j4
./hyprsnow
~~~

Optional `make install` installs to ~/.local. Include ~/.local/bin in your session PATH for the menu shortcut. The build uses the bundled layer-shell protocol XML and needs no network access.

### Niri

The Arch package includes both backends. For a manual build with a recent Rust toolchain, run these commands in the repository root. On Debian/Ubuntu, also install `libxkbcommon-dev`. The first Cargo build downloads the locked dependencies.

~~~sh
make -j4 WITH_NIRI=1
make WITH_NIRI=1 check
make WITH_NIRI=1 install
~~~

Start `hyprsnow` in either session. When NIRI_SOCKET is set the launcher uses the adjacent hyprsnow-niri executable if installed. Use `hyprsnow --check` inside Niri to inspect detected windows and layout accuracy via IPC (it does not test rendering), or `hyprsnow --generic` to force simple snowfall. Stop any running instance before switching modes. Before upgrading from 0.1.x, stop that older instance; 0.2.0 tracks running overlays separately per Wayland display. See the [Niri setup guide](nirisnow/README.md).

## Desktop support

[Shell compatibility and troubleshooting / Совместимость оболочек](COMPATIBILITY.md)

On Hyprland, run `hyprsnow --check-layers` to see which top and overlay surfaces block snow. Caelestia’s transparent drawers and border exclusion are handled automatically. To skip another transparent helper, set `ignore_layers = exact-name, helper-prefix-*` in the config. Replace the examples with your own namespaces. Save to reload. A lone `*` is ignored.


| Session | Behaviour |
| --- | --- |
| Hyprland | Window accumulation, icicles, cursor interaction, workspace tracking and fullscreen pause via Hyprland IPC |
| MangoWC | Window accumulation, icicles, cursor interaction, tag tracking, auto top-bar margin and fullscreen pause via MangoWC IPC (`watch`/`get` over `MANGO_INSTANCE_SIGNATURE`) |
| Niri with Rust backend | Accumulation, icicles, scrolling, tiling and fullscreen pause. No cursor plowing. |
| KDE Plasma Wayland, Sway and other layer-shell compositors | Experimental snowfall only. No window or pointer tracking and no automatic fullscreen pause |
| X11 or Wayland without zwlr_layer_shell_v1 | Unsupported |

Requires EGL and OpenGL ES 3.0. See the [compatibility guide](COMPATIBILITY.md) for what was actually tested. Run `hyprsnow --generic` with the existing instance stopped to force simple snowfall. This mode lays displays out in a virtual horizontal row.

For Hyprland with hyprlang, add this optional shortcut to hyprland.conf:

~~~ini
bind = SUPER SHIFT, S, exec, hyprsnow --toggle
~~~

For Sway, use `bindsym $mod+Shift+s exec hyprsnow --toggle`. In Plasma, add Hyprsnow to Autostart if you want snow at login.

## Tune the snowfall

From the source directory, copy the example once. Existing settings are preserved.

~~~sh
dir="${XDG_CONFIG_HOME:-$HOME/.config}/hyprsnow"
mkdir -p "$dir"
cp -n hyprsnow.conf "$dir/hyprsnow.conf"
~~~

Edit that file while Hyprsnow runs. The default is 60 FPS. For a lighter effect try these values:

~~~ini
fps = 30
rate = 80
max_particles = 3000
mouse = false
~~~

### Snow modes

Switch presets on the fly via CLI or `mode = <name>` in `hyprsnow.conf`:

~~~sh
hyprsnow --list-modes
hyprsnow --mode blizzard   # switches live if already running
hyprsnow --next-mode       # cycles modes (great for a keybind)
hyprsnow --current-mode
~~~

Available modes: `default`, `gentle` (`calm`/`light`), `flurry` (`heavy`), `blizzard` (`storm`), `cozy` (`holiday`/`christmas`), `arctic` (`frost`), and `powder` (`minimal`, no snowdrifts or icicles). Explicit settings below `mode = ...` in the config override the preset, and live switching preserves `fps`, `mouse`, `top_margin`, and `ignore_layers`.

## Установка

На Arch Linux распакуйте [архив с исходниками](https://github.com/tocendence-source/hyprsnow/archive/refs/heads/main.zip) и выполните в папке с `PKGBUILD`:

~~~sh
sudo pacman -S --needed base-devel
makepkg -si
hyprsnow
~~~

В пакет Arch входит Rust-версия для Niri от `//meow`. Запуск в обеих средах — `hyprsnow`. Диагностика Niri — `hyprsnow --check`. [Настройка Niri](nirisnow/README.md).

В Hyprland снег оседает на окнах и реагирует на курсор. Для KDE Plasma Wayland и Sway предусмотрен экспериментальный режим простого снегопада. На X11 программа не работает.

Настройки лежат в [hyprsnow.conf](hyprsnow.conf). Скопируй файл в ~/.config/hyprsnow/ и меняй параметры без перезапуска. Для ноутбука попробуй 30 FPS и отключи реакцию на мышь.
