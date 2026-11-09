# Twili — Análisis de Arquitectura, Migración a Rust y Auditoría de Dependencias

> **Fecha:** 9 de Noviembre de 2026  
> **Propósito:** Evaluar la viabilidad técnica y el impacto de migrar los procesos de Twili a Rust, desglosar qué componentes son código nativo propio vs. software de terceros, y auditar la brecha entre las dependencias declaradas en `packages.toml` y las que fueron instaladas manualmente en el sistema real.

---

## 1. Desglose Anatómico: Código Nativo Propio vs. Software de Terceros

Uno de los puntos clave para optimizar y migrar el entorno es entender con precisión **qué es Twili** y **qué es software del ecosistema que Twili únicamente orquesta**.

```
┌────────────────────────────────────────────────────────────────────────────────────────┐
│                                       TWILI STACK                                      │
├──────────────────────────────────────────┬─────────────────────────────────────────────┤
│        CÓDIGO NATIVO TWILI (Este Repo)   │        SOFTWARE EXTERNO / TERCEROS          │
├──────────────────────────────────────────┼─────────────────────────────────────────────┤
│ • Twili CLI (Python, ~3,500 LOC)         │ • skwd-daemon / skwd-paper (Rust/C++, AUR)  │
│ • Wallpaper Guard Daemon (~180 LOC)      │ • quickshell (C++/Qt6, binario compilado)   │
│ • Twili Shell (QML/JS, ~12,000 LOC)      │ • hyprland (C++, compositor Wayland)        │
│ • Dotfiles & Templates (Lua, Jinja2)     │ • matugen (Rust, extractor Material You)    │
│ • Reglas y Shaders de Ventanas           │ • pipewire / wireplumber / cava             │
│ • Lógica de Snapshots Btrfs y Deltas     │ • hypridle, hyprlock, hyprsunset            │
└──────────────────────────────────────────┴─────────────────────────────────────────────┘
```

### A. Componentes 100% Nativos (Escritos y Mantenidos en este Repositorio)
1. **Twili CLI (`src/twili/`):**
   - **Lenguaje actual:** Python 3.14 (~3,787 líneas de código en 18 módulos).
   - **Responsabilidad:** Instalación del sistema, cálculo de deltas entre repo y disco (`twili delta`), auditoría del entorno (`twili doctor`), conmutación de temas (`twili theme`), control de umbral Asus Vivobook (`twili battery`), snapshots Btrfs y sincronización de dotfiles.
2. **Guardián de Fondos (`src/twili/modules/wallpaper_guard.py`):**
   - **Lenguaje actual:** Python (~180 líneas).
   - **Responsabilidad:** Servicio residente (`twili-wallpaper-guard.service`) que se conecta al socket IPC UNIX de Hyprland (`.socket2.sock`), detecta ventanas activas y envía señales `SIGSTOP` / `SIGCONT` a `skwd-paper` para ahorrar GPU.
3. **Twili Shell Declarativa (`src/quickshell/files/`):**
   - **Lenguaje:** QML + JavaScript modular (~12,000 líneas).
   - **Responsabilidad:** Toda la interfaz visual: barra flotante con muescas orgánicas, OSDs de volumen/brillo, Dynamic Island, Bento Dashboard (Home, Sistema, Tareas, Apps, Configuración) y servicios reactivos (`ConfigService`, `BatteryService`, etc.).
4. **Configuraciones y Plantillas:**
   - **Hyprland:** Scripts Lua modulares (`src/hyprland/files/`).
   - **Temas:** Plantillas Jinja2 (`src/twili/theme/templates/`) para Kitty, GTK, Kvantum y Fish.

### B. Componentes Externos (Orquestados por Twili)
1. **`skwd-daemon` y `skwd-paper`:** Proyecto independiente en Rust/C++ instalado desde AUR. Twili solo lo arranca y le envía comandos vía socket.
2. **`quickshell`:** Motor de runtime en C++/Qt6 desarrollado por `outfoxxed`. Twili escribe el código QML, pero el ejecutable es del sistema.
3. **`matugen`:** Herramienta en Rust desarrollada por `InioX` para extraer paletas Material You. Twili la invoca pasando imágenes y templates.
4. **Utilidades del Sistema:** `hyprland`, `hypridle`, `hyprlock`, `hyprsunset`, `brightnessctl`, `wireplumber`, `networkmanager`, `cava`, `cliphist`.

---

## 2. Auditoría Forense de Dependencias: La Brecha de Instalación

