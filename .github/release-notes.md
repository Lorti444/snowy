<p align="center">
  <img src="https://raw.githubusercontent.com/Lorti444/snowy/main/assets/snowy-banner.png" alt="Snowy — Interactive snowfall for MangoWC" width="760">
</p>

## ❄ Snowy v0.3.1

### What's fixed
- Fixed levitating snow when moving, resizing, or centering floating windows on MangoWC (`watch all-clients` does not emit events during `movewin`/`resizewin`/`centerwin` or mouse dragging, so Snowy now polls at 30 Hz when floating windows exist and every frame during active movement/animation).

Interactive click-through snowfall for **MangoWC** (and Hyprland / generic Wayland layer-shell), based on [tocendence-source/hyprsnow](https://github.com/tocendence-source/hyprsnow).

### Download & install

#### Arch Linux (recommended)

Download `snowy-0.3.1-1-x86_64.pkg.tar.zst` (and optionally `SHA256SUMS.txt`) from **Assets** below, then run:

```sh
sha256sum -c SHA256SUMS.txt --ignore-missing
sudo pacman -U snowy-0.3.1-1-x86_64.pkg.tar.zst
snowy --toggle
```

Optional dependencies: `fuzzel` (mode picker menu `--pick-mode`), `libnotify` (`notify-send` mode notifications).

To uninstall: `sudo pacman -R snowy`.

#### Build from source

```sh
git clone https://github.com/Lorti444/snowy.git
cd snowy
make -j4
make check
make install
snowy --toggle
```

### Usage

CLI commands:

```sh
snowy --toggle          # start / stop overlay
snowy --pick-mode       # fuzzel/wofi/rofi/dmenu picker (includes clear)
snowy --mode blizzard   # switch mode live (SIGUSR1) with notification
snowy --next-mode       # cycle modes
snowy --clear           # drop all snowdrifts and icicles (SIGUSR2)
snowy --list-modes      # list modes (* marks current)
snowy --current-mode    # print active mode
snowy --check           # MangoWC IPC diagnostics
snowy --check-layers    # check top/overlay layer occlusion
```

### Snow modes

| Mode | Aliases | Particles | Description |
| --- | --- | --- | --- |
| `default` | `normal`, `classic` | `3500` | Balanced winter snowfall |
| `gentle` | `light`, `calm` | `1500` | Calm light snow, soft large flakes, low wind |
| `flurry` | `heavy`, `squall` | `5500` | Dense fluffy snowfall with tall snowdrifts |
| `blizzard` | `storm` | `7500` | Strong wind, gusts, turbulence, heavy drift, cool blue tint |
| `cozy` | `holiday`, `christmas` | `3000` | Warm golden-pastel evening snow with bright glint |
| `arctic` | `frost`, `ice` | `3500` | Cold crystalline frost with long icicles and sparkle |
| `powder` | `ambient`, `minimal` | `1200` | Minimal ambient snowfall without drifts or icicles |

### Customization

Copy the example config once and edit it on the fly (hot-reloaded automatically via `inotify`):

```sh
mkdir -p "${XDG_CONFIG_HOME:-$HOME/.config}/snowy"
cp -n /usr/share/snowy/snowy.conf "${XDG_CONFIG_HOME:-$HOME/.config}/snowy/snowy.conf"
```

Common tweaks:

```ini
mode           = default  ; preset name (options below override the preset)
accumulate     = true     ; set false for snow without drifts
accum_rate     = 0.22     ; buildup speed (0.0..3.0, lower = slower)
max_particles  = 3500     ; particle budget (lower = less CPU)
fps            = 60       ; 30..240 (try 30 on laptops)
mouse          = true     ; cursor plowing interaction
top_margin     = auto     ; auto-detect top bar height, or set px
icicles        = true     ; icicles on window corners
icicle_max_len = 22       ; max icicle length in px
drift          = 1.0      ; wind surface drift strength (0..2.5)
tint_warmth    = 0.15     ; -1.0 (cold) .. 1.0 (warm)
crest_glint    = 0.65     ; snowdrift crest shimmer (0..2.0)
color_top      = #FFE9F3
color_mid      = #FFFFFF
color_shadow   = #DCEEFF
```

---

### По-русски

- **Исправлено:** снег больше не «левитирует» в пустоте при перетаскивании/ресайзе плавающих окон в MangoWC.

1. **Скачай** `snowy-0.3.1-1-x86_64.pkg.tar.zst` из раздела **Assets** ниже.
2. **Установи** на Arch Linux:
   ```sh
   sudo pacman -U snowy-0.3.1-1-x86_64.pkg.tar.zst
   snowy --toggle
   ```
   *(Опционально: `fuzzel` для меню `--pick-mode` и `libnotify` для уведомлений о смене режима.)*
3. **Настрой под себя** — скопируй конфиг и правь на лету (применяется без перезапуска):
   ```sh
   mkdir -p ~/.config/snowy
   cp -n /usr/share/snowy/snowy.conf ~/.config/snowy/snowy.conf
   ```
   Примеры: `mode = cozy`, `accum_rate = 0.08` (совсем медленное накопление), `fps = 30` и `max_particles = 1500` (меньше нагрузки на CPU), `accumulate = false` (снег без сугробов).
