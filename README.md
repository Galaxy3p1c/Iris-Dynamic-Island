# MacDock — Dynamic Island para Linux

Una "Dynamic Island" flotante para escritorios Linux, compatible con X11 y Wayland. Ofrece controles multimedia, una lista de tareas persistente y una cesta temporal de archivos.

## Características

- **Píldora flotante** siempre visible en la parte superior central.
- **Controles multimedia** mediante MPRIS (pausa, siguiente, anterior) con actualización de metadatos.
- **Lista de tareas** persistente en SQLite.
- **Cesta de archivos** con drag & drop y copia a caché local.
- **Soporte modo claro/oscuro** vía CSS.
- **Wayland** con `wlr-layer-shell` (wlroots/Hyprland/Sway) y fallback para X11.

## Dependencias

- Rust >= 1.70
- GTK4 >= 4.10
- libadwaita >= 1.4
- gtk4-layer-shell (librería C)
- D-Bus session bus (para MPRIS)

En Fedora:
```bash
sudo dnf install gtk4-devel libadwaita-devel gtk4-layer-shell-devel
```

En Arch:
```bash
sudo pacman -S gtk4 libadwaita gtk4-layer-shell
```

## Construcción

```bash
cargo build --release
```

## Ejecución

```bash
cargo run
```

## Instalación del archivo desktop (opcional)

```bash
sudo install -Dm755 target/release/macdock /usr/local/bin/macdock
sudo install -Dm644 data/com.macdock.island.desktop /usr/share/applications/com.macdock.island.desktop
sudo install -Dm644 data/com.macdock.island.svg /usr/share/icons/hicolor/scalable/apps/com.macdock.island.svg
```

## Estructura

- `src/main.rs` — punto de entrada y UI.
- `src/overlay/mod.rs` — configuración de ventana overlay.
- `src/mpris/mod.rs` — cliente D-Bus MPRIS.
- `src/storage/mod.rs` — SQLite para tareas y cesta.
- `src/ui/` — estilos CSS.
- `data/` — archivo desktop e icono.

## Estado

Fases 1–4 implementadas. Pendiente:
- Desenfoque Gaussiano del fondo.
- Empaquetado Flatpak/AppImage.
- Posicionamiento refinado en X11.
