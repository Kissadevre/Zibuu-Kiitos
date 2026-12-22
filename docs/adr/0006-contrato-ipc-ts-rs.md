# ADR 0006: Contrato IPC con tipos generados por ts-rs

- Estado: Aceptado
- Fecha: 2026-12-21

## Contexto

La interfaz en Vue debe usar los mismos tipos que el backend en Rust sin
escribirlos dos veces. Se evaluaron `specta` + `tauri-specta` y `ts-rs`.

## Decisión

- Los tipos que cruzan el IPC derivan `ts_rs::TS` y se exportan a
  `app/src/bindings/` con `scripts/gen-bindings.sh` (que también genera
  `index.ts`). Los enteros de 64 bits se exportan como `number`
  (`TS_RS_LARGE_INT`).
- `app/src/api/index.ts` es el contrato escrito a mano: una función tipada
  por command y por evento, con la documentación de cada uno. La interfaz
  nunca llama a `invoke` directamente.
- CI regenera los bindings y falla si hay diferencias.

## Por qué no tauri-specta

Seguía en versión candidata y obliga a anotar cada command con macros
propias. `ts-rs` es estable, no toca los commands y basta para tipos de
datos; las firmas de los commands se documentan en el contrato.

## Consecuencias

- Agregar un command implica actualizar el contrato a mano (revisado en cada
  handoff de frontend).
- Los nombres de argumentos se escriben en camelCase en TypeScript; Tauri los
  convierte a los parámetros snake_case de Rust.
