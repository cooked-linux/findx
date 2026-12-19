# 3. Vistas de Finder

Prioridad P1 para vistas existentes y P2 para Galería.

## Componentes

- finder/src/ui/view_mode.rs
- finder/src/ui/icons/
- finder/src/ui/list/
- finder/src/ui/columns/
- finder/src/views/

## Trabajo

- Medir iconos, separación, etiquetas y selección de Finder Tahoe.
- Ajustar filas y encabezados de lista, ordenación y dimensiones de columnas.
- Revisar navegación jerárquica y preview de columnas.
- Conservar selección y carpeta al cambiar de vista.
- Incorporar Galería con preview grande y tira de miniaturas inferior, reutilizando visores.
- Evaluar preferencias por carpeta y comportamiento de selección múltiple.

## Criterios de aceptación

- Las cuatro vistas coinciden con sus referencias aprobadas.
- El cambio de vista conserva el contexto.
- Teclado, ratón y selección múltiple funcionan en las vistas aplicables.
