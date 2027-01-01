#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
SDL=2.32.10
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="${CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER:-x86_64-w64-mingw32-gcc}"
mkdir -p third_party installer/redist
if [ ! -f "third_party/SDL2-$SDL/x86_64-w64-mingw32/lib/libSDL2.a" ]; then
  curl -fsSL "https://github.com/libsdl-org/SDL/releases/download/release-$SDL/SDL2-devel-$SDL-mingw.tar.gz" \
    | tar xz -C third_party "SDL2-$SDL/x86_64-w64-mingw32/lib/libSDL2.a" "SDL2-$SDL/LICENSE.txt"
fi
dl() { [ -f "installer/redist/$2" ] || curl -fsSL -o "installer/redist/$2" "$1/$2"; }
dl https://github.com/nefarius/ViGEmBus/releases/download/v1.22.0 ViGEmBus_1.22.0_x64_x86_arm64.exe
dl https://github.com/nefarius/HidHide/releases/download/v1.5.230.0 HidHide_1.5.230_x64.exe
echo "89220a7865076b342892f98865f3499fb7c4cfd673159e89d352c360fd014c6a  installer/redist/ViGEmBus_1.22.0_x64_x86_arm64.exe" | sha256sum -c -
echo "f4bbbcb82e6258641b887c74bc81c4c5f66e4aa811808dfc304347687b7605f6  installer/redist/HidHide_1.5.230_x64.exe" | sha256sum -c -
cargo build --release --locked --target x86_64-pc-windows-gnu
(cd installer && makensis -INPUTCHARSET UTF8 -V2 installer.nsi)
echo "OK : installer/SN30-XInput-Setup-1.1.0.exe"
