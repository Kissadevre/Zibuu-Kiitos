# Seguridad

Kiitos guarda las llaves y contraseñas de muchos servidores. Un fallo aquí
compromete toda la infraestructura del usuario, así que estas reglas aplican
desde el primer commit.

## Modelo de amenazas

| Amenaza | Defensa |
|---|---|
| Robo del equipo o copia del archivo de datos | Secretos cifrados con una llave derivada de la contraseña maestra. Sin la contraseña no se pueden leer. |
| Otra persona usando la sesión abierta del SO | Bloqueo al abrir la app y auto-bloqueo por inactividad. |
| XSS o dependencia maliciosa en el frontend | Los secretos nunca cruzan a la WebView; CSP estricta; capabilities mínimas de Tauri. |
| Servidor suplantado (MITM) | Verificación de host keys: se confía en el primer uso y se bloquea si cambia. |
| Fugas en logs, reportes de errores o exportaciones | Ningún secreto se registra ni se exporta; los reportes de errores son opt-in y se filtran. |
| Actualización maliciosa | Actualizaciones firmadas con la llave del updater; el cliente rechaza firmas inválidas. |

Fuera de alcance: malware con privilegios en el equipo del usuario mientras la
bóveda está desbloqueada (puede leer la memoria del proceso).

## Bóveda

Decisión en [ADR 0003](adr/0003-boveda-cifrado-por-secreto.md).

1. Al crear la bóveda, el usuario define una **contraseña maestra**.
2. **Argon2id** deriva la KEK (llave de cifrado de llaves) a partir de la
   contraseña y un `salt` aleatorio. Parámetros iniciales: 64 MiB de memoria,
   3 iteraciones, 1 hilo de paralelismo, ajustables y guardados en
   `vault_meta` para poder subirlos después.
3. Se genera una **DEK** (llave de datos) aleatoria de 256 bits. La KEK la
   cifra (`wrapped_dek`).
4. Cada secreto se cifra con la DEK usando **XChaCha20-Poly1305**, con nonce
   aleatorio de 192 bits por secreto. El `id` y el `kind` del secreto van como
   datos asociados (AAD), para que no se puedan intercambiar entre filas.
5. Cambiar la contraseña maestra solo vuelve a cifrar la DEK.

No hay recuperación: si se olvida la contraseña maestra, los secretos se
pierden (hosts, grupos y monitores siguen ahí). La UI lo advierte al crearla.

### Desbloqueo

- Al abrir la app se pide la contraseña maestra; sin ella no se muestra nada.
- Opción **"Recordar en este equipo"** (desactivada por defecto): guarda la DEK
  en el keyring del SO (Keychain, Credential Manager, Secret Service). Si el
  keyring no está disponible, la opción se oculta.
- **Auto-bloqueo** tras 15 minutos sin actividad (configurable, o desactivado).
  También bloqueo manual y al suspender el equipo (configurable).
- Bloqueada: la DEK se borra de memoria; las sesiones SSH abiertas siguen
  vivas pero la UI queda tapada; el monitoreo sigue con las credenciales que
  ya tenga en uso; no se abren conexiones nuevas que pidan secretos.

## Manejo de secretos en memoria

- Tipos `secrecy::SecretBox` y `zeroize` para contraseñas, DEK y llaves
  privadas descifradas.
- Se descifran justo antes de usarse y se descartan al terminar.
- `Debug` y `Display` de los tipos con secretos nunca muestran el valor.

## Frontend

- Ningún command devuelve un secreto. Formularios de contraseña o llave envían
  el valor a Rust una sola vez para cifrarlo; después solo se maneja su `id`.
- Las llaves públicas y fingerprints sí se muestran.
- CSP sin `unsafe-eval`; sin contenido remoto en la WebView.
- `freezePrototype` de Tauri desactivado: xterm.js y ECharts modifican
  objetos al cargar y fallan con `Object.prototype` congelado (1.0.0 mostraba
  la terminal vacía). `app/tests/tauri-runtime.test.ts` carga esas librerías
  con la configuración de Tauri para que no vuelva a pasar.
- Capabilities de Tauri por ventana, sin `fs` ni `shell` genéricos. Abrir enlaces
  se limita a direcciones `http` y `https`.
- El portapapeles se escribe desde Rust (`clipboard_write`); la interfaz no tiene
  permiso para leerlo con el plugin.

## Host keys

- Primera conexión: se muestra el fingerprint SHA-256 y el usuario lo acepta
  (una vez o para siempre).
- Si la llave cambia: conexión bloqueada con un aviso claro y la opción de
  reemplazarla de forma explícita.
- Se puede importar `~/.ssh/known_hosts` (con hosts en texto plano; los
  hasheados se reconocen al conectar).

## Logs y diagnóstico

- `tracing` con rotación diaria y retención de 14 días.
- Se registran ids, nunca secretos ni comandos con contraseñas. La salida de
  terminal no se registra salvo que el usuario active el log de sesión.
- "Copiar diagnóstico" incluye versión, SO y logs recientes, ya sin secretos y
  con la carpeta personal cambiada por `~`.
- Ajustes → General → Debug añade detalle: nombre de cada comando interno (nunca
  sus argumentos), errores de la interfaz, y pasos y duración de las conexiones
  SSH, con dirección y puerto. De `russh` solo se activan los módulos de
  negociación y autenticación, revisados: no escriben credenciales ni tráfico.
  Los errores pueden citar usuarios, rutas o mensajes de un servidor; la
  interfaz avisa de revisarlos antes de compartirlos.

## Reportes de errores

Opt-in, desactivados por defecto; servicio pendiente
([PENDIENTES](PENDIENTES.md)). Si se activan: solo errores fatales, sin
direcciones de hosts, nombres de usuario ni rutas personales.

## Exportaciones y respaldos

- El JSON exportado nunca contiene secretos: ni contraseñas, ni llaves
  privadas, ni passphrases, ni tokens. Ver
  [importar/exportar](modulos/importar-exportar.md).
- El respaldo `.kiitosbak` sí los contiene. Va cifrado con una contraseña
  propia (Argon2id + XChaCha20-Poly1305, cabecera como AAD).
- La copia descifrada que se usa al restaurar vive en la carpeta de datos
  (0600) y se borra al terminar, al cancelar o al bloquear la bóveda. Ver
  [respaldo](modulos/respaldo.md) y [ADR 0009](adr/0009-respaldo-cifrado.md).
- La carpeta de datos se restringe a 0700 y la base a 0600 al arrancar (en
  Linux y macOS).

## Dependencias

`cargo-deny` (licencias, advisories, crates duplicados) y `osv-scanner` en CI
y antes de cada release. Las dependencias nuevas se revisan antes de añadirse.
