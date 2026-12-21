# Módulo: Llaves SSH

Bóveda de llaves SSH y uso del agente SSH del sistema. Hito 0.2.

## Funciones

- **Generar** llaves: Ed25519 (por defecto), RSA 3072/4096 y ECDSA P-256/P-384,
  con comentario y passphrase opcional.
- **Importar** desde archivo o pegando el texto: OpenSSH (`-----BEGIN OPENSSH
  PRIVATE KEY-----`), PEM (PKCS#1/PKCS#8) y PuTTY (`.ppk`, a confirmar el
  soporte de la librería). Si la llave tiene passphrase, se pide al importar.
- **Exportar** la llave privada a archivo (OpenSSH, con passphrase opcional),
  previa confirmación y contraseña maestra.
- Ver y copiar la llave pública y el fingerprint SHA-256.
- **Desplegar** la llave pública en un host (equivalente a `ssh-copy-id`):
  añade la línea a `~/.ssh/authorized_keys` sin duplicarla y con permisos
  correctos.
- Ver qué hosts e identidades usan cada llave.
- **Agente SSH del sistema**: listar sus llaves y usarlas para autenticarse
  (OpenSSH agent en Linux/macOS por `SSH_AUTH_SOCK`; OpenSSH agent y Pageant en
  Windows). Funciona con gestores que exponen un agente (1Password, Bitwarden,
  KeePassXC).

## Reglas

- La llave privada se guarda cifrada en la bóveda; nunca se escribe en disco
  sin cifrar salvo en una exportación explícita.
- La passphrase original de una llave importada puede guardarse en la bóveda o
  quitarse (la bóveda ya la protege).
- RSA menor de 2048 bits se puede importar pero no generar, y se marca como
  débil.

## Fuera de alcance

Llaves FIDO2 (`-sk`), certificados SSH (CA), Kiitos como agente para otras
aplicaciones.
