# Install Gentle Shell GPUI / Instalación

## Windows (easiest / la forma más fácil)

1. Open the [latest release](../../releases/latest) / Abrí el [último release](../../releases/latest).
2. Download `gentle-shell-gpui-<version>-windows-x86_64-setup.exe`.
3. Double-click it. No administrator rights needed; it installs per user into
   `%LOCALAPPDATA%\Programs\Gentle Shell` / Doble clic: no pide permisos de administrador.
4. Open **Gentle Shell** from the Start menu / Abrilo desde el menú Inicio.

Windows SmartScreen may warn about an unsigned app: choose *More info → Run anyway*.
Si SmartScreen avisa porque el instalador no está firmado: *Más información → Ejecutar de todas formas*.

### Verify the download / Verificar la descarga (optional)

Each release ships a `SHA256SUMS.txt`:

```powershell
Get-FileHash .\gentle-shell-gpui-*-setup.exe -Algorithm SHA256
```

Compare the hash with the one in `SHA256SUMS.txt`.

## Build from source / Compilar desde el código (experts)

Requirements: Rust (stable, see `rust-toolchain` or `Cargo.toml`), Git and the platform toolchain (MSVC on Windows).

```bash
git clone https://github.com/Bizasbot/Gpui-Shell.git
cd Gpui-Shell
cargo build --profile dist -p gentle-shell-gpui --locked
# binary: target/dist/gentle-shell-gpui(.exe)
```

Build the Windows installer yourself (needs [Inno Setup 6](https://jrsoftware.org/isinfo.php)):

```bash
scripts/build-installer-windows.sh
```

## Configuration / Configuración

Everything is configured inside the app: **Configuration** (gear icon or the command palette).
Your settings live in `%APPDATA%\gentle-shell-gpui\` and never leave your machine.
No API keys or tokens are part of this repository; each agent keeps its own login.
