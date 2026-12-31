#!/bin/sh
# Installs Waraq for you alone, in ~/.local. "./install.sh remove" takes it out again; your scripts are never touched.
set -e
cd "$(dirname "$0")"; D="${XDG_DATA_HOME:-$HOME/.local/share}"; B="$HOME/.local/bin"
(cd usr && find . -type f) | while read -r f; do
  case "$f" in ./bin/*) t="$B/${f#./bin/}" ;; *) t="$D/${f#./share/}" ;; esac
  if [ "$1" = remove ]; then rm -f "$t"; else mkdir -p "$(dirname "$t")"; cp "usr/$f" "$t"; fi
done
E="$D/applications/io.github.stonernoire.waraq.desktop"; [ "$1" = remove ] || sed -i "s|^Exec=waraq|Exec=\"$B/waraq\"|" "$E"
update-desktop-database "$D/applications" 2>/dev/null || true; update-mime-database "$D/mime" 2>/dev/null || true; gtk-update-icon-cache -qtf "$D/icons/hicolor" 2>/dev/null || true
if [ "$1" = remove ]; then echo "Waraq was removed."; else echo "Waraq is in your applications menu. It can also be started with $B/waraq"; fi
