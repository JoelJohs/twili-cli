# Maintainer: Joel Josafat Hernandez Saucedo <jojohersa21@gmail.com>
pkgname=twili
pkgver=1.0.0
pkgrel=1
pkgdesc="Declarative desktop shell and orchestration CLI for Hyprland and Quickshell"
arch=('x86_64')
url="https://github.com/JoelJohs/Twili"
license=('GPL-3.0-or-later')
depends=(
    'quickshell'
    'hyprland'
    'matugen'
    'ffmpeg'
    'cliphist'
    'hyprpicker'
    'hyprlock'
    'brightnessctl'
    'wireplumber'
    'power-profiles-daemon'
)
optdepends=(
    'kitty: Default GPU-accelerated terminal emulator'
    'fish: Smart, user-friendly interactive shell'
    'kvantum: Qt theme synchronization with Material You'
    'yazi: Blazing fast terminal file manager'
    'thunar: Modern graphical file manager'
    'skwd-wall: Wallpaper and animated video backgrounds'
)
makedepends=(
    'git'
    'cargo'
    'rust'
)
source=("$pkgname::git+ssh://git@github.com/JoelJohs/Twili.git#branch=main")
sha256sums=('SKIP')

pkgver() {
    cd "$srcdir/$pkgname" 2>/dev/null || cd "$startdir"
    local ver
    ver=$(git describe --long --tags 2>/dev/null | sed 's/^v//;s/\([^-]*-g\)/r\1/;s/-/./g')
    if [ -z "$ver" ]; then
        ver=$(printf "r%s.%s" "$(git rev-list --count HEAD)" "$(git rev-parse --short=7 HEAD)")
    fi
    echo "$ver"
}

build() {
    cd "$srcdir/$pkgname" 2>/dev/null || cd "$startdir"
    cargo build --release --locked
}

package() {
    cd "$srcdir/$pkgname" 2>/dev/null || cd "$startdir"

    # Install compiled Rust binary
    install -Dm755 target/release/twili "$pkgdir/usr/bin/twili"

    # Install Twili assets, templates, and shell definitions
    install -dm755 "$pkgdir/usr/share/twili"
    cp -r src templates packages.toml "$pkgdir/usr/share/twili/"

    # Documentation and License
    install -Dm644 README.md "$pkgdir/usr/share/doc/$pkgname/README.md"
    install -Dm644 LICENSE "$pkgdir/usr/share/licenses/$pkgname/LICENSE"

    # Privileged Battery Helper and Polkit Policy
    install -Dm755 privileged/twili-battery-helper "$pkgdir/usr/libexec/twili/twili-battery-helper"
    install -Dm644 packaging/polkit/org.twili.policy "$pkgdir/usr/share/polkit-1/actions/org.twili.policy"
}
