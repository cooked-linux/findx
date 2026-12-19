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
