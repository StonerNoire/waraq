#!/bin/bash
# Builds Waraq for Linux: five kinds of processor, each as deb, rpm, Arch package, AppImage and tar.gz, plus Flatpak bundles.
# Needs: rustup, cargo-zigbuild and ziglang (pip), gcc-riscv64-linux-gnu, python3, dpkg-deb, rpmbuild, bsdtar, zstd, mksquashfs, flatpak. "./linux.sh x86_64" builds one kind only.
set -euo pipefail
cd "$(dirname "$0")"; ID=io.github.stonernoire.waraq; L="$PWD/app/linux"; O="$PWD/out/linux"; W="$PWD/target/pack"; V="$(sed -n 's/^version = "\(.*\)"/\1/p' app/Cargo.toml | head -1)"; DAY="$(date -u +%F)"
WHO="StonerNoire <StonerNoire@users.noreply.github.com>"; ABOUT="Arabic screenwriting app"; HOME_PAGE=https://github.com/StonerNoire/waraq
ALL=(x86_64 i686 aarch64 armv7 riscv64); [ $# -gt 0 ] && ALL=("$@"); rm -rf "$W" "$O"; mkdir -p "$W" "$O" target/fetch
fetch() { [ -f "$1" ] && echo "$2  $1" | sha256sum -c --status || { curl -fsSL --retry 3 -o "$1.part" "$3"; echo "$2  $1.part" | sha256sum -c --quiet; mv "$1.part" "$1"; }; }
rust() { case $1 in armv7) echo armv7-unknown-linux-gnueabihf ;; riscv64) echo riscv64gc-unknown-linux-gnu ;; *) echo "$1-unknown-linux-gnu" ;; esac; }
rustup target add --toolchain stable $(for a in "${ALL[@]}"; do rust "$a"; done) >/dev/null 2>&1

