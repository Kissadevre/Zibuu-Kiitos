export const minecraftEs = {
  title: 'Minecraft', subtitle: 'Consolas RCON para tus servidores Paper', servers: 'Servidores', add: 'Añadir servidor', edit: 'Editar servidor', empty: 'Añade tu primer servidor para abrir la consola RCON.',
  name: 'Nombre del servidor', host: 'Host SSH', noHost: 'Sin host asociado', mode: 'Modo de conexión', ssh: 'Túnel SSH (recomendado)', direct: 'Conexión directa', sshHint: 'El túnel SSH mantiene RCON cerrado a la red. Selecciona el host que ejecuta el servidor.', directHint: 'Conecta a la dirección RCON desde este equipo. Usa una red de confianza, como tu VPN.',
  address: 'Dirección RCON', port: 'Puerto RCON', password: 'Contraseña RCON', stored: 'Contraseña guardada', keep: 'Deja el campo vacío para conservar la contraseña guardada.', folder: 'Carpeta del servidor', logPath: 'Ruta del log (opcional)', logSudo: 'Leer el log con sudo', logDefault: 'Si no indicas otra ruta, se usa logs/latest.log dentro de la carpeta del servidor.',
  open: 'Abrir consola', back: 'Ver servidores', deleteWarning: 'Se borrarán la configuración y el historial de este servidor. El servidor Paper seguirá funcionando.',
  console: 'Consola RCON', command: 'Comando RCON', commandHint: 'Escribe un comando, con o sin /', keyboard: '↑ / ↓ historial · Tab completa el primer comando sugerido', send: 'Enviar', clearHistory: 'Borrar historial', refreshCommands: 'Actualizar comandos', suggestions: 'Comandos sugeridos', commandsReady: '{count} comando disponible | {count} comandos disponibles',
  audit: 'Cada comando queda en el registro de acciones, solo por su nombre. El historial omite comandos que parecen llevar contraseñas o tokens.', welcome: 'Envía un comando para ver su respuesta. El chat y los eventos aparecen en latest.log.',
  players: 'Jugadores', noPlayers: 'No hay jugadores conectados.', performance: 'Rendimiento', tps: 'TPS', minute: '{count} min', mspt: 'MSPT', polling: 'Se actualiza cada 10 s mientras esta consola está visible.', refreshStatus: 'Actualizar estado', noStatus: 'Sin datos de rendimiento', healthy: 'Normal', degraded: 'Degradado', low: 'Bajo',
  log: 'latest.log en vivo', noLog: 'Para seguir latest.log por SSH, asocia un host y configura la carpeta del servidor o la ruta del log.', logHint: 'RCON devuelve respuestas de comandos; este panel muestra el chat y los eventos por SSH.', editConnection: 'Editar conexión', closeConsole: 'Cerrar consola',
};
export const minecraftErrorsEs = {
  rcon_auth: 'La contraseña RCON es incorrecta. Edita el servidor para actualizarla.',
  rcon_password_required: 'Configura una contraseña RCON en este servidor antes de conectar.',
  rcon_timeout: 'RCON no respondió a tiempo. Revisa enable-rcon=true en server.properties, la dirección y el puerto.',
  rcon_io: 'No se pudo conectar con RCON. Revisa enable-rcon=true en server.properties, la dirección y el puerto.',
  rcon_protocol: 'La respuesta RCON no es válida. Comprueba la configuración y la versión del servidor.',
  rcon_too_long: 'El comando o la respuesta supera el límite RCON. Prueba un comando más corto.',
};
