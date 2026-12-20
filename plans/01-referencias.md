# 1. Referencias y mediciones

Prioridad P0.

## Objetivo

Establecer una referencia verificable de macOS Tahoe y del estado actual de Findx.

## Trabajo

- Capturar Finder y Spotlight en macOS 26 con tema claro y oscuro.
- Ejecutar Findx en Linux con GTK4, libadwaita y un compositor compatible con layer shell.
- Registrar resolución, escala, versión del sistema, tema y estado de foco. En Linux, incluir compositor, backend gráfico, versiones de GTK/libadwaita y fuentes utilizadas.
- Repetir escenarios con el mismo contenido de carpetas y consultas.
- Preparar carpetas y consultas de prueba reproducibles, con el mismo contenido en ambos sistemas.
- Medir límites de ventana, toolbar, sidebar, filas, iconos, tipografía, radios y sombras. Distinguir píxeles físicos de unidades lógicas e indicar las medidas aproximadas.
- Evaluar qué efectos permite el compositor, cuáles requieren otra solución y cuáles quedan pendientes.

## Registro de referencias

- Guardar las capturas por sistema y escenario, con nombres que incluyan versión, escala, tema y estado de foco. Asociar los metadatos del entorno a cada conjunto.
- Distinguir capturas propias de imágenes de documentación de Apple. Registrar la procedencia y versión verificable de cada referencia.
- Si no hay acceso a macOS 26, marcar las capturas correspondientes como pendientes y registrar la dependencia.

## Escenarios

Ventana vacía y poblada, iconos, lista, columnas, galería, preview, menú contextual, Get Info, Quick Look, Spotlight vacío y con resultados.

## Criterios de aceptación

- Cada escenario cuenta con capturas emparejadas y metadatos, o queda marcado como pendiente con su motivo.
- Tabla de métricas observadas con unidades, fuente de cada medida e indicación de aproximaciones.
- Diferencias técnicas y decisiones pendientes documentadas, incluidas las limitaciones del compositor.
