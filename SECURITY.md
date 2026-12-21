# Security Policy

Kiitos stores SSH keys, passwords and API tokens for many servers, so security
reports are taken seriously.

## Reporting a vulnerability

Please **do not** report security issues in public. Send an email to
**hola@zibuu.net** with:

- a description of the issue and its impact;
- steps to reproduce it, or a proof of concept;
- the affected version (shown in *About*, for example
  `26W52A-MAIN-0.1.0-abc1234`) and your operating system.

You can write in English or Spanish. We will acknowledge your report as soon
as possible, keep you informed while we work on a fix, and credit you in the
release notes if you wish.

## Supported versions

Kiitos is in early development. Only the latest release of each channel
(stable and beta) receives security fixes.

## Scope

In scope: the Kiitos application, its vault encryption, the handling of
secrets between the Rust backend and the interface, SSH host key
verification, the update mechanism and the release artifacts.

Out of scope: vulnerabilities in the servers you connect to, and attacks that
require malware already running with your privileges while the vault is
unlocked (see `docs/SEGURIDAD.md`).
