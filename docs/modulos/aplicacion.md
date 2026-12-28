# Módulo: Aplicación

Comportamiento general: bóveda, ventana, bandeja, ajustes, idioma y
actualizaciones. Hito 0.1.

## Primer arranque

1. Bienvenida y creación de la contraseña maestra (con aviso de que no se puede
   recuperar).
2. Ofrecer importar `~/.ssh/config` y `known_hosts`.
3. Elegir tema y si se usa la bandeja.

## Bóveda

Desbloqueo al abrir, "recordar en este equipo" opcional, auto-bloqueo a los 15
minutos y bloqueo manual ([seguridad](../SEGURIDAD.md#bóveda)).

## Ventana y bandeja

- Una sola instancia (`single-instance`): abrir Kiitos otra vez enfoca la
  ventana existente.
- Se recuerdan tamaño y posición.
- **Bandeja del sistema** (configurable, activada por defecto): cerrar la
  ventana la oculta y el monitoreo, las automatizaciones y las sesiones siguen.
  "Salir" desde el menú de la bandeja o de la app cierra todo, avisando si hay
  sesiones o transferencias activas.
- Icono de bandeja con el estado del monitoreo.
- Iniciar con el sistema: opción desactivada por defecto.

## Navegación

Barra lateral: Hosts, Terminal, SFTP, Llaves, Monitoreo, Zabbix,
Automatizaciones, Ajustes. Paleta de comandos global (buscar hosts, acciones y
ajustes).

Atajos de teclado:

| Acción | macOS | Linux y Windows |
|---|---|---|
| Buscar | `⌘ K` | `Ctrl K` |
| Cerrar la pestaña activa | `⌘ W` | `Ctrl W` o `Ctrl Mayús W` |
| Guardar en el editor | `⌘ S` | `Ctrl S` |

En Linux y Windows, dentro de una terminal o un escritorio remoto `Ctrl W` llega
al servidor (en la consola borra una palabra); ahí se usa `Ctrl Mayús W`. Cerrar
un archivo con cambios sin guardar pide confirmación.

## Módulos activos

En **Ajustes → Módulos** se apagan los que no se usan: Llaves, SFTP, Docker,
Sistema, Minecraft, Escritorios, Monitoreo, Zabbix y Automatizaciones. Hosts,
Ajustes, Túneles, Identidades, Hosts conocidos e Importar y exportar están
siempre.

Un módulo desactivado:

- Desaparece de la columna de módulos, la búsqueda, la barra de estado y el
  detalle del host, y se cierran sus pestañas. Su pantalla no se carga en
  memoria.
- Deja de trabajar en segundo plano:
  - **Monitoreo:** no comprueba ni avisa, y ese tiempo no cuenta como observado
    en la disponibilidad.
  - **Zabbix:** no consulta los servidores y olvida el token que tenía en
    memoria (sigue en la bóveda).
  - **Automatizaciones:** no lanza nada programado. Al reactivarlo, la programación sigue desde ese momento: lo que
    tocaba mientras estuvo apagado ni se ejecuta tarde ni se marca como perdido.
- No se puede desactivar mientras tenga trabajo en curso: transferencias SFTP,
  una actualización de Docker Compose o una automatización en ejecución.
- **Conserva sus datos.** Al activarlo, todo sigue como estaba. No reduce el
  tamaño de la instalación ni el de la base de datos.

Se guarda como `disabled_modules` en los ajustes, así que un módulo nuevo llega
activado. Un respaldo restaurado trae los módulos que tenía el equipo de origen.

## Apariencia e idioma

- Tema claro u oscuro según el SO, con selector manual (PrimeVue Aura).
- Temas de terminal independientes del tema de la app.
- Interfaz en **español**; todos los textos pasan por vue-i18n para añadir
  inglés y otros idiomas más adelante.

## Actualizaciones

- `tauri-plugin-updater` con releases de GitHub firmadas.
- Canales **estable** (por defecto) y **beta**, elegibles en Ajustes.
- Comprobación al iniciar y cada 6 horas; el usuario decide cuándo instalar.
- Detalle en [RELEASES](../RELEASES.md).

## Diagnóstico

- Versión completa visible en "Acerca de" (`26W52A-MAIN-0.1.0-abc1234`).
- "Acerca de" indica que Kiitos es un producto de Zibuu Studios y enlaza a
  [zibuu.net](https://zibuu.net/).
- Botón "Copiar diagnóstico" para abrir issues.
- Reportes de errores opt-in (servicio pendiente).
