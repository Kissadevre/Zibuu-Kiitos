# Editor de archivos remotos

Editar archivos de un servidor (o locales) sin descargarlos. Plan en
[PLAN-1.1 §2](../PLAN-1.1.md#2-editor-de-archivos-remotos).

## Abrir

- Desde SFTP: «Editar» o doble clic en un archivo de texto. Se abre una
  pestaña con CodeMirror 6, que se carga solo al usarlo.
- **Lectura:** por SFTP. Si no hay permiso, Kiitos ofrece «Abrir con sudo»: lee
  el archivo con `stat` y `base64` usando el [sudo](acciones-servidor.md#sudo)
  del host.
- **Archivos grandes:** a partir de 5 MB pide confirmación. El límite absoluto
  es 256 MB.
- **Binarios:** un archivo con bytes NUL en sus primeros 8 KB no se abre.
- **Formato:** se conservan los finales de línea (LF o CRLF). Un archivo que no
  es UTF-8 se abre solo lectura.

## Guardar

Cada archivo abierto recuerda su destino (`usuario@dirección:puerto` y la
ruta de jump hosts). Si el host pasa a apuntar a otro servidor, guardar y
restaurar se rechazan (`host_changed`) hasta volver a abrir el archivo.


1. **Cambios externos:** Kiitos compara el SHA-256 del archivo actual con el
   que tenía al abrirlo. Si cambió, no escribe nada y muestra las diferencias:
   sobrescribir, recargar o cancelar. Justo antes de reemplazar el archivo lo
   comprueba otra vez (también con sudo, con `sha256sum`).
2. **Copia `.bak`:** si está activada (por defecto sí), el original se guarda
   como `<archivo>.bak`. Si la carpeta no permite crearla, se guarda sin copia
   y Kiitos lo avisa. Por SFTP la copia queda en 0600 (solo el
   usuario SSH); con sudo conserva dueño y modo.
3. **Escritura atómica:** un archivo temporal privado en la misma carpeta
   recibe el modo original y se renombra sobre el destino. Un enlace simbólico
   se guarda a través de su destino y sigue siendo enlace. Si el archivo es de
   otra cuenta (carpeta compartida), o la carpeta no permite crear el
   temporal pero el archivo sí se puede escribir, se reescribe en su lugar
   (conserva dueño, grupo y atributos; si falla, se intenta dejar el texto
   anterior).
4. **Con sudo:**
   - El texto va a un archivo privado en el home del usuario.
   - root crea un archivo con `mktemp` junto al destino, le copia todos los
     atributos del original (dueño, modo, ACL, atributos extendidos y
     contexto SELinux, con `cp --attributes-only --preserve=all`; sin GNU cp,
     dueño y modo) y lo renombra encima con `mv`.
   - El archivo temporal siempre se borra.
5. Cada guardado en un servidor queda en el
   [registro de acciones](acciones-servidor.md#registro-de-acciones), sin
   contenido.

## Límites

- Por SFTP no se pueden copiar ACL ni atributos extendidos: al guardar por
  SFTP (reemplazo atómico) se conservan dueño y modo, pero no esos atributos.
  Para archivos que los usan (o con etiqueta SELinux propia), guarda con sudo,
  que conserva todo.

## Bloqueo y salida

- Al bloquear la bóveda, las pestañas del editor se ocultan pero conservan el
  texto sin guardar.
- Salir desde la bandeja o cerrar la ventana con cambios sin guardar pide
  confirmación, e instalar una actualización (que reinicia Kiitos) se
  rechaza hasta guardar o descartar.

## Validar

- Tras guardar, la validación es opcional:
  - **nginx:** un `nginx.conf` se valida como tal (`nginx -t -c <archivo>`).
    Un sitio o un include se valida con `nginx -t`, es decir, la
    configuración que nginx carga; el resultado lo aclara.
  - **sshd:** `sshd -t -f <archivo>`.
  - **Compose:** `docker compose -f <archivo> config -q`.
- nginx y sshd se validan siempre con sudo, porque necesitan leer llaves y
  certificados de root.
- YAML y JSON se validan en la app antes de guardar.
- Si la validación falla y hubo copia `.bak`, «Restaurar copia .bak» devuelve
  el archivo a como estaba.
