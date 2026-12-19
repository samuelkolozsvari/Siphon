#!/bin/sh
# Builds "YT Downloader.app" into target/. Pass --install to also copy it to /Applications.
set -e
cd "$(dirname "$0")"
cargo build --release --bin ytdl-gui
APP="target/YT Downloader.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS"
cp target/release/ytdl-gui "$APP/Contents/MacOS/"
cat > "$APP/Contents/Info.plist" <<PL
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>YT Downloader</string>
<key>CFBundleDisplayName</key><string>YT Downloader</string>
<key>CFBundleIdentifier</key><string>local.ytdl.gui</string>
<key>CFBundleExecutable</key><string>ytdl-gui</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string>
<key>LSMinimumSystemVersion</key><string>11.0</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PL
codesign --force --deep -s - "$APP"
[ "$1" = "--install" ] && { rm -rf "/Applications/YT Downloader.app"; cp -R "$APP" /Applications/; echo "installed to /Applications"; }
echo "built: $APP"
