#!/bin/sh
# Puts Vision into your own folders: no root, no package. `./install.sh --uninstall` takes it away
# again and leaves your settings, worlds and accounts.
set -eu
data="${XDG_DATA_HOME:-$HOME/.local/share}"
app="$data/vision-launcher"
menu="$data/applications/vision.desktop"
icon="$data/icons/hicolor/256x256/apps/vision.png"
link="$HOME/.local/bin/vision"

refresh() {
    command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q "$data/applications" || true
}

if [ "${1:-}" = "--uninstall" ]; then
    rm -f "$app/vision" "$app/vision.old" "$menu" "$icon"
    [ -L "$link" ] && rm -f "$link"
    rmdir "$app" 2>/dev/null || true
    refresh
    echo "Vision is gone. Your settings and worlds are still there."
    exit 0
fi

here="$(cd "$(dirname "$0")" && pwd)"
[ "$(uname -m)" = "x86_64" ] || { echo "Vision needs a 64-bit PC (x86_64)." >&2; exit 1; }
mkdir -p "$app" "$(dirname "$menu")" "$(dirname "$icon")" "$(dirname "$link")"
# A new file beside it and then its name: also while Vision runs
cp "$here/vision" "$app/vision.new"
chmod 755 "$app/vision.new"
mv -f "$app/vision.new" "$app/vision"
cp "$here/vision.png" "$icon"
# Never over a program of yours that has the same name
if [ -L "$link" ] || [ ! -e "$link" ]; then ln -sfn "$app/vision" "$link"; fi
cat > "$menu" <<END
[Desktop Entry]
Type=Application
Name=Vision
Comment=Minecraft launcher
Exec="$app/vision"
Icon=vision
Terminal=false
Categories=Game;
Keywords=minecraft;
StartupWMClass=vision
END
refresh
echo "Vision is installed. Open it from your apps, or run: $app/vision"
