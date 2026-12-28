# Módulo: Zabbix

Consulta de uno o varios servidores Zabbix desde Kiitos. Hito 0.5.

## Versiones soportadas

Zabbix **7.0 LTS en adelante** (7.0, 7.2, 7.4 y siguientes). En CI se prueba
contra 7.0 y la última versión estable con Docker.

## Conexión

- Endpoint: `POST <url>/api_jsonrpc.php`, `Content-Type: application/json-rpc`.
- Autenticación con **token de API** en la cabecera
  `Authorization: Bearer <token>`. No se usa el parámetro `auth` del cuerpo,
  obsoleto.
- `apiinfo.version` (sin autenticación) valida la URL y detecta la versión al
  guardar el servidor.
- El token se crea en Zabbix (Usuarios → Tokens de API) y se guarda en la
  bóveda. Se recomienda un usuario con permisos de lectura y, si se quiere
  reconocer o cerrar problemas, permiso de escritura sobre esos hosts y un rol
  que lo permita.
- Verificación TLS configurable (para instalaciones con certificado propio).
- Si un proxy o firewall bloquea `api_jsonrpc.php` (por ejemplo un
  `location = /api_jsonrpc.php { return 403; }` en nginx para no exponer la
  API a Internet), Kiitos muestra «El servidor web bloqueó la API» con el
  código HTTP (`zabbix_status`). Una URL que responde HTML sin ser la API da
  `zabbix_decode`. En esos casos se puede usar la dirección interna de Zabbix
  (por ejemplo por VPN) en lugar de la pública.

## Funciones

- **Problemas** activos de todos los servidores en una sola vista, filtrables
  por severidad, servidor, grupo o host. Actualización periódica
  (por defecto cada 30 s) y notificación nativa al aparecer uno nuevo
  (configurable por severidad mínima).
- **Reconocer y cerrar** problemas (`event.acknowledge`), uno a uno o varios a
  la vez:
  - Se marcan con casillas; la de la cabecera marca los visibles con el filtro
    actual y Mayús + clic marca un rango. Un mensaje opcional vale para todos.
  - Zabbix solo deja cerrar un problema si su trigger tiene «Permitir cierre
    manual» (`manual_close`) y el usuario del token puede hacerlo. Kiitos avisa
    antes de cuántos no se pueden cerrar y ofrece reconocerlos.
  - Zabbix rechaza la petición completa si un solo problema no es válido. Kiitos
    la divide hasta aislarlo, así que los demás se procesan, y muestra el motivo
    de cada rechazo. Un servidor que falla no detiene a los otros.
  - Zabbix cierra en segundo plano: el problema puede tardar unos segundos en
    desaparecer.
- **Hosts** de Zabbix con su estado y grupos.
- **Vinculación** con hosts de Kiitos: automática por IP o nombre, con
  corrección manual. El detalle del host en Kiitos muestra sus problemas y
  métricas de Zabbix.
- **Métricas**: ítems de un host, último valor y gráfica histórica (ECharts).
  Rangos cortos con `history.get`, largos con `trend.get`.

## Métodos de la API usados

`apiinfo.version`, `host.get`, `hostgroup.get`, `problem.get`, `event.get`,
`trigger.get`, `item.get`, `history.get`, `trend.get`, `event.acknowledge`.

## Reglas

- Kiitos no guarda datos de Zabbix: consulta y cachea en memoria.
- Los errores de permisos de Zabbix se muestran tal cual, sin ocultarlos.
- Un servidor caído o con token inválido no bloquea a los demás.

## Fuera de alcance

Crear o editar hosts, ítems, triggers o plantillas en Zabbix; dashboards de
Zabbix; mapas.
