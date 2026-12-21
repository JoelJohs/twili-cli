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
    'python'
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
source=(
    "$pkgname::git+ssh://git@github.com/JoelJohs/twili-cli.git#branch=main"
    "twili-dots::git+ssh://git@github.com/JoelJohs/twili-dots.git#branch=main"
    "twili-shell::git+ssh://git@github.com/JoelJohs/twili.git#branch=main"
)
sha256sums=('SKIP' 'SKIP' 'SKIP')

pkgver() {
    cd "$srcdir/$pkgname"
    local ver
    ver=$(git describe --long --tags 2>/dev/null | sed 's/^v//;s/\([^-]*-g\)/r\1/;s/-/./g')
    if [ -z "$ver" ]; then
        ver=$(printf "r%s.%s" "$(git rev-list --count HEAD)" "$(git rev-parse --short=7 HEAD)")
    fi
    echo "$ver"
}

build() {
    cd "$srcdir/$pkgname"
    cargo build --release --locked
}

package() {
    cd "$srcdir/$pkgname"

    # Rust CLI binary
    install -Dm755 target/release/twili "$pkgdir/usr/bin/twili"

    # Templates, manifests and shell assets used by `twili doctor/delta/install`
    install -dm755 "$pkgdir/usr/share/twili/shell"
    cp -r templates "$pkgdir/usr/share/twili/"
    install -Dm644 "$srcdir/twili-dots/packages.toml" "$pkgdir/usr/share/twili/packages.toml"
    install -Dm644 "$srcdir/twili-shell/manifest.toml" "$pkgdir/usr/share/twili/manifest.toml"
    install -Dm644 "$srcdir/twili-shell/manifest.toml" "$pkgdir/usr/share/twili/shell/manifest.toml"
    cp -a "$srcdir/twili-shell/quickshell" "$pkgdir/usr/share/twili/shell/"
    cp -a "$srcdir/twili-shell/sddm" "$pkgdir/usr/share/twili/shell/"
    cp -a "$srcdir/twili-shell/wallpapers" "$pkgdir/usr/share/twili/shell/"

    # Documentation and license
    install -Dm644 README.md "$pkgdir/usr/share/doc/$pkgname/README.md"
    install -Dm644 LICENSE "$pkgdir/usr/share/licenses/$pkgname/LICENSE"

    # Privileged battery helper and polkit policy
    install -Dm755 privileged/twili-battery-helper "$pkgdir/usr/libexec/twili/twili-battery-helper"
    install -Dm644 packaging/polkit/org.twili.policy "$pkgdir/usr/share/polkit-1/actions/org.twili.policy"
}
