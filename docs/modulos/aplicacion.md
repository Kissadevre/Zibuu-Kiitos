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
ajustes). Atajos de teclado configurables.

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
- Botón "Copiar diagnóstico" para abrir issues.
- Reportes de errores opt-in (servicio pendiente).
