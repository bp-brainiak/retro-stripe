# Retro-Stripe

[Español](#español) · [English](#english)

![Los temas de Retro-Stripe / Retro-Stripe's themes: Windows 3.11, Windows 95, Mac OS 9, Windows XP, Windows 11, modo oscuro / dark mode](docs/themes.png)

## Español

Retro-Stripe es un lanzador de programas para Windows con aire retro: una barra al estilo de la Control Strip de
Mac OS 9, pegada a un borde de la pantalla, cuyos grupos se abren como ventanas del Administrador de programas de
Windows 3.11.

Está escrito en Rust directamente sobre Win32 y GDI, sin frameworks de interfaz. Es un único ejecutable de menos
de 1 MB.

### Características

- Programas, documentos, carpetas y direcciones web, sueltos en la barra o reunidos en grupos.
- Arrastrar y soltar: agrega archivos desde el Explorador, reordena elementos y muévelos entre la barra y los grupos.
- Cinco temas: Clásico (Windows 3.11), Windows 95, Mac OS 9, Windows XP y Sistema, que usa los colores de tu
  Windows. Todos tienen modo oscuro.
- Iconos personalizables, en tamaño normal o pequeño.
- Interfaz en español o inglés, según el idioma de Windows o el que elijas en las opciones.
- Inicio opcional con la sesión de Windows.
- Compatible con varios monitores y distintas escalas de pantalla.

### Instalación

Requiere Windows 10 u 11 de 64 bits. Hay dos formas de instalarlo:

- **Instalador (`.msi`)**: se instala solo para tu usuario y no pide permisos de administrador.
- **Portable (`.zip`)**: descomprime `retro-stripe.exe` y ejecútalo.

Los archivos no están firmados, así que Windows puede mostrar un aviso de SmartScreen.

Para desinstalarlo, usa Configuración de Windows → Aplicaciones → Retro-Stripe. Si usas la versión portable, desactiva
antes **Iniciar con Windows** en las opciones, si lo activaste, y borra el archivo.

### Uso

| Acción | Resultado |
| --- | --- |
| Clic en un elemento de la barra | Abre el programa, o abre o cierra el grupo |
| Doble clic dentro de un grupo | Abre el programa |
| Clic derecho | Menú para agregar, editar o eliminar, y **Opciones...** |
| Soltar archivos en la barra o en un grupo | Los agrega |
| Clic en la pestaña del extremo | Contrae o expande la barra |
| Arrastrar la pestaña a lo largo de la barra | Cambia cuántos elementos se ven |
| Arrastrar la pestaña en vertical, o con Alt | Mueve la barra a otra altura, lado o monitor |

La configuración se guarda en `%APPDATA%\retro-stripe\config.json`. Desinstalar el programa no la borra.

### Compilación

Necesitas Rust 1.88 o posterior con las herramientas de MSVC y el SDK de Windows. Para crear el instalador, también
[WiX](https://wixtoolset.org/) 5 o posterior.

```sh
cargo build --release   # target/release/retro-stripe.exe
cargo test
make installer          # MSI y ZIP en dist/
make                    # lista los demás objetivos
```

GitHub Actions compila y prueba cada cambio. Al subir un tag `vX.Y.Z` que coincida con la versión de `Cargo.toml`,
publica una Release.

### Política de firma de código (Code signing policy)

Firma de código gratuita proporcionada por [SignPath.io](https://about.signpath.io), con certificado de
[SignPath Foundation](https://signpath.org). La solicitud está en preparación y las versiones actuales aún no están
firmadas. Los responsables y la privacidad se detallan en la [política completa](CODE_SIGNING_POLICY.md#español).

Este programa no transfiere ninguna información a otros sistemas en red, salvo que lo solicite expresamente el usuario o
la persona que lo instala o lo utiliza.

### Licencia

(c) 2026 Ulises Ruz Puga

Retro-Stripe es software libre bajo la [Licencia Pública General de GNU, versión 3](LICENSE) (GPL-3.0). Se distribuye sin
ninguna garantía.

## English

Retro-Stripe is a program launcher for Windows with a retro feel: a bar in the style of the Mac OS 9 Control Strip, stuck
to a screen edge, whose groups open as Windows 3.11 Program Manager windows.

It is written in Rust directly on Win32 and GDI, with no UI framework. It is a single executable of under 1 MB.

### Features

- Programs, documents, folders and web addresses, loose on the bar or gathered in groups.
- Drag and drop: add files from Explorer, reorder items, and move them between the bar and the groups.
- Five themes: Classic (Windows 3.11), Windows 95, Mac OS 9, Windows XP and System, which uses your Windows colours.
  All of them have a dark mode.
- Custom icons, in normal or small size.
- Interface in English or Spanish, following the Windows language or your choice in the options.
- Optional start with your Windows session.
- Works with several monitors and different display scales.

### Installation

Requires 64-bit Windows 10 or 11. There are two ways to install it:

- **Installer (`.msi`)**: installs for your user only and needs no administrator rights.
- **Portable (`.zip`)**: extract `retro-stripe.exe` and run it.

The files are not signed, so Windows may show a SmartScreen warning.

To uninstall it, use Windows Settings → Apps → Retro-Stripe. With the portable version, first turn off **Start with
Windows** in the options, if you turned it on, and delete the file.

### Usage

| Action | Result |
| --- | --- |
| Click an item on the bar | Opens the program, or opens or closes the group |
| Double-click inside a group | Opens the program |
| Right-click | Menu to add, edit or delete, and **Options...** |
| Drop files on the bar or a group | Adds them |
| Click the tab at the end | Collapses or expands the bar |
| Drag the tab along the bar | Changes how many items show |
| Drag the tab vertically, or with Alt | Moves the bar to another height, side or monitor |

Settings are stored in `%APPDATA%\retro-stripe\config.json`. Uninstalling the program does not delete them.

### Building

You need Rust 1.88 or later with the MSVC tools and the Windows SDK. To create the installer, you also need
[WiX](https://wixtoolset.org/) 5 or later.

```sh
cargo build --release   # target/release/retro-stripe.exe
cargo test
make installer          # MSI and ZIP in dist/
make                    # lists the other targets
```

GitHub Actions builds and tests every change. Pushing a tag `vX.Y.Z` that matches the version in `Cargo.toml`
publishes a Release.

### Code signing policy

Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by
[SignPath Foundation](https://signpath.org). The application is in preparation, and current releases are not signed yet.
Team roles and privacy are described in the [full policy](CODE_SIGNING_POLICY.md).

This program will not transfer any information to other networked systems unless specifically requested by the user or
the person installing or operating it.

### License

(c) 2026 Ulises Ruz Puga

Retro-Stripe is free software under the [GNU General Public License, version 3](LICENSE) (GPL-3.0). It comes with no
warranty.
