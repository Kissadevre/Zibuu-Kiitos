# Respaldo cifrado de la bóveda

Archivo `.kiitosbak` con **todo** lo que guarda Kiitos, secretos incluidos,
cifrado con una contraseña propia del respaldo. Decisión en
[ADR 0009](../adr/0009-respaldo-cifrado.md); plan en [PLAN-1.1](../PLAN-1.1.md).

No reemplaza a la [exportación](importar-exportar.md), que sigue sin secretos
y sirve para compartir hosts.

## Qué incluye

**Incluye:**

- Hosts, grupos, etiquetas, identidades y perfiles de terminal.
- Llaves SSH con sus passphrases y contraseñas de hosts e identidades.
- Túneles, hosts conocidos, shells locales y favoritos de SFTP.
- Monitores, canales de notificación y sus secretos.
- Servidores Zabbix con sus tokens y vínculos con hosts.
- Snippets, automatizaciones y ajustes.
- Espacios de trabajo guardados.

**No incluye:**

- Historial de monitoreo (resultados, resúmenes por hora y eventos).
- Historial de transferencias y de ejecuciones de automatizaciones.
- Sesiones abiertas ni las pestañas de la última sesión.

## Formato

```
KIITOSBAK\n | longitud de la cabecera (u32 LE) | cabecera JSON | cifrado
```

- La **cabecera** guarda el formato, la versión, la fecha, la versión de la
  app y la del esquema, más los parámetros Argon2id, la sal y el nonce.
- El **cifrado** es XChaCha20-Poly1305, con una clave derivada con Argon2id
  (64 MiB, 3 iteraciones). La marca inicial y la cabecera son los datos
  asociados (AAD): cualquier cambio en ellas o en el cuerpo hace fallar el
  descifrado.
- El **contenido descifrado** es la llave de datos de la bóveda (32 bytes)
  seguida de una copia SQLite de la base, sin los historiales y sin los
  metadatos de la bóveda.

## Crear

Ajustes → Respaldo → «Crear respaldo»:

- Se elige una contraseña de al menos 12 caracteres, distinta de la maestra.
  Si se olvida, el respaldo no se puede abrir.
- La copia temporal de la base se escribe en la carpeta de datos (0600) y se
  borra al terminar.
- El archivo final se guarda con permisos 0600.

## Restaurar

1. Elegir el archivo y escribir su contraseña.
2. Kiitos lo descifra a una base temporal privada en la carpeta de datos y le
   aplica las migraciones si viene de una versión anterior. Un respaldo de
   una versión más nueva se rechaza (`backup_newer`).
3. Vista previa: fecha, versión y, por sección, cuántos registros trae y
   cuántos son nuevos. También avisa de los hosts con el mismo nombre que uno
   existente.
4. Elegir el modo:
   - **Reemplazar:**
     - Pide la contraseña maestra actual, o una nueva si el equipo aún no
       tiene bóveda. Con archivos sin guardar en el editor se rechaza hasta
       guardarlos o descartarlos (Kiitos se reinicia).
     - Deja la restauración preparada en la carpeta de datos: la base
       descifrada y un marcador con la llave de datos del respaldo,
       envuelta con esa contraseña. Después bloquea y reinicia Kiitos.
     - Al arrancar, antes de que exista cualquier sesión o tarea:
       1. Copia la base actual a `backups/antes-de-restaurar-<fecha>.db`.
       2. Reemplaza los datos y vacía los historiales.
       3. Conserva los ajustes de este equipo (inicio con el sistema,
          bandeja, agente) y desactiva «Recordar en este equipo».
     - Si algo falla en ese arranque, la base actual queda como estaba y la
       restauración preparada se descarta. Kiitos lo avisa con un diálogo
       al abrir y deja el detalle en el log.
   - **Combinar** (solo con la bóveda desbloqueada):
     - Agrega lo que no existe, comparando por id (las etiquetas por
       nombre).
     - Vuelve a cifrar los secretos nuevos con la llave local.
     - No toca lo existente ni los ajustes.
     - Descarta lo que dependa de algo que no se agregó y lo informa.

- Los ajustes propios del equipo no se guardan en el archivo.
- La copia descifrada se borra al terminar, al cancelar o al bloquear la
  bóveda.
