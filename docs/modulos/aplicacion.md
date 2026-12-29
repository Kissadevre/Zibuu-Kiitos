# Módulo: Aplicación

Comportamiento general: bóveda, ventana, bandeja, ajustes, idioma y
actualizaciones.

## Primer arranque

1. Idioma y creación de la contraseña maestra (con aviso de que no se puede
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
  "Salir" desde el menú de la bandeja o de la app cierra todo; pide confirmación
  solo si hay cambios sin guardar en el editor.
- Al pasar el ratón por el icono de la bandeja se ve cuántos monitores están
  arriba.
- Iniciar con el sistema: opción desactivada por defecto.

## Navegación

Columna de módulos: Hosts, Llaves, SFTP, Docker, Sistema, Minecraft, Escritorios,
Monitoreo, Zabbix, Automatizaciones y Ajustes. Paleta de comandos global (buscar hosts, acciones y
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

## Sesión y espacios guardados

Kiitos recuerda las pestañas abiertas. Al volver a abrirlo y desbloquear la
bóveda pregunta **Restaurar** o **Empezar de cero**, con el número de pestañas y
servidores. Si solo estaba abierta la pantalla de Hosts, no pregunta.

- **Vuelven:** módulos, detalles de hosts, terminales con sus divisiones (también
  las de contenedores), archivos del editor, escritorios y mosaicos, en su orden.
- **No vuelven:** el contenido de las terminales, los programas que corrían en
  ellas, el broadcast ni los cambios sin guardar del editor.
- **Conexiones:** cada pestaña conecta o carga al entrar en ella, no todas de
  golpe.
- **Lo que falta:** se omiten los hosts, escritorios y mosaicos borrados y los
  módulos desactivados, y un aviso dice cuántas pestañas no volvieron.
- **Guardado:** se escribe poco después de cada cambio, así que también sirve tras
  un cierre inesperado. Mientras la pregunta no se responde, la sesión anterior
  no se toca. Bloquear la bóveda no cierra las pestañas y, una vez
  respondida, no se vuelve a preguntar hasta el siguiente arranque.

**Espacios guardados:** la disposición actual se guarda con un nombre
(«Producción») y se abre desde la paleta de comandos o la barra lateral. Abrir
uno añade sus pestañas y no cierra las que haya. Se pueden renombrar, actualizar
con las pestañas actuales y borrar.

**Datos:** solo identificadores, rutas, nombres de contenedores y disposición;
nunca comandos, salida ni secretos. La última sesión se queda en el equipo; los
espacios guardados entran en el [respaldo](respaldo.md). Comandos `session_last`,
`session_save`, `workspace_list`, `workspace_save` y `workspace_delete`.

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
- Interfaz en **español** e **inglés**, elegible en los ajustes y en el primer
  arranque. Cómo añadir otro: [Idiomas](../IDIOMAS.md).

## Actualizaciones

- `tauri-plugin-updater` con releases de GitHub firmadas.
- Canales **estable** (por defecto) y **beta**, elegibles en Ajustes.
- Comprobación al iniciar, y a mano desde Ajustes; el usuario decide cuándo instalar.
- Detalle en [RELEASES](../RELEASES.md).

## Diagnóstico

- Versión completa visible en "Acerca de" (`26W53L-MAIN-1.3.2-abc1234`).
- "Acerca de" indica que Kiitos es un producto de Zibuu Studios y enlaza a
  [zibuu.net](https://zibuu.net/).
- "Copiar diagnóstico" copia los datos del equipo y el final del log de hoy;
  "Guardar diagnóstico…" guarda en un archivo los logs de los últimos 3 días
  (hasta 10 MB).
- Ajustes → General → Debug: registra más detalle, sin reiniciar. Para informar
  de un fallo: activarlo, guardar los ajustes, repetir lo que falla y copiar o
  guardar el diagnóstico. Qué se registra: [Seguridad](../SEGURIDAD.md#logs-y-diagnóstico).
  La variable `KIITOS_LOG` tiene prioridad sobre este ajuste.
