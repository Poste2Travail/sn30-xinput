# Compiler SN30 XInput

Cible : `x86_64-pc-windows-gnu` (MinGW). SDL2 est lié statiquement depuis le paquet
officiel `SDL2-devel-2.32.10-mingw`, l'exe ne dépend que de DLL Windows système.

## Depuis Linux / WSL (méthode utilisée)

```bash
sudo apt install mingw-w64 nsis
rustup target add x86_64-pc-windows-gnu
./build.sh          # télécharge SDL2 + pilotes, compile l'exe puis l'installateur
```

## Depuis Windows

Installer MSYS2, puis dans « MSYS2 MinGW x64 » :
`pacman -S mingw-w64-x86_64-gcc mingw-w64-x86_64-nsis`, `rustup target add x86_64-pc-windows-gnu`,
puis `./build.sh` (avec WINDRES=windres si besoin).

## Publier une version

1. Mettre le même numéro dans `Cargo.toml`, `Cargo.lock`, `installer/installer.nsi`, `res/app.rc`, `res/app.manifest` et `build.sh`.
2. `git tag v1.2.0` puis `git push origin v1.2.0` : GitHub Actions compile et publie la release (en préversion) avec l'installateur.

## Arguments de l'exe

| Argument | Rôle |
|---|---|
| *(aucun)* | Lance le pont dans la zone de notification |
| `--debug` | Idem + console affichant l'état envoyé à la manette virtuelle |
| `--register-app` / `--unregister-app` | Autorise / retire l'exe dans HidHide (admin) |
| `--hidhide-hide VID PID` / `--hidhide-unhide VID PID` | Masque / démasque la manette (admin, hex) |
| `--unhide-last` | Démasque la dernière manette vue (admin, utilisé à la désinstallation) |
| `--autostart on\|off` | Démarrage avec Windows (HKCU\…\Run) |
