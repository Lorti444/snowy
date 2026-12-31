pkgname=snowy
pkgver=0.3.1
pkgrel=1
pkgdesc="Interactive Wayland snowfall for MangoWC (and Hyprland)"
arch=('x86_64' 'aarch64')
url="https://github.com/Lorti444/snowy"
license=('LicenseRef-All-Rights-Reserved')
depends=('wayland' 'libglvnd' 'libgcc' 'libstdc++' 'glibc')
makedepends=('wayland-protocols' 'pkgconf')
optdepends=('fuzzel: mode picker menu (--pick-mode)'
            'libnotify: mode switch notifications')
source=(Makefile main.cpp tests.cpp snowy.conf snowy.desktop wlr-layer-shell-unstable-v1.xml)
sha256sums=('SKIP' 'SKIP' 'SKIP' 'SKIP' 'SKIP' 'SKIP')

build() {
    make
}

check() {
    make check
}

package() {
    make DESTDIR="$pkgdir" PREFIX=/usr install
    install -Dm644 wlr-layer-shell-unstable-v1.xml "$pkgdir/usr/share/licenses/$pkgname/wlr-layer-shell-unstable-v1.xml"
}
