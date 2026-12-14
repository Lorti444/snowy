pkgname=hyprsnow
pkgver=0.1.0
pkgrel=1
pkgdesc="Wayland snowfall with interactive snowdrifts on Hyprland"
arch=('x86_64' 'aarch64')
url="https://github.com/tocendence-source/hyprsnow"
license=('LicenseRef-All-Rights-Reserved')
depends=('wayland' 'libglvnd' 'gcc-libs' 'glibc')
makedepends=('wayland-protocols' 'pkgconf')
source=(Makefile main.cpp hyprsnow.conf hyprsnow.desktop wlr-layer-shell-unstable-v1.xml)

build() {
    make
}

package() {
    make DESTDIR="$pkgdir" PREFIX=/usr install
    install -Dm644 wlr-layer-shell-unstable-v1.xml "$pkgdir/usr/share/licenses/$pkgname/wlr-layer-shell-unstable-v1.xml"
}
sha256sums=('c78296531c2739372de9bb969fe3633277b742aa9fff0dfb363a45dc5ff8e372'
            '351a4d744f95a23a19868729aa2cde3ad435ef8d66d140c2406204d089ff2fdf'
            '4a179e60b62980b80fd8b897d60f91492a07ea16efd2f71db475528a288a2f73'
            'a069e76f128e421588cdd3acef9211f0ebbd74c86b9db452b96c42130f9bbdc7'
            '996b8c66e1c2276c443336d4cb174634e8e5948823779042f244930525b79cc2')
