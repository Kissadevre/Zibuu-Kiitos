# ADR 0002: Monitoreo y automatizaciones solo con la app abierta

- Estado: Aceptado
- Fecha: 2026-12-21. Ratificado el 2026-12-29: se valoró un servicio opcional para
  seguir con el monitoreo y Zabbix al cerrar la app, y se descartó.

## Contexto

Un monitor de disponibilidad suele correr 24/7 en un servidor (Uptime Kuma,
Zabbix). Kiitos es una app de escritorio; un daemon aparte añadiría
instalación, actualización, API y autenticación propias.

## Decisión

No hay daemon ni servicio en segundo plano. Los checks y las automatizaciones
programadas corren dentro de la app mientras está abierta, incluida la bandeja
del sistema.

## Consecuencias

- El historial tiene huecos cuando la app está cerrada o el equipo suspendido.
  Se registran los periodos observados (`app_session`) y los huecos se
  muestran como "sin datos", nunca como caídas. El uptime se calcula sobre el
  tiempo observado.
- Las automatizaciones programadas que no se ejecutaron siguen una política
  por automatización: omitir (por defecto) o ejecutar una vez al abrir.
- Las alertas solo salen con la app abierta; Kiitos complementa a Zabbix, no
  lo reemplaza.
