# MacDock — Dynamic Island para Linux

Una "Dynamic Island" flotante para escritorios Linux, compatible con X11 y Wayland. Ofrece controles multimedia, volumen, una lista de tareas persistente y una cesta temporal de archivos.

## Instalación (un solo comando)

```bash
curl -fsSL https://raw.githubusercontent.com/Galaxy3p1c/Ep1c-Dinamic-island/main/install.sh | bash
```

El instalador:

1. Instala las dependencias con el gestor de paquetes de tu distro (apt, dnf, pacman o zypper).
2. Si tu distro no trae `gtk4-layer-shell` (p. ej. Ubuntu 24.04), lo compila desde el código fuente.
3. Instala Rust con `rustup` si no lo tienes (o si es anterior a 1.82).
4. Compila e instala `macdock` en `~/.local/bin`, con acceso directo e icono en el menú de aplicaciones.
5. Lo configura para que arranque al iniciar sesión y lo lanza.

Opciones (desde un clon: `./install.sh [opciones]`; con curl: `… | bash -s -- [opciones]`):

| Opción | Efecto |
|---|---|
| `--no-autostart` | No arrancar al iniciar sesión |
| `--uninstall` | Desinstalar (tus tareas y la cesta se conservan) |
| `ISLAND_BRANCH=rama` | Instalar otra rama del repositorio |
| `ISLAND_PREFIX=/ruta` | Instalar en otro prefijo (por defecto `~/.local`) |

## Características

- **Píldora compacta** arriba al centro: muestra la canción actual (carátula, título, artista, estado) o, si no suena nada, la hora y el número de tareas pendientes.
- **Clic** en la píldora para expandir/contraer; **Esc** para contraer; **rueda del ratón** sobre la píldora para subir/bajar el volumen.
- **Multimedia (MPRIS)**: anterior, reproducir/pausa, siguiente. Si hay varios reproductores, se elige el que está sonando.
- **Volumen del sistema**: deslizador y silencio, vía `wpctl` (PipeWire) o `pactl` (PulseAudio).
- **Tareas**: añadir (Enter o +), marcar, borrar, "Limpiar completadas". Se guardan en SQLite.
- **Cesta de archivos**: arrastra archivos o carpetas sobre la isla (se expande sola), o usa "Añadir archivos…". Cada elemento se puede abrir, arrastrar fuera de la isla, restaurar a su ubicación original (sin sobrescribir nada) o descartar.
- **Modo claro/oscuro** automático según el escritorio.
- Una sola instancia: volver a lanzar `macdock` expande/contrae la isla (útil para un atajo de teclado).

## Compatibilidad

| Entorno | Comportamiento |
|---|---|
| Wayland con `wlr-layer-shell` (Sway, Hyprland, KDE Plasma, river, niri…) | Overlay real sobre todas las ventanas, centrado arriba |
| X11 (cualquier WM) | Ventana sin bordes, siempre encima, en todos los escritorios, fuera de la barra de tareas y centrada. La transparencia requiere un compositor (picom, KWin, Mutter…) |
| GNOME en Wayland | GNOME no soporta layer-shell: se abre como ventana normal |

## Compilación manual

Dependencias: Rust ≥ 1.82, GTK4 ≥ 4.10, libadwaita ≥ 1.4, gtk4-layer-shell (opcional, para Wayland).

```bash
cargo build --release
```

Sin soporte de layer-shell (solo X11):

```bash
cargo build --release --no-default-features --features x11
```

Pruebas:

```bash
cargo test
```

## Datos

- Tareas: `~/.local/share/dynamic-island/tasks.db`
- Cesta: `~/.cache/dynamic-island/basket/`

## Estructura

- `src/main.rs` — punto de entrada (instancia única).
- `src/ui/island.rs` — ventana, píldora + panel expandible, arrastrar y soltar, sondeo de estado.
- `src/ui/compact.rs`, `media.rs`, `tasks.rs`, `basket.rs` — cada vista.
- `src/overlay/mod.rs` — layer-shell en Wayland y posicionamiento en X11.
- `src/mpris/mod.rs` — cliente D-Bus MPRIS.
- `src/volume/mod.rs` — volumen del sistema (wpctl/pactl).
- `src/storage/mod.rs` — SQLite para tareas y cesta.
- `install.sh` — instalador de un comando.

## Pendiente

- Desenfoque del fondo (depende del compositor).
- Empaquetado Flatpak/AppImage (`com.macdock.island.yml` es un borrador; en Flatpak el control de volumen necesita acceso a `wpctl`/`pactl` del host).
