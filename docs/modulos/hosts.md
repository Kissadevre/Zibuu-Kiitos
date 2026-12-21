# Módulo: Hosts

Lista de servidores con su forma de conexión. Es la base de los demás módulos:
terminal, SFTP, monitoreo, Zabbix y automatizaciones apuntan a hosts.

## Funciones (0.1)

- Crear, editar, duplicar y borrar hosts.
- **Grupos** jerárquicos con color y valores por defecto (puerto, usuario,
  identidad) que heredan sus hosts y subgrupos.
- **Tags** libres para filtrar y como destino de automatizaciones y monitores.
- **Identidades**: usuario + método de autenticación reutilizable entre hosts.
- Autenticación: contraseña, llave de la bóveda, agente SSH del sistema,
  identidad o preguntar al conectar.
- **Jump host** (ProxyJump), encadenable.
- Opciones por host: keepalive, variables de entorno, comando al iniciar,
  perfil de terminal, agent forwarding, color, notas, favorito.
- Búsqueda difusa por nombre, dirección, tag o grupo; vista de lista y árbol.
- Arrastrar y soltar hosts entre grupos.
- Acciones rápidas: abrir terminal, abrir SFTP, copiar dirección, ver monitores.

## Reglas

- La dirección acepta IPv4, IPv6 o nombre DNS.
- Un jump host no puede formar ciclos.
- Borrar un grupo pregunta si mover sus hosts al grupo padre o borrarlos.
- Borrar un host que usan monitores o automatizaciones muestra la lista
  afectada antes de confirmar.

## Interfaz

Barra lateral con grupos y filtros; lista central de hosts; panel de detalle a
la derecha. Atajo global para buscar y conectar (paleta de comandos).
