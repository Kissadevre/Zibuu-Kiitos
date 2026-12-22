# ADR 0009: Respaldo cifrado con secretos

- Estado: Aceptado
- Fecha: 2026-12-22

## Contexto

- La exportación nunca incluye llaves ni contraseñas, y no hay
  sincronización entre equipos ([ADR 0002](0002-sin-daemon.md),
  [importar y exportar](../modulos/importar-exportar.md)).
- Si se pierde el equipo, se pierden todas las credenciales guardadas.

## Decisión

- Se agrega un **respaldo** separado de la exportación: un archivo
  `.kiitosbak` que sí incluye secretos, cifrado con una **contraseña propia
  del respaldo** (Argon2id + XChaCha20-Poly1305, cabecera como AAD).
- La exportación sigue igual: nunca lleva secretos.
- El respaldo es **solo manual**.
- La restauración ofrece **reemplazar** (tras copiar la base actual) o
  **combinar** (con vista previa).
- Quedan fuera el historial de monitoreo, el de ejecuciones, el registro de
  acciones y los ajustes propios del equipo.

## Consecuencias

- Un `.kiitosbak` protegido con una contraseña débil es tan riesgoso como la
  bóveda abierta; por eso se exigen 12 caracteres e indicador de fortaleza.
- Una contraseña de respaldo olvidada no se puede recuperar.
- El formato se versiona en la cabecera para poder cambiar la KDF o el
  contenido sin romper los respaldos anteriores.
