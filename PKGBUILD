pkgname=hyprsnow-interactive
conflicts=('hyprsnow' 'hyprsnow-interactive-git')
pkgver=0.2.0
pkgrel=1
pkgdesc="Wayland snowfall with interactive snowdrifts on Hyprland"
arch=('x86_64' 'aarch64')
url="https://github.com/tocendence-source/hyprsnow"
license=('LicenseRef-All-Rights-Reserved')
depends=('wayland' 'libglvnd' 'gcc-libs' 'glibc')
makedepends=('wayland-protocols' 'pkgconf' 'cargo')
source=(Makefile main.cpp tests.cpp hyprsnow.conf hyprsnow.desktop wlr-layer-shell-unstable-v1.xml)

# makepkg flattens local source paths. Preserve the Cargo layout and check each input.
prepare() {
    mkdir -p nirisnow/src
    cp "$startdir"/nirisnow/Cargo.{toml,lock} nirisnow/
    cp "$startdir"/nirisnow/src/{config,main,niri,physics,renderer}.rs nirisnow/src/
    sha256sum -c <<'SUMS'
9ac7641811e293a0aac2bd39f53ab7500f8a23048aeafe5f811311958945ae1c  nirisnow/Cargo.lock
f2a9697eb674198eaeb7d4e60f0c901b6002750cd4d9224597e8200098bd4883  nirisnow/Cargo.toml
b6c82ea17916c8abe586bf676cae1b21e3979dc4c656bb2c712218b53245e929  nirisnow/src/config.rs
8128f4629f435b7cc5d61388b64d875a84d04debb35ba2c6276376a89945731b  nirisnow/src/main.rs
ae53673306da57de21f653517dafcb920d6739856a9a2fb4a305abdd4521d062  nirisnow/src/niri.rs
ccda1bc4489c33f6682c65eb08cb681b38a76fc943fe68a34203ed9d907af605  nirisnow/src/physics.rs
c9b68bb3583f087d0b6cd8080c749be58897fac56da019f2a5f0a3aead32dd73  nirisnow/src/renderer.rs
SUMS
}

build() {
    make WITH_NIRI=1
}

check() {
    make WITH_NIRI=1 check
}

package() {
    make WITH_NIRI=1 DESTDIR="$pkgdir" PREFIX=/usr install
    install -Dm644 wlr-layer-shell-unstable-v1.xml "$pkgdir/usr/share/licenses/$pkgname/wlr-layer-shell-unstable-v1.xml"
}
sha256sums=('c5fe0a09fe2fd7382724f23c9bec23edfbd2c84356d3d965fa264f370fee4445'
            '204d6e6c08c441a944b20290c5846c37dff2ff71a6b58b1f6178c1766adb5c1b'
            '76b6244b681838e0d56701e4f8487fb775ad00cc564b64914110ebba9fa02aa4'
            'aaa7dda90ab1b6f2e918d40e6a3353159aa4edfdeeb6a549cb76a3fbb0a2f6d2'
            'a069e76f128e421588cdd3acef9211f0ebbd74c86b9db452b96c42130f9bbdc7'
            '996b8c66e1c2276c443336d4cb174634e8e5948823779042f244930525b79cc2')
