# Versionado y releases

Decisión en [ADR 0004](adr/0004-versionado.md).

## Formato de versión

```
26W52A-MAIN-0.1.0-abc1234
│ │  │ │    │     └─ commit (7 caracteres)
│ │  │ │    └─────── SemVer (con -beta.N en las betas)
│ │  │ └──────────── rama de la compilación, en mayúsculas (MAIN o DEVELOPMENT)
│ │  └────────────── letra de release dentro de la semana: A…Z, AA, AB…
│ └───────────────── semana ISO 8601 (empieza en lunes)
└─────────────────── dos últimos dígitos del año ISO de esa semana
```

- El año es el de la semana ISO: el 1-ene-2027 todavía es `26W53`.
- La **letra** la consume cada release publicada, beta o estable. En una
  semana nueva se vuelve a `A`.
- El archivo `VERSION` de la raíz guarda la parte que se decide al preparar la
  release, por ejemplo `26W52A-0.1.0`. La rama y el commit no van ahí (el hash
  cambiaría al guardar el archivo): los agrega `build.rs` al compilar, leyendo
  `.git` o las variables de CI.
- Primera release: `26W52A-MAIN-0.1.0` si sale en la semana 52 de 2026; si
  sale después, toma la semana real (`27W02A-MAIN-0.1.0`, por ejemplo).

### SemVer y los instaladores

El instalador y el updater solo aceptan SemVer puro. Por eso:

| Dónde | Valor |
|---|---|
| `Cargo.toml` (workspace) y `tauri.conf.json` | `0.2.0-beta.1` |
| `VERSION`, etiqueta de Git y nombre de la release | `26W52B-0.2.0-beta.1` |
| "Acerca de", diagnóstico, logs | `26W52B-DEVELOPMENT-0.2.0-beta.1-abc1234` |

Un test de CI verifica que la parte SemVer de `VERSION` coincide con
`Cargo.toml` y `tauri.conf.json`.

### Cómo sube la SemVer

Según los commits desde la última release (Conventional Commits):

- Antes de 1.0: `feat` o cambio incompatible → minor; lo demás → patch.
- Desde 1.0: cambio incompatible (`!` o `BREAKING CHANGE`) → major; `feat` →
  minor; lo demás → patch.
- Las betas usan la siguiente versión con `-beta.N`; más cambios antes de
  promover suben `N`. Al promover, la estable quita el sufijo y toma una letra
  nueva.

Un script de release (`xtask release`) calcula la siguiente versión, actualiza
`VERSION`, `Cargo.toml`, `tauri.conf.json` y el changelog, y crea el commit
`chore(release): <versión>`.

## Ramas y canales

| Canal | Rama | Ejemplo | Release de GitHub |
|---|---|---|---|
| Beta | `development` | `26W52B-DEVELOPMENT-0.2.0-beta.1-abc1234` | pre-release |
| Estable | `main` | `26W53A-MAIN-0.2.0-def5678` | release |

Flujo:

1. Trabajo en `development` (commits Conventional Commits en inglés).
2. **Beta**: commit de release en `development`, etiqueta y CI compila los tres
   sistemas y publica la pre-release.
3. **Estable** (solo con el visto bueno del responsable): PR
   `development` → `main` con merge commit (nunca squash ni rebase), commit de
   release, etiqueta y CI publica la release. Después, su
   [changelog en Zibuu](#changelog-en-zibuu).
4. Los cambios que no tocan la app (docs, CI, scripts) no generan versión; van
   en `## Sin versión (<fecha>)` del changelog y se integran en la siguiente
   sección versionada.
5. Una etiqueta publicada nunca se mueve ni se borra.

## Artefactos

| Sistema | Instalador | Paquete para el updater |
|---|---|---|
| Windows | `Kiitos_<semver>_x64-setup.exe` (NSIS) | el mismo `.exe` + `.sig` |
| macOS | `Kiitos_<semver>_universal.dmg` | `Kiitos.app.tar.gz` + `.sig` |
| Linux | `kiitos_<semver>_amd64.deb`, `Kiitos_<semver>_amd64.AppImage` | AppImage + `.sig` |

MSI no se publica: no admite pre-releases como `-beta.1`.

## Actualizaciones automáticas

- `tauri-plugin-updater`; cada artefacto va firmado con la **llave del
  updater** (par de llaves propio de Tauri, distinto de la firma de código).
  La llave privada vive solo como secret de GitHub Actions y en un respaldo
  offline: si se pierde, las instalaciones existentes no aceptan más
  actualizaciones.
- Dos manifiestos, `stable.json` y `beta.json`, que CI actualiza en cada
  release. Dónde se publican (asset de una release fija o GitHub Pages) se
  decide en el spike de la fase 0.
- Los usuarios de beta reciben también las estables cuando son más nuevas.

## Changelog

`docs/CHANGELOG.md`, en español, con una sección por versión:
`## 26W52A-0.1.0 (2026-12-21)`. Las notas de la release de GitHub, en inglés,
se generan a partir de esa sección.

### Changelog en Zibuu

Cada release **estable** lleva también su entrada en las versiones de
[Kiitos en Zibuu](https://zibuu.net/es/projects/kiitos), con lo que cambió desde
la estable anterior. Las betas no llevan entrada. Una estable no está terminada
hasta que se publica.

1. Con la release de GitHub ya publicada, crear la versión `x.y.z` en el panel de
   Zibuu, canal Estable, sin publicar.
2. Escribir el título y las notas en español e inglés, a partir de la sección de
   esa versión en `docs/CHANGELOG.md` y en lenguaje para usuarios.
3. Enlazar los instaladores de esa etiqueta de GitHub y comprobar que descargan:
   la biblioteca de Zibuu no admite `.exe`, `.dmg`, `.deb` ni AppImage.
4. Publicarla con los dos idiomas listos. Puede enviar un aviso a Discord.
