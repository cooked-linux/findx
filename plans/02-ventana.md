# 2. Ventana, toolbar y sidebar

Prioridad P0–P1. Depende de las referencias visuales.

## Componentes

- finder/src/ui/window.rs
- finder/src/ui/header_bar.rs
- finder/src/ui/sidebar.rs
- finder/src/ui/theme.rs

## Trabajo

- Evaluar decoración de ventana, controles del sistema y composición del fondo en Linux.
- Reemplazar la distribución de controles de la toolbar según las capturas de Tahoe.
- Usar iconos coherentes y estados activo, inactivo, hover y foco.
- Adaptar controles al ancho disponible mediante menús de desbordamiento.
- Ajustar filas, separadores, secciones y selección del sidebar.
- Mantener callbacks, navegación, favoritos, etiquetas y volúmenes.

## Criterios de aceptación

- Navegación y acciones existentes conservadas.
- Toolbar utilizable en ventanas estrechas.
- Comparación visual aprobada en tema claro y oscuro.
- Controles accesibles mediante teclado y tecnologías de asistencia.

## Avance

- La barra mueve las acciones secundarias al menú «More actions» al reducir el ancho. La búsqueda y los controles de vista permanecen disponibles.
- Las filas de favoritos, ubicaciones y etiquetas admiten foco y activación con Enter o Espacio. Los controles de la barra tienen nombres accesibles e indicador de foco.
- Las rutas y la barra de búsqueda admiten desplazamiento horizontal cuando falta espacio.
- Se comprobó la ventana en XWayland a [600 × 480](visual-verification/finder-toolbar-compact.png) y [874 × 480](visual-verification/finder-toolbar-medium.png). La barra se recompone sin recortar los controles en estas capturas.

Quedan pendientes la validación manual con lector de pantalla, el compositor Wayland nativo y la aprobación visual final. La integración de Galería se trabaja por separado.
