# 5. Quick Look, menús y diálogos

Prioridad P1.

## Componentes

- finder/src/ui/quicklook/
- finder/src/ui/context_menu.rs
- finder/src/ui/inspector/
- finder/src/ui/operations/

## Trabajo

- Revisar el contenedor de Quick Look, sus controles y navegación entre archivos.
- Reutilizar los visores de imagen, PDF, texto y multimedia existentes.
- Comparar menús contextuales por tipo de elemento y selección.
- Revisar orden, separadores, atajos y estados deshabilitados.
- Ajustar presentación de Get Info, conflictos y progreso.
- Validar foco y retorno a la selección al cerrar diálogos.

## Criterios de aceptación

- Espacio abre y cierra Quick Look cuando corresponde al foco.
- Navegar entre archivos actualiza el preview.
- Las acciones de archivos conservan sus efectos actuales.
- Los diálogos permiten identificar claramente la acción y cancelarla.
