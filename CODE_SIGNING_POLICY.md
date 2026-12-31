# Code signing policy

[English](#english) · [Español](#español)

## English

Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by
[SignPath Foundation](https://signpath.org).

**Status:** the application to SignPath Foundation is in preparation. Releases up to and including 0.2.0 are not
signed.

### Team roles

Retro-Stripe is maintained by one person, who holds every role:

- Committers and reviewers: [Ulises Ruz Puga (@bp-brainiak)](https://github.com/bp-brainiak)
- Approvers: [Ulises Ruz Puga (@bp-brainiak)](https://github.com/bp-brainiak)

Changes proposed by anyone else are reviewed by a committer before they are merged. Every signing request is approved
by hand by an approver.

### What is signed

Only `retro-stripe.exe` and the installer that contains it. [GitHub Actions](.github/workflows/windows.yml) builds both
from the source code in this repository, on machines hosted by GitHub, from a tag that matches the program's version.

### Privacy policy

This program will not transfer any information to other networked systems unless specifically requested by the user or
the person installing or operating it.

Retro-Stripe has no telemetry and no automatic updates, and does not connect to any network by itself. It opens the
programs, documents and web addresses the user adds, and those have their own privacy policies. Its settings stay on the
computer, in `%APPDATA%\retro-stripe\config.json`.

### Changes to the system and removal

The installer adds the program and a Start menu shortcut for the current user, without administrator rights. Starting
with Windows is off unless the user turns it on. To uninstall, use Windows Settings → Apps → Retro-Stripe. The settings
file is kept; delete the folder `%APPDATA%\retro-stripe` to remove it too.

### Reporting a problem

If a signed file looks wrong or misused, open an [issue](https://github.com/bp-brainiak/retro-stripe/issues).

## Español

Firma de código gratuita proporcionada por [SignPath.io](https://about.signpath.io), con certificado de
[SignPath Foundation](https://signpath.org).

**Estado:** la solicitud a SignPath Foundation está en preparación. Las versiones hasta la 0.2.0 inclusive no están
firmadas.

### Responsables

Retro-Stripe lo mantiene una sola persona, que ocupa todas las funciones:

- Autoría y revisión: [Ulises Ruz Puga (@bp-brainiak)](https://github.com/bp-brainiak)
- Aprobación de firmas: [Ulises Ruz Puga (@bp-brainiak)](https://github.com/bp-brainiak)

Los cambios que propongan otras personas se revisan antes de incorporarse. Cada solicitud de firma se aprueba a mano.

### Qué se firma

Solo `retro-stripe.exe` y el instalador que lo contiene. [GitHub Actions](.github/workflows/windows.yml) compila ambos a
partir del código de este repositorio, en máquinas de GitHub, desde un tag que coincide con la versión del programa.

### Privacidad

Este programa no transfiere ninguna información a otros sistemas en red, salvo que lo solicite expresamente el usuario o
la persona que lo instala o lo utiliza.

Retro-Stripe no tiene telemetría ni actualizaciones automáticas, y no se conecta a ninguna red por sí mismo. Abre los
programas, documentos y direcciones web que agrega el usuario, que tienen sus propias políticas de privacidad. Su
configuración se queda en el equipo, en `%APPDATA%\retro-stripe\config.json`.

### Cambios en el sistema y desinstalación

El instalador agrega el programa y un acceso directo en el menú Inicio para el usuario actual, sin permisos de
administrador. El inicio con Windows está desactivado salvo que el usuario lo active. Para desinstalarlo, usa
Configuración de Windows → Aplicaciones → Retro-Stripe. La configuración se conserva; para borrarla, elimina la carpeta
`%APPDATA%\retro-stripe`.

### Avisar de un problema

Si un archivo firmado parece incorrecto o se está usando mal, abre una
[incidencia](https://github.com/bp-brainiak/retro-stripe/issues).