# glibc 2.17 is from 2012. RISC-V is linked with the system's own compiler, as zig can't yet, and all its regular releases are recent.
program() {
  local t; t=$(rust "$1"); local o=(-q --release --locked -p waraq --bin waraq --target-dir "target/linux-$1")
  if [ "$1" = riscv64 ]; then CARGO_TARGET_RISCV64GC_UNKNOWN_LINUX_GNU_LINKER=riscv64-linux-gnu-gcc cargo +stable build "${o[@]}" --target "$t"; else cargo +stable zigbuild "${o[@]}" --target "$t.2.17"; fi
  cp "target/linux-$1/$t/release/waraq" "$W/waraq-$1"
}
P=(); for a in "${ALL[@]}"; do program "$a" & P+=($!); [ $((${#P[@]} % 2)) = 0 ] && { wait "${P[-2]}"; wait "${P[-1]}"; }; done; for p in "${P[@]}"; do wait "$p"; done
python3 -I app/licences.py x86_64-unknown-linux-gnu > "$W/Licences.txt"

# The files every package holds, under usr/.
tree() {
  install -Dm755 "$W/waraq-$1" "$2/usr/bin/waraq"; install -Dm644 "$W/Licences.txt" "$2/usr/share/licenses/waraq/Licences.txt"
  install -Dm644 "$L/$ID.desktop" "$2/usr/share/applications/$ID.desktop"; install -Dm644 "$L/$ID.xml" "$2/usr/share/mime/packages/$ID.xml"
  install -d "$2/usr/share/metainfo"; sed "s/@VERSION@/$V/;s/@DATE@/$DAY/" "$L/$ID.metainfo.xml" > "$2/usr/share/metainfo/$ID.metainfo.xml"
  for i in "$L"/icons/*.png; do n=$(basename "$i" .png); install -Dm644 "$i" "$2/usr/share/icons/hicolor/${n}x$n/apps/$ID.png"; done
  find "$2" -type d -exec chmod 755 {} +
}
deb() {
  local a; case $1 in x86_64) a=amd64 ;; i686) a=i386 ;; aarch64) a=arm64 ;; armv7) a=armhf ;; *) a=$1 ;; esac; local d="$W/deb-$1"; tree "$1" "$d"; mkdir -p "$d/DEBIAN" "$d/usr/share/doc/waraq"; mv "$d/usr/share/licenses/waraq/Licences.txt" "$d/usr/share/doc/waraq/copyright"; rm -r "$d/usr/share/licenses"
  cat > "$d/DEBIAN/control" <<X
Package: waraq
Version: $V
Architecture: $a
Maintainer: $WHO
Installed-Size: $(du -sk "$d/usr" | cut -f1)
Section: editors
Priority: optional
Homepage: $HOME_PAGE
Depends: libc6 (>= 2.17), libx11-6, libx11-xcb1, libxcb1 (>= 1.12), libxcursor1, libxi6, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0, xdg-utils
Recommends: xdg-desktop-portal | zenity | kdialog
Description: $ABOUT
 Writes Arabic and Egyptian screenplays in one standard page format, and opens
 and exports Word, PDF, Final Draft and Fountain files.
X
  dpkg-deb --root-owner-group -Zxz -b "$d" "$O/Waraq-Linux-$1.deb" >/dev/null
}
rpm() {
  local a=$1 b="()(64bit)"; case $1 in i686) b="" ;; armv7) a=armv7hl; b="" ;; esac; local d="$W/rpm-$1"; tree "$1" "$d/root"
  { echo "Name: waraq
Version: $V
Release: 1
Summary: $ABOUT
License: GPL-3.0-or-later
URL: $HOME_PAGE
AutoReqProv: no"
    for l in libc.so.6 libX11.so.6 libX11-xcb.so.1 libxcb.so.1 libXcursor.so.1 libXi.so.6 libxkbcommon.so.0 libxkbcommon-x11.so.0 libwayland-client.so.0; do echo "Requires: $l$b"; done
    echo "Requires: xdg-utils
Recommends: xdg-desktop-portal
%description
Writes Arabic and Egyptian screenplays in one standard page format, and opens and exports Word, PDF, Final Draft and Fountain files.
%install
cp -a $d/root/. %{buildroot}/
%files
%dir /usr/share/licenses/waraq"; (cd "$d/root" && find . -type f | sed 's/^\.//'); } > "$d/waraq.spec"
  rpmbuild --quiet -bb --target "$a-linux" --define "_topdir $d/top" --define "_rpmdir $d/rpms" --define "__os_install_post %{nil}" --define "_build_id_links none" --define "_binary_payload w6.xzdio" --define "debug_package %{nil}" --buildroot "$d/br" "$d/waraq.spec" >"$d/log" 2>&1 || { cat "$d/log"; return 1; }
  cp "$d"/rpms/*/*.rpm "$O/Waraq-Linux-$1.rpm"
}
arch() {
  local a=$1; case $1 in armv7) a=armv7h ;; riscv64) ;; esac; local d="$W/arch-$1"; tree "$1" "$d"
  { echo "pkgname = waraq
pkgbase = waraq
pkgver = $V-1
pkgdesc = $ABOUT
url = $HOME_PAGE
builddate = $(date +%s)
packager = $WHO
size = $(du -sb "$d/usr" | cut -f1)
arch = $a
license = GPL-3.0-or-later"; for l in glibc gcc-libs libx11 libxcb libxcursor libxi libxkbcommon libxkbcommon-x11 wayland xdg-utils; do echo "depend = $l"; done; echo "optdepend = xdg-desktop-portal: the desktop's own file windows"; } > "$d/.PKGINFO"
  (cd "$d"; export LC_ALL=C; bsdtar -czf .MTREE --uid 0 --gid 0 --format=mtree --options='!all,use-set,type,uid,gid,mode,time,size,sha256,link' .PKGINFO usr
    bsdtar -cf - --uid 0 --gid 0 --uname root --gname root .MTREE .PKGINFO usr | zstd -q -19 -o "$O/Waraq-Linux-$1.pkg.tar.zst")
}
tarball() { local d="$W/tar-$1/Waraq"; tree "$1" "$d"; install -m755 "$L/install.sh" "$d/install.sh"; tar -C "$W/tar-$1" --owner=0 --group=0 -czf "$O/Waraq-Linux-$1.tar.gz" Waraq; }
# The start-up part in runtime/ is from github.com/AppImage/type2-runtime.
appimage() {
  [ "$1" = riscv64 ] && return 0; local a=$1 d="$W/app-$1"; [ "$1" = armv7 ] && a=armhf
  tree "$1" "$d"; install -m755 "$L/AppRun" "$d/AppRun"; cp "$L/$ID.desktop" "$L/icons/256.png" "$d/"; mv "$d/256.png" "$d/$ID.png"; ln -s "$ID.png" "$d/.DirIcon"; mkdir "$d/lib" "$d/x"
  while read -r w s u; do [ "$w" = "$1" ] || continue; local f="target/fetch/$1-$(basename "$u")"; fetch "$f" "$s" "$u"; dpkg-deb -x "$f" "$d/x"; done < "$L/fallback.txt"
  cp -a "$d"/x/usr/lib/*/*.so.* "$d/lib/"; cat "$d"/x/usr/share/doc/*/copyright > "$d/lib/copyright"; rm -r "$d/x"
  mksquashfs "$d" "$W/$1.squash" -quiet -no-progress -root-owned -noappend -comp zstd -Xcompression-level 19 -b 256K; cat "$L/runtime/runtime-$a" "$W/$1.squash" > "$O/Waraq-Linux-$1.AppImage"; chmod +x "$O/Waraq-Linux-$1.AppImage"
}
# Flathub's base system exists for these two only.
flat() {
  case $1 in x86_64 | aarch64) ;; *) return 0 ;; esac; local d="$W/flat-$1"; mkdir -p "$d/files" "$d/var"; tree "$1" "$d/t"; mv "$d"/t/usr/* "$d/files/"; rm -r "$d/t"; mkdir -p "$d/export/share"; cp -r "$d"/files/share/{applications,icons,metainfo,mime} "$d/export/share/"
  printf '[Application]\nname=%s\nruntime=org.freedesktop.Platform/%s/26.08\nsdk=org.freedesktop.Sdk/%s/26.08\ncommand=waraq\n\n[Context]\nshared=ipc;\nsockets=wayland;fallback-x11;\n' "$ID" "$1" "$1" > "$d/metadata"
  flatpak build-export --arch="$1" --disable-sandbox "$W/repo-$1" "$d" stable >/dev/null; flatpak build-bundle --arch="$1" --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo "$W/repo-$1" "$O/Waraq-Linux-$1.flatpak" "$ID" stable
}
P=(); for a in "${ALL[@]}"; do for k in deb rpm arch tarball appimage flat; do $k "$a" & P+=($!); if [ $((${#P[@]} % 4)) = 0 ]; then for p in "${P[@]: -4}"; do wait "$p"; done; fi; done; done; for p in "${P[@]}"; do wait "$p"; done
ls -l "$O"
