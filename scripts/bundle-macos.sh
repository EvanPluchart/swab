#!/usr/bin/env bash
# Builds dist/Swab.app, signed ad hoc, then launches the bundle once, waits for its window and quits it.
# The launch does not scan: nothing is read or cleaned. SWAB_SKIP_LAUNCH_CHECK=1 skips it (no display).
#   scripts/bundle-macos.sh
set -euo pipefail
cd "$(dirname "$0")/.."

version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)
app=dist/Swab.app

# The shipping profile: thin LTO and full strip, a quarter smaller at the same start-up (D-012).
nice -n 10 cargo build --profile release-lto -p swab
binary=${CARGO_TARGET_DIR:-target}/release-lto/swab
# Built without the `capture` feature: none of its hooks (another home, a clean-up without asking)
# may be in what ships.
if strings "$binary" | grep -E 'SWAB_[A-Z_]+'; then
  echo "the bundle's binary carries capture hooks: build it without --features capture" >&2
  exit 1
fi
echo "no capture hook in the binary"
# The oldest macOS the binary runs on, as the linker recorded it.
minos=$(otool -l "$binary" | awk '/LC_BUILD_VERSION/ {found = 1} found && $1 == "minos" {print $2; exit}')

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$binary" "$app/Contents/MacOS/swab"

# The icon, rendered from assets/icon/swab.svg at every size macOS asks for.
icons=$(mktemp -d -t swab-icon)
trap 'rm -rf "$icons"' EXIT
swiftc -O -o "$icons/render" scripts/render-icon.swift
mkdir "$icons/swab.iconset"
for size in 16 32 128 256 512; do
  "$icons/render" assets/icon/swab.svg "$icons/swab.iconset/icon_${size}x${size}.png" "$size"
  "$icons/render" assets/icon/swab.svg "$icons/swab.iconset/icon_${size}x${size}@2x.png" "$((size * 2))"
done
iconutil -c icns -o "$app/Contents/Resources/swab.icns" "$icons/swab.iconset"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Swab</string>
  <key>CFBundleDisplayName</key><string>Swab</string>
  <key>CFBundleIdentifier</key><string>dev.swab.Swab</string>
  <key>CFBundleExecutable</key><string>swab</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>CFBundleIconFile</key><string>swab</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>LSMinimumSystemVersion</key><string>$minos</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.utilities</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>LSUIElement</key><true/>
  <key>NSHumanReadableCopyright</key><string>MIT OR Apache-2.0</string>
</dict>
</plist>
PLIST
plutil -lint "$app/Contents/Info.plist"
codesign --force --deep --sign - "$app"
codesign --verify --deep --strict --verbose=2 "$app"
echo "bundle: $app ($(du -sh "$app" | cut -f1)), macOS $minos or later"

if [ "${SWAB_SKIP_LAUNCH_CHECK:-}" != 1 ]; then
  helper="${TMPDIR:-/tmp}/swab-window-id"
  if [ ! -x "$helper" ] || [ scripts/window-id.swift -nt "$helper" ]; then
    swiftc -O -o "$helper" scripts/window-id.swift
  fi
  # The bundle's own process: one with its path that did not exist before `open`. The owner may run
  # Swab from this very bundle; that process is never picked, so never killed.
  exe="$(cd "$app" && pwd -P)/Contents/MacOS/swab"
  before=" $({ pgrep -f "^$exe" || true; } | tr '\n' ' ') "
  pid=
  trap '[ -n "$pid" ] && kill "$pid" 2>/dev/null; rm -rf "$icons"' EXIT
  open -n "$app"
  window=
  # Often: the panel closes as soon as focus moves elsewhere, which is what it should do.
  for _ in $(seq 150); do
    sleep 0.2
    pid=
    for candidate in $(pgrep -f "^$exe" || true); do
      case "$before" in *" $candidate "*) ;; *) pid=$candidate ;; esac
    done
    if [ -n "$pid" ] && window=$("$helper" swab "$pid" 2>/dev/null); then break; fi
  done
  [ -n "$window" ] || { echo "launch check: no Swab window after 30 s" >&2; exit 1; }
  echo "launch check: pid $pid, window $window, binary $(ps -o comm= -p "$pid")"
  kill "$pid"
  for _ in $(seq 10); do kill -0 "$pid" 2>/dev/null || break; sleep 1; done
  if kill -0 "$pid" 2>/dev/null; then echo "launch check: swab did not quit" >&2; exit 1; fi
  pid=
  echo "launch check: quit cleanly"
