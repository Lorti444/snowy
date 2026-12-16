pkgname=hyprsnow-interactive
conflicts=('hyprsnow' 'hyprsnow-interactive-git')
pkgver=0.1.1
pkgrel=1
pkgdesc="Wayland snowfall with interactive snowdrifts on Hyprland"
arch=('x86_64' 'aarch64')
url="https://github.com/tocendence-source/hyprsnow"
license=('LicenseRef-All-Rights-Reserved')
depends=('wayland' 'libglvnd' 'gcc-libs' 'glibc')
makedepends=('wayland-protocols' 'pkgconf')
source=(Makefile main.cpp tests.cpp hyprsnow.conf hyprsnow.desktop wlr-layer-shell-unstable-v1.xml)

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
sha256sums=('f026da85cbfe4f75ee4ebeeb9face53d4ad2b800f3f9f25b9ce83241b53602ce'
            'f562d5681ac5ca7868ad2d588d65656b2856a8e6981e0a0b6ecda8af273d8dee'
            '76b6244b681838e0d56701e4f8487fb775ad00cc564b64914110ebba9fa02aa4'
            'aaa7dda90ab1b6f2e918d40e6a3353159aa4edfdeeb6a549cb76a3fbb0a2f6d2'
            'a069e76f128e421588cdd3acef9211f0ebbd74c86b9db452b96c42130f9bbdc7'
            '996b8c66e1c2276c443336d4cb174634e8e5948823779042f244930525b79cc2')
