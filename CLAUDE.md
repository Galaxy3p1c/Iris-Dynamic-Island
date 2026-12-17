# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

**Iris**: una "Dynamic Island" para escritorios de Linux, compatible con X11 y Wayland.

- App ID: `io.github.galaxy3p1c.Iris`; binario: `iris`.
- Marca: negro `#0B0A10` como color principal y morado `#8B5CF6` como secundario. Los logos usan solo dos colores y formas simples. Los nombres son simples (aves, japonés, griego o mitología). Detalles en `BRAND.md`.
- Interfaz en español. Módulos: Música, Tareas y Cesta.

## Core Features

- **Control de Multimedia**:
  - Control de volumen (deslizador, silencio, rueda sobre la píldora) vía wpctl/pactl.
  - Control de reproducción (pausa, siguiente canción).
  - Visualización de metadatos (título y artista) mediante MPRIS.
- **Lista de Tareas (To-do List)**:
  - Gestión de tareas con checklist interactiva.
- **Cesta de Archivos (File Basket)**:
  - Almacenamiento temporal de archivos para guardar y recuperar rápidamente.

## Project Target

- **Platform**: Linux
- **Display Servers**: X11, Wayland

## Development Notes

- Stack: Rust, GTK4, libadwaita, zbus, rusqlite, gtk4-layer-shell.
- La base de datos SQLite se encuentra en `~/.local/share/iris/tasks.db`.
- La cesta de archivos se almacena en `~/.cache/iris/basket/`.
- Fases 1–4 implementadas y probadas (Xvfb/X11 y Sway headless/Wayland).
- Instalación: `install.sh` (un solo comando; instala dependencias, compila gtk4-layer-shell si falta, Rust, binario, .desktop y autostart).
- Iconos de la interfaz incrustados con GResource (`build.rs`, `data/resources/`).
- CLI: `iris` alterna la isla; `iris musica|tareas|cesta` abre ese módulo (acción `app.show-page`).
- Pruebas: `cargo test` (storage, parseo de volumen y argumentos).
- Fase 5 (blur, empaquetado Flatpak/AppImage) está parcialmente iniciada.
