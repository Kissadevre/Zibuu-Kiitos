# ADR 0008: `ring` como proveedor criptográfico y sin `chrono`

- Estado: Aceptado
- Fecha: 2026-12-21

## Contexto

- `russh`, `reqwest`, `rustls` y `sqlx` usan por defecto `aws-lc-rs`, que en
  Windows exige CMake y NASM al compilar.
- `cargo deny` marca `chrono` como sin mantenimiento (RUSTSEC-2026-0543).

## Decisión

- Se compila con `ring` en todo el árbol (`russh` feature `ring`, `reqwest`
  `rustls-no-provider` + proveedor `ring` instalado al arrancar,
  `tokio-rustls` sin features por defecto). CI verifica que `aws-lc-rs` no
  vuelva a entrar.
- Se elimina `chrono`: las marcas de tiempo son milisegundos Unix con
  utilidades propias en `kiitos-core` (`now_ms`, `rfc3339`, `date_ymd`) y el
  cron usa `croner` con `jiff`.

## Consecuencias

- `ring` está marcado como obsoleto en `rustls` por no tener algoritmos
  post-cuánticos; se revisará cuando `aws-lc-rs` compile sin herramientas
  extra en Windows.
