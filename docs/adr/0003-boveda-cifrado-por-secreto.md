# ADR 0003: Bóveda con cifrado por secreto y bloqueo al abrir

- Estado: Aceptado
- Fecha: 2026-12-21

## Contexto

Kiitos guarda llaves privadas, contraseñas y tokens. Opciones: cifrar toda la
base (SQLCipher) o cifrar cada secreto y proteger el resto con el bloqueo de
la app.

## Decisión

- Contraseña maestra → Argon2id → KEK; la KEK cifra una DEK aleatoria; la DEK
  cifra cada secreto con XChaCha20-Poly1305 (AAD con id y tipo).
- El resto de la base (hosts, grupos, monitores) queda en SQLite sin cifrar.
- La app pide la contraseña maestra al abrir y no muestra nada sin ella.
- "Recordar en este equipo" con el keyring del SO, opcional y desactivado por
  defecto.
- Auto-bloqueo a los 15 minutos de inactividad, configurable.

## Alternativa descartada

SQLCipher: protege también nombres e IPs en disco, pero complica la
compilación multiplataforma (OpenSSL o variantes vendorizadas) y la
integración con `sqlx`.

## Consecuencias

- Quien copie el archivo de datos puede ver nombres, direcciones y usuarios,
  pero no secretos. Queda documentado en [seguridad](../SEGURIDAD.md).
- Cambiar la contraseña maestra es instantáneo (solo se vuelve a cifrar la
  DEK).
- Sin recuperación si se olvida la contraseña.
