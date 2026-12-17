# Marca de Iris

## Nombre

**Iris**: en la mitología griega, la diosa mensajera que trae noticias a los demás, igual que la isla, que te enseña lo que está pasando. El iris también es una flor morada, como el color secundario de la marca.

Los módulos llevan nombres simples, sin nombres propios: **Música**, **Tareas** y **Cesta**.

## Colores

| Uso | Nombre | Hex |
|---|---|---|
| **Principal** (cuerpo de la isla, fondo de los logos) | Negro Iris | `#0B0A10` |
| **Secundario** (acentos, logos, botón de reproducir) | Morado Iris | `#8B5CF6` |
| Texto e iconos sobre negro | Morado claro | `#B9A2FF` |
| Superficies elevadas (campos, filas) | Superficie | `#16131F` |
| Texto | Blanco cálido | `#F4F1FA` |

Las reglas:

- La isla siempre es negra, aunque el escritorio use un tema claro.
- El morado se reserva para lo que importa: el botón de reproducir, la barra de volumen, las casillas marcadas, la pestaña activa y el contador de tareas.
- Los colores están en `src/ui/style.css` como `@define-color`. Basta con cambiar ahí un valor para retocar toda la app.

## Logos

Todos los logos usan solo dos colores, Negro Iris y Morado Iris, con formas geométricas simples sobre un cuadrado redondeado.

| | Archivo | Forma |
|---|---|---|
| <img src="data/brand/iris.svg" width="64"> | `data/brand/iris.svg` | Un iris: anillo morado, pupila negra y un brillo |
| <img src="data/brand/musica.svg" width="64"> | `data/brand/musica.svg` | Ecualizador de cuatro barras |
| <img src="data/brand/tareas.svg" width="64"> | `data/brand/tareas.svg` | Círculo con una marca de completado |
| <img src="data/brand/cesta.svg" width="64"> | `data/brand/cesta.svg` | Cesta con asa |

- **Icono de la app:** `data/io.github.galaxy3p1c.Iris.svg` (el mismo dibujo que `iris.svg`).
- **Iconos de la interfaz:** `data/resources/icons/scalable/actions/iris-*-symbolic.svg`. Son versiones de un solo color que GTK tiñe (de morado en la píldora y en las pestañas activas). Van incrustados en el binario.
