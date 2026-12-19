# 4. Spotlight

Prioridad P1. Depende de las referencias visuales.

## Componentes

- spotlight/src/ui/window.rs
- spotlight/src/ui/search_bar.rs
- spotlight/src/ui/theme.rs
- spotlight/src/ui/preview/
- spotlight/src/app.rs

## Trabajo

- Comparar el overlay actual de 680 px y el modo preview de 960 px con capturas de Tahoe.
- Definir medidas, posición, sombras y estados según la referencia.
- Revisar resultados agrupados, selección, navegación y acciones contextuales.
- Validar flechas, Return, Escape, espacio y Tab.
- Conservar dispatcher, proveedores, ranking y acciones existentes.
- Comprobar comportamiento en diferentes pantallas y escalas.

## Criterios de aceptación

- La selección se mantiene coherente al llegar resultados nuevos.
- El preview corresponde al resultado seleccionado.
- Los atajos y el cierre restauran el foco esperado.
- Las capturas emparejadas cumplen las métricas aprobadas.
