# Kiitos

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/marca/kiitos-banner-es-oscuro.png">
  <img src="docs/marca/kiitos-banner-es-claro.png" alt="Kiitos: todos tus servidores, en un solo lugar" width="800">
</picture>

[English](README.md)

Kiitos es una aplicación de escritorio multiplataforma para administrar
servidores. Reúne en un solo lugar las herramientas diarias de un
administrador de sistemas:

- **Terminal SSH** con pestañas, paneles divididos, entrada a varios hosts a la
  vez, port forwarding, jump hosts y terminal local.
- **Bóveda de llaves SSH**: genera, importa y exporta llaves Ed25519, RSA y
  ECDSA, despliega llaves públicas y usa el agente SSH del sistema.
- **Transferencias SFTP** entre tu equipo y un host, o entre dos hosts.
- **Automatizaciones**: pasos reutilizables y scripts de shell en uno o varios
  hosts, a demanda o programados.
- **Checks de disponibilidad**: ping, TCP, HTTP(S), DNS, certificados TLS,
  comandos SSH, UDP/SNMP y bases de datos, con alertas.
- **Integración con Zabbix** (7.0 LTS en adelante): problemas, métricas y
  gráficas de uno o varios servidores Zabbix, con reconocimiento de problemas.

El monitoreo y las automatizaciones programadas funcionan mientras la app está
abierta (puede quedar en la bandeja del sistema). No hay servicio en segundo
plano ni cuenta en la nube.

## Estado

**En desarrollo** hacia la 1.0. El diseño y la [guía de uso](docs/USUARIO.md)
están en [`docs/`](docs/README.md).

## Plataformas

Windows 11, macOS 13 o superior y Ubuntu 24.04 o superior (`.deb` y AppImage).

## Tecnologías

[Tauri 2](https://tauri.app), Rust, Vue 3, TypeScript, PrimeVue y xterm.js.

## Seguridad

Reporta las vulnerabilidades de forma privada, como se indica en
[SECURITY.md](SECURITY.md).

## Licencia

A tu elección, bajo cualquiera de estas licencias:

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- Licencia MIT ([LICENSE-MIT](LICENSE-MIT))

Salvo que indiques lo contrario, toda contribución que envíes para incluirla en
el proyecto, según la definición de la licencia Apache-2.0, queda bajo esta
doble licencia, sin términos ni condiciones adicionales.
