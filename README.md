# twili-cli

CLI en **Rust** que gestiona el ciclo completo del escritorio Twili: instalación modular, sincronización desde git, diagnóstico, theming Material 3, wallpapers, modo gamer y utilidades de Hyprland.

## Compilación e instalación

```bash
cargo build --release
install -Dm755 target/release/twili ~/.local/bin/twili
```

## Tests

```bash
cargo test
```

## Comandos principales

| Comando | Uso |
| --- | --- |
| `twili install` | Instala paquetes y despliega dotfiles según `packages.toml` y `manifest.toml` |
| `twili update` | Sincroniza `twili-cli`, `twili-dots` y `twili` desde `origin/main` |
| `twili doctor [--json]` | Verifica paquetes, servicios, dotfiles, repos y permisos |
| `twili delta [--json]` | Muestra diferencias entre los repos y el sistema activo |
| `twili theme apply` | Genera y aplica tokens Material 3, GTK, Qt, Kitty, Hyprland, Lockscreen y SDDM |
| `twili scheme set [-r]` | Aplica esquemas de color predefinidos (`-r` aleatorio) |
| `twili wallpaper set [-r]` | Aplica fondo con `skwd` (`-r` aleatorio con filtro de resolución) |
| `twili gamer {on\|off\|toggle\|refresh\|status}` | Activa/desactiva modo de baja latencia |
| `twili toggle <workspace>` | Alterna workspaces especiales configurados en `twili/cli.json` |
| `twili resizer --daemon` | Demonio de reglas dinámicas de tamaño/flotado en Hyprland |
| `twili screenshot [-r] [-f] [-w] [--swappy] [--ocr]` | Captura pantalla/región/ventana, anotación con `swappy` u OCR con `tesseract` |
| `twili record [-r] [-s] [-p] [-c]` | Grabación de pantalla con `wf-recorder` (toggle por `$XDG_RUNTIME_DIR/twili-record.pid`) |
| `twili clipboard [-d\|--wipe]` | Historial de `cliphist` vía `fuzzel`/`rofi`/`walker` |
| `twili emoji [-p\|-f]` | Selector de emojis y glifos Nerd Font |
| `twili stats [--json] [-w]` | Telemetría de CPU, GPU, memoria y red |
| `twili shell` / `twili lyrics` / `twili completions` | Control de Quickshell, letras LRC offline-first y autocompletado |
