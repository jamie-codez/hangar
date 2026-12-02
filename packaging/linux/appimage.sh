#!/bin/bash
# Hangar's AppImage for x86-64 Linux: the window (`hangar ui`) with GTK 3 and
# WebKitGTK 4.1 bundled, built on the machine it runs on (Ubuntu 24.04 in CI,
# as the .deb's window is). The engine is not inside it: the window finds it
# through the Hangar package (.deb or .rpm), as the .deb's window does.
#
#   packaging/linux/appimage.sh <window binary> <version> <out dir>
#
# The tools are pinned by version and SHA-256 below and fetched once into
# $HANGAR_APPIMAGE_CACHE (default ~/.cache/hangar-appimage). They are AppImages
# themselves: run here with --appimage-extract-and-run, so FUSE is not needed.
set -euo pipefail

bin=${1:?"usage: appimage.sh <window binary> <version> <out dir>"}
version=${2:?"usage: appimage.sh <window binary> <version> <out dir>"}
out=${3:?"usage: appimage.sh <window binary> <version> <out dir>"}
root=$(cd "$(dirname "$0")/../.." && pwd)
cache=${HANGAR_APPIMAGE_CACHE:-$HOME/.cache/hangar-appimage}
mkdir -p "$cache" "$out"

# name | URL | SHA-256
tools=(
  "linuxdeploy-x86_64.AppImage|https://github.com/linuxdeploy/linuxdeploy/releases/download/1-alpha-20251107-1/linuxdeploy-x86_64.AppImage|c20cd71e3a4e3b80c3483cef793cda3f4e990aca14014d23c544ca3ce1270b4d"
  "appimagetool-x86_64.AppImage|https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage|ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0"
  "linuxdeploy-plugin-gtk|https://raw.githubusercontent.com/linuxdeploy/linuxdeploy-plugin-gtk/7a3fbc31a9e5075073ff8790f26effbac5f84453/linuxdeploy-plugin-gtk.sh|b0f4cbc684a0103a9651f0955b635eaea0096b3a66c0f5a2c2aa337960375171"
)
bindir=$cache/bin
mkdir -p "$bindir"
for entry in "${tools[@]}"; do
  IFS='|' read -r name url sum <<<"$entry"
  file=$cache/$name
  if [ ! -f "$file" ] || ! echo "$sum  $file" | sha256sum -c --status -; then
    rm -f "$file"
    curl -fsSL --proto '=https' --retry 3 -o "$file.$$.part" "$url"
    echo "$sum  $file.$$.part" | sha256sum -c -
    mv -f "$file.$$.part" "$file"
  fi
done
install -m 755 "$cache/linuxdeploy-x86_64.AppImage" "$bindir/linuxdeploy"
install -m 755 "$cache/appimagetool-x86_64.AppImage" "$bindir/appimagetool"
install -m 755 "$cache/linuxdeploy-plugin-gtk" "$bindir/linuxdeploy-plugin-gtk"
# The tools are AppImages: extract-and-run keeps FUSE out of CI.
export APPIMAGE_EXTRACT_AND_RUN=1
export PATH="$bindir:$PATH"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
appdir=$work/AppDir
install -Dm755 "$bin" "$appdir/usr/bin/hangar"
# The desktop entry runs the window; the icon is the 256px app icon.
sed -e 's|^Exec=.*|Exec=hangar ui|' -e 's|^Icon=.*|Icon=hangar|' "$root/contrib/linux/hangar.desktop" > "$work/hangar.desktop"
install -Dm644 "$root/brand/icon/png/hangar-app-icon-256.png" "$work/hangar.png"

# WebKitGTK starts its web and network processes from its own directory; they
# are not linked to by the window, so linuxdeploy does not copy them. Put them
# in the AppDir and point WebKit at them from AppRun.
webkit_dir=$({ ls -d /usr/lib/*/webkit2gtk-4.1 2>/dev/null || true; } | head -1)
[ -n "$webkit_dir" ] || { echo "webkit2gtk-4.1 helpers not found: install libwebkit2gtk-4.1-dev" >&2; exit 1; }
mkdir -p "$appdir/usr/lib/webkit2gtk-4.1"
cp -a "$webkit_dir/." "$appdir/usr/lib/webkit2gtk-4.1/"
mkdir -p "$appdir/apprun-hooks"
cat > "$appdir/apprun-hooks/hangar-webkit.sh" <<'HOOK'
export WEBKIT_EXEC_PATH="$APPDIR/usr/lib/webkit2gtk-4.1"
HOOK

# AppStream metadata, which appimagetool wants beside the desktop entry.
mkdir -p "$appdir/usr/share/metainfo"
sed -e "s|@VERSION@|$version|" -e "s|@DATE@|$(date -u +%Y-%m-%d)|" \
  "$root/contrib/linux/dev.hangar.Hangar.metainfo.xml" > "$appdir/usr/share/metainfo/dev.hangar.Hangar.metainfo.xml"

# appimagetool runs in the AppDir's parent: the output path must be absolute.
out_abs=$(cd "$out" && pwd)/Hangar-$version-x86_64.AppImage
cd "$work"
ARCH=x86_64 \
DEPLOY_GTK_VERSION=3 \
LDAI_OUTPUT="$out_abs" \
LINUXDEPLOY_OUTPUT_VERSION="$version" \
  linuxdeploy --appdir "$appdir" \
    --executable "$appdir/usr/bin/hangar" \
    --desktop-file "$work/hangar.desktop" \
    --icon-file "$work/hangar.png" \
    --plugin gtk \
    --output appimage

ls -l "$out_abs"
echo "$out_abs"
