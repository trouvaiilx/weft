#!/bin/bash
# Installs a Linux package in a container, opens a document with it, removes it, and checks what
# each step leaves:
#
#   docker run --rm -v "$PWD:/weft" -w /weft debian:12 scripts/test-linux-package.sh packages/Weft_0.4.0_amd64.deb
#   docker run --rm -v "$PWD:/weft" -w /weft fedora    scripts/test-linux-package.sh packages/Weft-0.4.0-1.x86_64.rpm
#
# With INSTALL_ONLY=1 Weft is not started, for a processor that this computer only imitates.
set -euo pipefail
package=$(realpath "$1")
id=${WEFT_ID:-io.weft.desktop}
documents=$HOME/.local/share/$id/workspace/docs
failed=0
check() {
  if "${@:2}" > /dev/null 2>&1; then echo "  ok    $1"; else echo "  FAIL  $1"; failed=1; fi
}
not() { ! "$@"; }
# apt goes on without a list that it could not fetch, and then says that packages are broken.
update() {
  for _ in 1 2 3 4 5; do
    apt-get -qq -o APT::Update::Error-Mode=any update && return
    sleep 10
  done
  return 1
}
export DEBIAN_FRONTEND=noninteractive
tools="xvfb xauth nodejs dbus ca-certificates ${SHOT:+imagemagick}"

echo "Install"
case $package in
  *.deb)
    update
    apt-get -qq install --no-install-recommends "$package" > /dev/null
    [ -n "${INSTALL_ONLY:-}" ] || apt-get -qq install --no-install-recommends $tools shared-mime-info > /dev/null
    program=/usr/bin/weft-desktop
    remove() { apt-get -qq remove "$(dpkg-deb -f "$package" Package)" > /dev/null; } ;;
  *.rpm)
    dnf -yq install "$package" > /dev/null 2>&1
    [ -n "${INSTALL_ONLY:-}" ] || dnf -yq install xorg-x11-server-Xvfb xorg-x11-xauth nodejs dbus-daemon ${SHOT:+ImageMagick} > /dev/null 2>&1
    program=/usr/bin/weft-desktop
    remove() { dnf -yq remove "$(rpm -qp --qf '%{NAME}' "$package")" > /dev/null 2>&1; } ;;
  *.AppImage)
    update
    # What an AppImage expects of any desktop.
    apt-get -qq install --no-install-recommends $tools libgl1 libegl1 libgles2 libgbm1 libfontconfig1 libfribidi0 libharfbuzz0b libthai0 > /dev/null
    program=/tmp/weft.AppImage
    install -m 755 "$package" "$program"
    export APPIMAGE_EXTRACT_AND_RUN=1
    remove() { rm "$program"; } ;;
esac
if [[ $package != *.AppImage ]]; then
  check "every library it needs is there" bash -c "not() { ! \"\$@\"; }; ldd $program | not grep 'not found'"
  check "a menu entry that takes files" grep -rqE '^Exec=.*%[fFuU]' /usr/share/applications --include=*eft*.desktop
  check "Weft offers to open .weft files" grep -rq '^MimeType=application/vnd.weft.document' /usr/share/applications --include=*eft*.desktop
  check "a type for .weft files" test -f "/usr/share/mime/packages/io.weft.desktop.xml"
  check "an icon for .weft files" test -f /usr/share/icons/hicolor/48x48/mimetypes/application-vnd.weft.document.png
  check "the licences" bash -c "find /usr/lib -name THIRD-PARTY-LIBRARIES.txt | grep ."
fi

if [ -z "${INSTALL_ONLY:-}" ]; then
  if [[ $package != *.AppImage ]]; then
    check "the system knows .weft files" grep -q ':application/vnd.weft.document:\*.weft$' /usr/share/mime/globs2
  fi
  echo "Open a document"
  if dbus-run-session -- xvfb-run -a -s "-screen 0 1440x900x24" node scripts/smoke.mjs "$program" --id "$id" ${SHOT:+--shot "$SHOT"}; then
    echo "  ok    a .weft file opens"
  else
    echo "  FAIL  a .weft file opens"; failed=1
  fi
fi

echo "Remove"
remove
check "the program is gone" not test -e "$program"
[ -n "${INSTALL_ONLY:-}" ] || check "the document is still there" bash -c "ls '$documents' | grep ."
[ $failed = 0 ] && echo "All checks passed"
exit $failed
