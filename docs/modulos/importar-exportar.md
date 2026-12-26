# Módulo: Importar y exportar

Mover la configuración entre equipos o respaldarla. Nunca incluye secretos. Hito
0.1 (hosts y grupos); cada módulo posterior añade su sección.

## Exportar

- Formato JSON con versión de esquema:

```json
{
  "format": "kiitos-export",
  "schema": 1,
  "exported_at": "2026-12-21T12:00:00Z",
  "app_version": "26W52A-MAIN-0.1.0",
  "sections": {
    "groups": [],
    "hosts": [],
    "identities": [],
    "port_forwards": [],
    "tags": [],
    "monitors": [],
    "snippets": [],
    "automations": [],
    "zabbix_servers": [],
    "desktops": [],
    "mosaics": [],
    "minecraft_servers": []
  }
}
```

- Al exportar se **eligen las secciones**. Las referencias entre secciones
  (host → grupo, host → jump host) se resuelven por id interno del archivo.
- **Escritorios** incluye sus mosaicos. De Minecraft no se exporta el historial
  de comandos.
- Lo que depende de un host (túneles, monitores, automatizaciones, escritorios y
  servidores de Minecraft por SSH) necesita ese host en el destino: o se exporta
  también «Hosts», o ya existe allí. Si falta, la importación lo avisa.
- **Nunca** se exportan contraseñas, llaves privadas, passphrases, tokens de
  Zabbix ni secretos de canales de alerta. Una llave se exporta solo como
  referencia (nombre y fingerprint), para volver a enlazarla si ya existe en el
  equipo de destino.

## Importar

- **Kiitos JSON**: vista previa con lo que se creará, actualizará u omitirá;
  conflictos por nombre + dirección (omitir, reemplazar o duplicar). Un
  escritorio o servidor de Minecraft con el mismo nombre y otro destino se crea
  aparte: un archivo nunca redirige una contraseña guardada a otra dirección.
- **`~/.ssh/config`**: `Host`, `HostName`, `Port`, `User`, `ProxyJump`,
  `IdentityFile`, `ForwardAgent`, `LocalForward`, `RemoteForward`,
  `DynamicForward`. Los patrones con comodines se ignoran (se avisa). Si hay
  `IdentityFile`, se ofrece importar esa llave a la bóveda (pidiendo la
  passphrase si tiene).
- **CSV** con plantilla descargable: `name,address,port,username,group,tags`
  (tags separados por `;`; grupos anidados con `/`).
- Tras importar, los secretos faltantes se marcan en los hosts ("requiere
  contraseña" o "requiere llave").

## Fuera de alcance

Importar desde Termius, PuTTY o MobaXterm; exportar a `~/.ssh/config` (posible
después).
