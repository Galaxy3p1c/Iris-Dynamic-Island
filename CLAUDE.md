# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

Creación de una "Dynamic Island" para escritorios de Linux, compatible con X11 y Wayland.

## Core Features

- **Control de Multimedia**:
  - Control de volumen (subir/bajar). *(pendiente)*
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
- La base de datos SQLite se encuentra en `~/.local/share/dynamic-island/tasks.db`.
- La cesta de archivos se almacena en `~/.cache/dynamic-island/basket/`.
- Fases 1–4 del plan de implementación están en desarrollo activo.
- Fase 5 (blur, empaquetado Flatpak/AppImage) está parcialmente iniciada.
