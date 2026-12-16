pkgname=hyprsnow-interactive
conflicts=('hyprsnow' 'hyprsnow-interactive-git')
pkgver=0.2.0
pkgrel=1
pkgdesc="Wayland snowfall with interactive Hyprland and Niri backends"
arch=('x86_64' 'aarch64')
url="https://github.com/tocendence-source/hyprsnow"
license=('LicenseRef-All-Rights-Reserved')
depends=('wayland' 'libglvnd' 'gcc-libs' 'glibc' 'libxkbcommon')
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
98e4906858a53860db7d25d6eb0352c525d575024c77fe0fff2154679bd2995b  nirisnow/src/niri.rs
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
sha256sums=('32c779305c35419b9f30643b9b0ef2f548f914315e156ca36f5c8f86b8b673aa'
            '256fe5e6c0417deb1c4d293b707af2cf9fad4764507d6636b1b37e50be53ae64'
            '2485c035d4b56bc6ca59ab1879bbd3857809b4b086a0bf089f792543f865b5b6'
            'aaa7dda90ab1b6f2e918d40e6a3353159aa4edfdeeb6a549cb76a3fbb0a2f6d2'
            'a069e76f128e421588cdd3acef9211f0ebbd74c86b9db452b96c42130f9bbdc7'
            '996b8c66e1c2276c443336d4cb174634e8e5948823779042f244930525b79cc2')
