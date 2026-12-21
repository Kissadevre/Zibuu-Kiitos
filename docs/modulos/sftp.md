# Módulo: SFTP

Explorador y transferencias de archivos por SFTP. Hito 0.3.

## Funciones

- Vista de **dos paneles**; cada panel puede ser el equipo local o cualquier
  host.
- **Local↔remoto** y **remoto↔remoto**. En remoto↔remoto los datos pasan por el
  equipo del usuario (descarga y subida en streaming, sin archivo temporal); la
  UI lo indica y muestra la velocidad.
- Arrastrar y soltar entre paneles y desde el explorador del SO.
- **Cola de transferencias** con concurrencia configurable, progreso, velocidad,
  tiempo restante, pausa, cancelación y reintento.
- **Reanudación** de transferencias interrumpidas cuando el destino permite
  escribir desde un desplazamiento.
- **Conflictos**: preguntar, sobrescribir, omitir, renombrar o sobrescribir si
  es más nuevo; con "aplicar a todos".
- Operaciones: crear carpeta, renombrar, borrar (con confirmación), cambiar
  permisos (chmod), ver propiedades, copiar ruta.
- Carpetas favoritas por host.
- Mostrar u ocultar archivos ocultos; ordenar y filtrar.
- Historial de transferencias.

## Reglas

- Reutiliza la conexión SSH del host si ya hay una sesión abierta; si no, abre
  una propia.
- Las carpetas se transfieren de forma recursiva respetando la cola.
- Los enlaces simbólicos se muestran como tales; seguirlos al copiar es una
  opción.

## Después de 0.3

Editar un archivo remoto en el editor local con subida automática al guardar,
sincronizar carpetas, comparar carpetas.
