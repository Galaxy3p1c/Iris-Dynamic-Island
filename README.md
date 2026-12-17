<p align="center">
  <img src="data/brand/iris.svg" width="112" alt="Iris">
</p>

<h1 align="center">Iris</h1>

<p align="center">
  Una <i>Dynamic Island</i> para Linux: música, tareas y una cesta de archivos en una isla negra flotante.<br>
  Funciona en X11 y Wayland.
</p>

<p align="center">
  <img src="docs/screenshots/iris.png" alt="Iris: módulos de Música, Tareas y Cesta">
</p>

---

## Instalación (un solo comando)

```bash
curl -fsSL https://raw.githubusercontent.com/Galaxy3p1c/Iris-Dynamic-Island/main/install.sh | bash
```

El instalador:

1. Instala las dependencias con el gestor de paquetes de tu distro (apt, dnf, pacman o zypper).
2. Compila `gtk4-layer-shell` si tu distro no lo trae (por ejemplo, Ubuntu 24.04).
3. Instala Rust con `rustup` si no lo tienes (o si es anterior a 1.82).
4. Compila e instala `iris` en `~/.local/bin`, con su icono en el menú de aplicaciones.
5. Lo configura para que arranque al iniciar sesión y lo lanza.

Si tenías instalada la versión anterior (MacDock), el instalador la quita y Iris conserva tus tareas y tu cesta.

| Opción | Efecto |
|---|---|
| `--no-autostart` | No arrancar al iniciar sesión |
| `--uninstall` | Desinstalar (tus tareas y la cesta se conservan) |
| `ISLAND_BRANCH=rama` | Instalar otra rama del repositorio |
| `ISLAND_PREFIX=/ruta` | Instalar en otro prefijo (por defecto `~/.local`) |

Desde un clon: `./install.sh [opciones]`. Con curl: `… | bash -s -- [opciones]`.

## Módulos

| | Módulo | Qué hace |
|---|---|---|
| <img src="data/brand/musica.svg" width="48"> | **Música** | Carátula, título y artista del reproductor (MPRIS); anterior, reproducir/pausa y siguiente; volumen del sistema y silencio. Si hay varios reproductores, controla el que está sonando. |
| <img src="data/brand/tareas.svg" width="48"> | **Tareas** | Añade tareas (con Enter o con +), márcalas, bórralas o limpia las completadas. Se guardan en SQLite. |
| <img src="data/brand/cesta.svg" width="48"> | **Cesta** | Suelta archivos o carpetas sobre la isla para guardar una copia. Desde la cesta puedes arrastrarlos a otra app, abrirlos, devolverlos a su sitio (sin sobrescribir nada) o descartarlos. |

## Cómo se usa

<p align="center">
  <img src="docs/screenshots/pildora.png" width="440" alt="La píldora de Iris con la canción actual y las tareas pendientes">
</p>

- **Píldora:** muestra la canción que suena o, si no hay música, el logo, la hora y las tareas pendientes.
- **Clic** en la píldora para expandir o contraer; **Esc** para contraer.
- **Rueda del ratón** sobre la píldora para subir o bajar el volumen.
- **Arrastra archivos** sobre la isla y se abre la Cesta.
- **Desde la terminal o un atajo de teclado:**

  | Comando | Efecto |
  |---|---|
  | `iris` | Abre Iris; si ya está abierta, expande o contrae la isla |
  | `iris musica` | Abre la isla en Música |
  | `iris tareas` | Abre la isla en Tareas |
  | `iris cesta` | Abre la isla en la Cesta |

## Compatibilidad

| Entorno | Comportamiento |
|---|---|
| Wayland con `wlr-layer-shell` (Sway, Hyprland, KDE Plasma, river, niri…) | Se superpone a todas las ventanas, centrada arriba |
| X11 (cualquier gestor de ventanas) | Ventana sin bordes, siempre encima, en todos los escritorios y centrada. La transparencia necesita un compositor (picom, KWin, Mutter…) |
| GNOME en Wayland | GNOME no permite layer-shell, así que se abre como ventana normal |

El volumen usa `wpctl` (PipeWire) o `pactl` (PulseAudio).

## Marca

La isla es **negra** (`#0B0A10`, color principal) con acentos **morados** (`#8B5CF6`, color secundario). Todos los logos usan solo esos dos colores. La paleta completa y las reglas de uso están en [BRAND.md](BRAND.md).

## Compilación manual

Dependencias: Rust ≥ 1.82, GTK4 ≥ 4.10, libadwaita ≥ 1.4, `glib-compile-resources` y, para Wayland, gtk4-layer-shell (opcional).

```bash
cargo build --release
```

Sin layer-shell (solo X11):

```bash
cargo build --release --no-default-features --features x11
```

Pruebas:

```bash
cargo test
```

## Datos

- Tareas: `~/.local/share/iris/tasks.db`
- Cesta: `~/.cache/iris/basket/`

Los datos de versiones anteriores (`~/.local/share/dynamic-island`, `~/.cache/dynamic-island`) se mueven solos la primera vez que abres Iris.

## Estructura

- `src/main.rs`: punto de entrada (una sola instancia).
- `src/ui/island.rs`: ventana, píldora, panel expandible, arrastrar y soltar, actualización del estado.
- `src/ui/compact.rs`, `media.rs`, `tasks.rs`, `basket.rs`: una vista por módulo.
- `src/ui/style.css`: estilos con la paleta de la marca.
- `src/overlay/mod.rs`: layer-shell en Wayland y posicionamiento en X11.
- `src/mpris/mod.rs`: cliente D-Bus MPRIS.
- `src/volume/mod.rs`: volumen del sistema.
- `src/storage/mod.rs`: SQLite para las tareas y la cesta.
- `data/brand/`: logos. `data/resources/`: iconos incrustados en el binario.
- `install.sh`: instalador de un solo comando.
- `docs/screenshots/`: capturas del README (tomadas en Wayland con datos de ejemplo).

## Pendiente

- Desenfoque del fondo (depende del compositor).
- Empaquetado Flatpak/AppImage: `io.github.galaxy3p1c.Iris.yml` es un borrador. En Flatpak, el volumen necesita acceso a `wpctl`/`pactl` del sistema.
