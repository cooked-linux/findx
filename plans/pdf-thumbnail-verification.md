# Miniaturas PDF

Finder utiliza `pdftoppm` de Poppler, disponible en PATH. Si falta, conserva el icono PDF. La caché es en memoria y se descarta al cerrar Finder.

## Verificación manual

- Abrir una carpeta con PDF vertical, horizontal y cuadrado. Comprobar el centrado, el borde y la proporción.
- Abrir PDF con CropBox distinto de MediaBox y rotaciones de 0°, 90°, 180° y 270°. Comparar con la primera página del visor.
- Probar en pantalla HiDPI y en modo oscuro. Una página vacía debe verse blanca.
- Abrir un PDF con contraseña de apertura. Debe aparecer el icono con candado sin diálogo.
- Probar archivos vacíos, truncados y archivos de texto renombrados a .pdf. La lista debe seguir operativa y mostrar el icono genérico.
- Desplazarse por una carpeta con muchos PDF pesados. Navegar a otra carpeta durante el renderizado. Comprobar que la interfaz responde y no aparecen miniaturas de la carpeta anterior.
- Sobrescribir un PDF visible y renombrarlo. Comprobar la actualización de la portada y que la nueva ruta funciona.
- Comprobar vista de iconos, lista y columna de previsualización, incluyendo navegación por teclado y cambios de tamaño.
- Quitar `pdftoppm` del PATH de una sesión de prueba y comprobar el icono de respaldo.

Las pruebas Rust del módulo `pdf_thumbnail` verifican claves de caché, archivos inválidos, rotación, recorte, primera página y sobrescritura. Las pruebas de render requieren Poppler y se omiten si no está instalado.