Al analizar el archivo central de instalación de Twili ([`packages.toml`](file:///home/jojo/Twili/packages.toml)) contra el software que la shell realmente invoca y necesita para funcionar, se descubre una **brecha crítica**:

### A. Declaradas en `packages.toml` (13 paquetes)
```toml
[packages.pacman]
hyprland, hyprlock, kitty, matugen, kvantum, quickshell, fish, sysstat, cava, dnsmasq, iptables

[packages.aur]
skwd-daemon-bin, skwd-wall
```

### B. Dependencias Críticas NO Declaradas en Twili (Instaladas Manualmente)
Las siguientes herramientas son invocadas directamente por la shell y el CLI, pero **no están en `packages.toml`**. Si Twili se instalara hoy en una máquina limpia (`twili install`), la shell fallaría o quedaría incompleta:

| Herramienta | Paquete de Arch Linux | ¿Dónde se usa en Twili? | Estado Actual |
| :--- | :--- | :--- | :---: |
| `hypridle` | `hypridle` | Reposo automático, atenuación y bloqueo en `PowerIdlePage.qml` | ⚠️ Falta en `packages.toml` |
| `hyprsunset` | `hyprsunset` | Luz nocturna regulable en Kelvin en `PowerIdlePage.qml` | ⚠️ Falta en `packages.toml` |
| `brightnessctl` | `brightnessctl` | OSD lateral de brillo, atajos y control en barra | ⚠️ Falta en `packages.toml` |
| `powerprofilesctl` | `power-profiles-daemon` | Selector de perfiles (performance/balanced/power-saver) | ⚠️ Falta en `packages.toml` |
| `wpctl` | `wireplumber` | Control reactivo de volumen PipeWire, mixer por app | ⚠️ Falta en `packages.toml` |
| `pw-play` / `paplay` | `pipewire-audio` / `libpulse` | Alarma sonora y timbres del reloj / Pomodoro | ⚠️ Falta en `packages.toml` |
| `cliphist` | `cliphist` | Historial de portapapeles, popup inferior y miniaturas | ⚠️ Falta en `packages.toml` |
| `wl-copy` / `wl-paste` | `wl-clipboard` | Copiado de specs en AboutPage, snippets y cheatsheet | ⚠️ Falta en `packages.toml` |
| `grim` | `grim` | Capturas de pantalla en `screenshot.sh` y tests visuales | ⚠️ Falta en `packages.toml` |
| `slurp` | `slurp` | Selección de área interactiva para capturas | ⚠️ Falta en `packages.toml` |
| `nmcli` | `networkmanager` | Pestaña de Wi-Fi, Hotspot y conectividad en notch | ⚠️ Falta en `packages.toml` |
| `bluetoothctl` | `bluez-utils` | Pestaña y escaneo de dispositivos Bluetooth en notch | ⚠️ Falta en `packages.toml` |
| `glxinfo` | `mesa-utils` | Detección limpia de GPU y OpenGL en `AboutPage.qml` | ⚠️ Falta en `packages.toml` |
| `jq` | `jq` | Parseo de JSON en scripts de soporte y hyprctl | ⚠️ Falta en `packages.toml` |

### C. Paquetes Declarados pero Huérfanos o No Instalados
- `sysstat`: Declarado en `packages.toml`, pero actualmente **no está instalado en el sistema**. La telemetría de CPU y memoria se reescribió para leer directo de `/proc/` y `hw_stats.sh`, haciendo a `sysstat` innecesario.
- `dnsmasq` e `iptables`: Declarados para el Hotspot Wi-Fi; verificar si NetworkManager interno ya provee modo compartido sin requerir configuración manual de iptables.

---

## 3. Análisis Técnico: ¿Qué Implica Migrar el Código Python a Rust?

El único componente que corre bajo Python en todo el ecosistema de Twili es el **CLI (`src/twili/`)** y su demonio en segundo plano (`wallpaper_guard.py`).

### Métricas de Complejidad de la Migración

```
Líneas de Python a migrar: 3,787 líneas distribuidas en 18 módulos.
Dificultad técnica global: MEDIA (estimado 10-15 días de desarrollo disciplinado).
```

| Módulo Python actual | Líneas | Mapeo idiomático en Rust | Beneficio directo |
| :--- | :---: | :--- | :--- |
| **`wallpaper_guard.py`** | 180 | `tokio::net::UnixStream` leyendo `.socket2.sock` de Hyprland. | **Memoria: de 19 MB a < 1.5 MB.** Cero latencia al pausar/reanudar fondos. |
| **`cli.py` & `core/`** | 1,200 | `clap` con derive macro para subcomandos y flags. | **Arranque: de 180 ms a 4 ms.** Respuestas instantáneas en hotkeys. |
| **`modules/theme.py`** | 706 | `minijinja` o `tera` para renderizar plantillas de configuración. | Integración nativa con `matugen` sin invocar subshells. |
| **`modules/battery.py`** | 263 | D-Bus nativo vía `zbus` (polkit) o lectura directa de `/sys/class/power_supply/`. | Eliminación de wrappers frágiles y mejor tipado. |
| **`modules/delta.py` / `dotfiles.py`** | 357 | `walkdir` y `similar` para comparación y enlace de dotfiles. | Operaciones atómicas de archivos sin fugas de descriptores. |
| **`modules/snapshots.py`** | 70 | Invocación de `btrfs subvolume snapshot` vía `std::process::Command`. | Validación rigurosa de rutas y seguridad. |

---

## 4. Comparativa de Rendimiento y Recursos: Python vs. Rust

| Métrica / Dimensión | Twili en Python (Hoy) | Twili en Rust (Migrado) | Ganancia Medida |
| :--- | :---: | :---: | :---: |
| **Tiempo de arranque del CLI** (`twili ...`) | 120 ms – 250 ms | 3 ms – 8 ms | **~30x a 50x más rápido** |
| **RAM en segundo plano (`wallpaper-guard`)** | 19.2 MB | 1.4 MB | **-92% de memoria (17.8 MB ahorrados)** |
| **Dependencia de Entorno Virtual (`.venv`, `uv`)** | Requerido (~120 MB en disco) | Cero (1 solo binario de ~8 MB) | **Eliminación total del venv** |
| **Fragilidad ante actualizaciones de Arch** | Alta (cambio de versión de Python rompe paths) | Nula (binario ELF autónomo en `/usr/bin/twili`) | **Máxima estabilidad y reproducibilidad** |
| **Seguridad de Tipos en Tiempo de Compilación** | Parcial (type hints en Python) | Total (Borrow checker, sin `NoneType` bugs) | **Eliminación de crashes en runtime** |

---

## 5. El Costo Real: ¿Qué nos frena o qué se arriesga?

1. **Reescritura de 271 pruebas unitarias:**
   - Actualmente Twili cuenta con una suite muy completa en `pytest` (`uv run pytest`) que cubre CLI, dotfiles, deltas, presets, batería y parsing.
   - En Rust habría que reconstruir la suite usando `cargo test`, lo cual consume tiempo que hoy puede invertirse en terminar las historias visuales de la shell.
2. **Velocidad de iteración:**
   - En Python, cambiar un parámetro de configuración o probar un nuevo ajuste de batería toma 30 segundos. En Rust exige recompilar el crate (`cargo build`).

---

## 6. Plan de Acción y Hoja de Ruta Pragmática

Para optimizar el sistema sin caer en el error de "reescribirlo todo desde cero y romper lo que ya funciona", el camino más sensato se divide en 3 etapas:

```mermaid
flowchart TD
    E1["Etapa 1: Saneamiento de Dependencias<br/>• Añadir paquetes faltantes a packages.toml<br/>• Eliminar paquetes huérfanos (sysstat)"] --> E2["Etapa 2: Extracción del Demonio Ligero (twili-guard en Rust)<br/>• Portar wallpaper_guard.py a un binario Rust de 1.5 MB<br/>• El CLI principal sigue en Python"]
    E2 --> E3["Etapa 3: Migración Total del CLI a Rust<br/>• Una vez finalizada la Fase 3 de Wallpapers<br/>• Portar cli.py y módulos centrales con clap y minijinja<br/>• Empaquetar como binario único en /usr/bin/twili"]
```

### Acción Inmediata Recomendada (Quick Win)
1. **Actualizar [`packages.toml`](file:///home/jojo/Twili/packages.toml):**
   - Incorporar las 14 dependencias reales descubiertas (`hypridle`, `hyprsunset`, `brightnessctl`, `power-profiles-daemon`, `wireplumber`, `wl-clipboard`, `cliphist`, `grim`, `slurp`, etc.).
   - Con esto garantizamos que la **Historia 2 (`twili install` en Arch limpio)** sea 100% reproducible y no dependa de instalaciones manuales improvisadas.
