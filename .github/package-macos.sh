#!/usr/bin/env bash
set -euo pipefail

version=$1
package=$2
shift 2

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
app="$work/Rustbbo.app/Contents"
icons="$work/icon.iconset"
mkdir -p "$app/MacOS" "$app/Resources" "$icons"

lipo "$@" -create -output "$app/MacOS/rustbbo"
lipo "$app/MacOS/rustbbo" -verify_arch arm64 x86_64

for size in 16 32 128 256; do
  sips -z "$size" "$size" crates/client/branding/icon.png --out "$icons/icon_${size}x${size}.png" > /dev/null
done
for size in 16 128; do
  sips -z $((size * 2)) $((size * 2)) crates/client/branding/icon.png --out "$icons/icon_${size}x${size}@2x.png" > /dev/null
done
iconutil --convert icns --output "$app/Resources/icon.icns" "$icons"

cat > "$app/Info.plist" << PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleIdentifier</key><string>rustbbo.client</string>
  <key>CFBundleName</key><string>Rustbbo</string>
  <key>CFBundleExecutable</key><string>rustbbo</string>
  <key>CFBundleIconFile</key><string>icon</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>$MACOSX_DEPLOYMENT_TARGET</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.games</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
plutil -lint "$app/Info.plist"

codesign --force --sign - "$work/Rustbbo.app"
codesign --verify --strict "$work/Rustbbo.app"
"$app/MacOS/rustbbo" --version | grep -F "$version"
ditto -c -k --keepParent "$work/Rustbbo.app" "$package"
