#!/bin/bash
# Builds the Linux files of a release on Linux: Vision-Linux.tar.gz, which people download, and the
# launcher and the engine, which installed Visions update from. Build on an old system (Ubuntu
# 22.04): the programs then start on every newer one.
# release-linux.sh LAUNCHER_SOURCE ENGINE_SOURCE WINDOWS_ENGINE_ZIP OUT
# The engine's data files are the same on every system and come from the Windows package.
# JOBS says how many things are compiled at once.
set -euo pipefail
launcher="$(realpath "$1")" engine="$(realpath "$2")" windows="$(realpath "$3")"
mkdir -p "$4"; out="$(realpath "$4")"
here="$(cd "$(dirname "$0")" && pwd)"
jobs="${JOBS:-$(nproc)}"

# Nothing in a program says whose computer it was made on
build() {
    local folder="$1" toolchain="$2" flags="$3"; shift 3
    (cd "$folder" && RUSTC_BOOTSTRAP=1 RUSTFLAGS="$flags --remap-path-prefix=$HOME=~ --remap-path-prefix=$folder=vision" \
        cargo "+$toolchain" build --locked --release -j "$jobs" "$@")
}
if [ -z "${SKIP_BUILD:-}" ]; then
    build "$launcher" "${LAUNCHER_RUST:-1.100.1}" "" -p vision_app
    build "$engine" "$(tr -d '\r\n' < "$engine/tools/ci/rust-version")" "-C target-cpu=x86-64-v3 -Z tune-cpu=skylake" \
        -p horizon-game -p horizon-prepare -p horizon-ctl
fi

work="$(mktemp -d)"; trap 'rm -rf "$work"' EXIT
unzip -q "$windows" -d "$work/pack"
root="$(dirname "$(find "$work/pack" -name horizon-client.exe)")"
find "$root" \( -name '*.exe' -o -name '*.dll' -o -name 'DXC-*' \) -delete
for program in horizon-client horizon-prepare horizon-ctl; do
    install -s -m755 "${CARGO_TARGET_DIR:-$engine/target}/release/$program" "$root/$program"
done
cp "$engine/LICENSE" "$engine/THIRD_PARTY_NOTICES.md" "$root/"
if find "$work/pack" -name '*.jar' -o -path '*/.local/*' -o -path '*/assets/minecraft/*' | grep -q .; then
    echo "Minecraft's own files would be in the release" >&2; exit 1
fi
tar -C "$work/pack" --owner=0 --group=0 -czf "$out/vision-engine-linux-x86_64.tar.gz" "$(basename "$root")"

install -s -m755 "${CARGO_TARGET_DIR:-$launcher/target}/release/vision" "$out/vision-linux-x86_64"
mkdir "$work/Vision"
cp "$out/vision-linux-x86_64" "$work/Vision/vision"
install -m755 "$here/linux/install.sh" "$work/Vision/install.sh"
cp "$launcher/crates/vision_app/assets/icon.png" "$work/Vision/vision.png"
cp "$launcher/LICENSE" "$launcher/ATTRIBUTION.md" "$work/Vision/"
tar -C "$work" --owner=0 --group=0 -czf "$out/Vision-Linux.tar.gz" Vision
for file in "$root/horizon-client" "$out/vision-linux-x86_64"; do
    if [ "$(whoami)" != root ] && grep -qa "/home/$(whoami)/" "$file"; then
        echo "$file has this computer's user name in it" >&2; exit 1
    fi
done
(cd "$out" && sha256sum Vision-Linux.tar.gz vision-linux-x86_64 vision-engine-linux-x86_64.tar.gz && ls -l)
