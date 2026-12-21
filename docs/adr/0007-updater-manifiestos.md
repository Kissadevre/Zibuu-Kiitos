# ADR 0007: Manifiestos del updater en una release fija

- Estado: Aceptado
- Fecha: 2026-12-21

## Decisión

- El workflow `release` publica la release del tag con los instaladores, sus
  firmas y el `latest.json` que genera `tauri-action`.
- Después copia ese `latest.json` como `beta.json` (betas) o como
  `stable.json` y `beta.json` (estables) en la release fija `updater` del
  repositorio, que no es un tag de versión.
- La app consulta
  `https://github.com/Kissadevre/Zibuu-Kiitos/releases/download/updater/<canal>.json`
  según el canal elegido en Ajustes.

## Alternativa descartada

GitHub Pages: requiere una rama o un workflow de Pages adicional sin ventaja
para dos archivos pequeños.

## Consecuencias

- La release `updater` no se debe borrar.
- Los usuarios del canal beta también reciben las estables.
- La llave privada del updater vive como secret `TAURI_SIGNING_PRIVATE_KEY` en
  GitHub y en un respaldo offline del responsable.
