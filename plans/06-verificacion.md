# 6. Verificación visual

Prioridad P0 para definir el método y P1–P2 para aplicarlo.

## Método

- Usar contenido equivalente, resolución y escala iguales.
- Capturar estados claro, oscuro, activo, inactivo y foco de teclado.
- Comparar capturas lado a lado y mediante superposición.
- Registrar diferencias de geometría, color, tipografía y comportamiento.
- Separar limitaciones del compositor de diferencias corregibles.

## Pruebas

- Ejecutar las pruebas Rust relevantes para cada cambio.
- Validar manualmente navegación, vistas, Quick Look y Spotlight.
- Comprobar ventanas estrechas y escalado de pantalla.
- Revisar accesibilidad, contraste y navegación por teclado.

## Cierre

- Cada componente cuenta con referencia, captura de Findx y resultado de revisión.
- Las tolerancias se acuerdan después de medir las referencias.
- Las diferencias pendientes quedan registradas con prioridad y motivo.

## Revisión visual de temas

Se revisaron las ventanas de Findx en claro y oscuro con libadwaita en una sesión GNOME Wayland, usando el backend X11 mediante XWayland. GTK 4.24.2 y libadwaita 1.10.0. La sesión notificó una pantalla de 1366 × 768. Se forzó la preferencia de color solo en los procesos de prueba, sin cambiar la configuración del escritorio. Las capturas de Finder están recortadas al contenido visible de 1080 × 680 píxeles. Spotlight muestra la búsqueda vacía con el cursor de texto.

| Escenario | Captura |
| --- | --- |
| Finder claro, columnas | [Claro](visual-verification/finder-light.png) |
| Finder oscuro, columnas | [Oscuro](visual-verification/finder-dark.png) |
| Spotlight vacío | [Claro](visual-verification/spotlight-light.png) · [Oscuro](visual-verification/spotlight-dark.png) |
| Finder frente a la referencia local | [Comparación](visual-verification/finder-tahoe-comparison.png) |

### Observaciones

- Ambos temas cambian el fondo y el texto de forma visible. Los puntos de etiquetas conservan sus colores. En Finder, la barra lateral y la zona principal se distinguen mediante tonos próximos en oscuro y más separados en claro.
- La referencia local [Finder Tahoe](../design/finder%20tahoe.png) muestra una barra lateral más clara y suave, controles de barra de herramientas redondeados y carpetas ilustradas. Findx muestra controles rectangulares, iconos de línea pequeños y una barra lateral de tono más uniforme. El título y los controles quedan más próximos entre sí.
- La referencia muestra iconos y Findx muestra columnas. La comparación adjunta ajusta el ancho de la referencia para facilitar la inspección y no sirve para medir dimensiones equivalentes.
- Spotlight presenta contraste legible en ambos temas y bordes redondeados. La captura X11 no permite evaluar el posicionamiento mediante layer shell ni la transparencia sobre el escritorio en Wayland.

### Pendiente

- P1 Obtener capturas propias de Tahoe en oscuro y de Spotlight en ambos temas. La procedencia y versión exacta de la imagen local de Finder no están documentadas.
- P1 Repetir en Wayland nativo con contenido, vista, escala y foco equivalentes. Comprobar translucidez sobre fondos claros y oscuros.
- P2 Revisar la forma de los controles, la jerarquía de la barra lateral y los iconos de Finder. Validar selección y foco de teclado con capturas equivalentes.

Apple describe el material de Tahoe y las novedades de Spotlight en su [presentación de macOS Tahoe](https://www.apple.com/newsroom/2025/06/macos-tahoe-26-makes-the-mac-more-capable-productive-and-intelligent-than-ever/). No se ha medido la reproducción de Liquid Glass a partir de esa descripción.

## Rediseño de Finder

Tras la primera revisión se ajustaron la barra superior, la barra lateral y las superficies de ambos temas. Las carpetas y los documentos tienen iconos en color, las imágenes muestran miniaturas y las etiquetas aparecen con nombre. Las ventanas nuevas abren en vista de iconos. Las vistas de lista y columnas siguen disponibles.

Las nuevas capturas usan la carpeta `design` y el mismo entorno XWayland de la revisión anterior.

- [Findx claro](visual-verification/finder-redesign-light.png)
- [Findx oscuro](visual-verification/finder-redesign-dark.png)
- [Comparación con la referencia local de Tahoe](visual-verification/finder-redesign-tahoe.png)

La comparación muestra controles redondeados y miniaturas en Findx. La referencia de Tahoe sigue mostrando diferencias en las proporciones, la iconografía y el material de la barra lateral. El posicionamiento y la translucidez en Wayland nativo siguen pendientes.

`cargo build --offline -p finder` y la comprobación de formato finalizaron correctamente. Las pruebas de biblioteca registraron 252 aprobadas y 4 fallidas en Quick Look y el filtro de etiquetas. Dos fallos de Quick Look indicaron que Bubblewrap no pudo crear el socket de red en el entorno de pruebas.

### Seguimiento de pruebas

Las pruebas de miniaturas y búsqueda por etiquetas ahora usan una caché temporal y una base de datos en memoria, respectivamente. Ambas pasan al ejecutarlas por separado. Las dos pruebas de aislamiento de procesos siguen pendientes de revisión.
