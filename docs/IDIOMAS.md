# Idiomas

Kiitos está en español (referencia) e inglés. Los textos van incluidos en la
app; no se cargan archivos externos.

## Archivos

```text
app/src/locales/
  index.ts     textos en español: definen las claves y los tipos
  es/  app.json  hosts.json  docker.json  errors.json  native.json …
  en/  (los mismos archivos)
```

- Un JSON por módulo. El nombre del archivo es el primer tramo de la clave:
  `t('hosts.new')` está en `hosts.json`.
- `native.json` tiene los textos que escribe Rust: bandeja, menú de macOS,
  notificaciones, resultados de los monitores e informes de importar. Es plano y
  lo lee el paquete `kiitos-i18n` al compilar: `t!("tray.quit")`.
- `{nombre}` es un parámetro. ` | ` separa el singular del plural.

## Añadir un idioma

1. Copia `es/` con el código del idioma (por ejemplo, `fr/`) y traduce los
   valores. En `app.json`, `language` es su nombre propio («Français»).
2. Añade su `native.json` a `LANGUAGES` en `crates/kiitos-i18n/src/lib.rs`.
3. Ejecuta `pnpm -C app test --run` y `cargo test -p kiitos-i18n`: comprueban que
   tiene las mismas claves, parámetros y formas de plural.

Ajustes y el primer arranque lo muestran solos.

## Qué idioma se usa

- **Automático:** el del sistema; si no está disponible, inglés. Es el valor de
  las instalaciones nuevas. Las que ya existían siguen en español.
- **Uno concreto:** cambia al momento, también la bandeja, sin reiniciar.
- Un texto que falte se muestra en español, nunca su clave.

No se traducen los datos de fuera (salida de comandos, logs, nombres, problemas
de Zabbix), el detalle técnico de los errores ni los eventos ya guardados, que
conservan el idioma en que se escribieron.