fi

# The disk image: the app and a link to /Applications to drag it onto, in the window Finder opens on.
# The background, the icons' places and the window's size are Finder's .DS_Store, written by
# packaging/macos/make-dmg-layout.py and copied in here, so no Finder is needed and GitHub's runner
# makes the same image; the volume's icon is Swab's. Made read-write, completed while mounted out of
# Finder's sight (-nobrowse), then compressed.
# hdiutil now and then fails on a busy machine ("Resource busy"): five tries for each of its steps.
dmg=dist/Swab-$version.dmg
hdi() {
  for try in 1 2 3 4 5; do
    if hdiutil "$@"; then return 0; fi
    echo "disk image: hdiutil $1 failed (try $try of 5)" >&2
    [ "$try" = 5 ] || sleep 5
  done
  return 1
}
work=$(mktemp -d -t swab-dmg)
mnt=$work/mnt
trap '[ -n "${pid:-}" ] && kill "$pid" 2>/dev/null; [ -d "$mnt" ] && hdiutil detach -quiet -force "$mnt"; rm -rf "$work" "${icons:-}"' EXIT
stage=$work/stage
mkdir -p "$stage/.background"
cp -R "$app" "$stage/"
ln -s /Applications "$stage/Applications"
tiffutil -cathidpicheck packaging/macos/dmg-background.png packaging/macos/dmg-background@2x.png \
  -out "$stage/.background/background.tiff"
cp "$app/Contents/Resources/swab.icns" "$stage/.VolumeIcon.icns"
hdi create -quiet -ov -volname Swab -srcfolder "$stage" -format UDRW "$work/rw.dmg"
mkdir "$mnt"
hdi attach -quiet -nobrowse -noautoopen -mountpoint "$mnt" "$work/rw.dmg"
# hdiutil leaves out the source folder's .DS_Store: it goes in on the mounted volume.
cp packaging/macos/dmg-window.dsstore "$mnt/.DS_Store"
# The volume shows .VolumeIcon.icns once its root carries the custom-icon Finder flag.
xattr -wx com.apple.FinderInfo 0000000000000000040000000000000000000000000000000000000000000000 "$mnt"
rm -rf "$mnt/.fseventsd"
hdi detach -quiet "$mnt"
rmdir "$mnt"
rm -f "$dmg"
hdi convert -quiet -ov "$work/rw.dmg" -format UDZO -imagekey zlib-level=9 -o "$dmg"
hdiutil verify -quiet "$dmg"

# What ships is checked as a user mounts it (out of sight): the layout, the background, the volume
# icon, and the app inside is the one built, signed and launched above.
fail() {
  echo "disk image: $1" >&2
  exit 1
}
mkdir "$mnt"
hdi attach -quiet -nobrowse -noautoopen -readonly -mountpoint "$mnt" "$dmg"
cmp -s packaging/macos/dmg-window.dsstore "$mnt/.DS_Store" || fail "the window layout is missing"
[ -s "$mnt/.background/background.tiff" ] || fail "the background is missing"
[ -s "$mnt/.VolumeIcon.icns" ] || fail "the volume icon is missing"
[ "$(xattr -px com.apple.FinderInfo "$mnt" | tr -d ' \n' | cut -c17-18)" = 04 ] \
  || fail "the volume icon is not switched on"
[ "$(readlink "$mnt/Applications")" = /Applications ] || fail "the Applications link is missing"
codesign --verify --deep --strict "$mnt/Swab.app"
cmp -s "$app/Contents/MacOS/swab" "$mnt/Swab.app/Contents/MacOS/swab" \
  || fail "the app inside is not the one built"
hdi detach -quiet "$mnt"
rm -rf "$work"
echo "disk image: $dmg ($(du -h "$dmg" | cut -f1))"
