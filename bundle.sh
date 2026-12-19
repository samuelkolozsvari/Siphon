#!/bin/sh
# Builds "Siphon.app" into target/. Pass --install to also copy it to /Applications.
set -e
cd "$(dirname "$0")"
cargo build --release --bin siphon-gui
APP="target/Siphon.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp assets/Siphon.icns "$APP/Contents/Resources/"
cp target/release/siphon-gui "$APP/Contents/MacOS/"
cat > "$APP/Contents/Info.plist" <<PL
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Siphon</string>
<key>CFBundleDisplayName</key><string>Siphon</string>
<key>CFBundleIdentifier</key><string>local.siphon.app</string>
<key>CFBundleExecutable</key><string>siphon-gui</string>
<key>CFBundleIconFile</key><string>Siphon</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.1.1</string>
<key>LSMinimumSystemVersion</key><string>11.0</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PL
codesign --force --deep -s - "$APP"
[ "$1" = "--install" ] && { rm -rf "/Applications/Siphon.app"; cp -R "$APP" /Applications/; echo "installed to /Applications"; }
echo "built: $APP"
