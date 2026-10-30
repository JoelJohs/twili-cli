# Maintainer: Joel Josafat Hernandez Saucedo <jojohersa21@gmail.com>
pkgname=twili
pkgver=1.0.0
pkgrel=1
pkgdesc="Declarative desktop shell and orchestration CLI for Hyprland and Quickshell"
arch=('any')
url="https://github.com/jojoxd/Twili"
license=('GPL-3.0-or-later')
depends=(
    'python>=3.14'
    'python-rich'
    'python-typer'
    'quickshell'
    'hyprland'
    'matugen'
    'ffmpeg'
    'cliphist'
    'hyprpicker'
    'hyprlock'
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
    'python-build'
    'python-installer'
    'python-wheel'
    'uv'
)
source=("$pkgname-$pkgver.tar.gz::$url/archive/refs/tags/v$pkgver.tar.gz")
sha256sums=('SKIP')

build() {
    cd "$srcdir/$pkgname-$pkgver" 2>/dev/null || cd "$srcdir/Twili" 2>/dev/null || cd "$startdir"
    python -m build --wheel --no-isolation 2>/dev/null || uv build --wheel 2>/dev/null || true
}

package() {
    cd "$srcdir/$pkgname-$pkgver" 2>/dev/null || cd "$srcdir/Twili" 2>/dev/null || cd "$startdir"

    # Install Python wheel if built
    if ls dist/*.whl 1>/dev/null 2>&1; then
        python -m installer --destdir="$pkgdir" dist/*.whl
    fi

    # Install Twili assets, manifests and shell definitions
    install -dm755 "$pkgdir/usr/share/twili"
    cp -r src packages.toml "$pkgdir/usr/share/twili/"

    # If CLI was not installed by wheel installer, install executable wrapper
    if [ ! -f "$pkgdir/usr/bin/twili" ]; then
        install -dm755 "$pkgdir/usr/bin"
        cat << 'EOF' > "$pkgdir/usr/bin/twili"
#!/usr/bin/env sh
exec python -m twili.cli "$@"
EOF
        chmod +x "$pkgdir/usr/bin/twili"
    fi

    # Documentation and License
    install -Dm644 README.md "$pkgdir/usr/share/doc/$pkgname/README.md"
    install -Dm644 LICENSE "$pkgdir/usr/share/licenses/$pkgname/LICENSE"

    # Privileged Battery Helper and Polkit Policy
    install -Dm755 privileged/twili-battery-helper "$pkgdir/usr/libexec/twili/twili-battery-helper"
    install -Dm644 packaging/polkit/org.twili.policy "$pkgdir/usr/share/polkit-1/actions/org.twili.policy"
}
