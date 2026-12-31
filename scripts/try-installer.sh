#!/usr/bin/env bash
# Installs the app like a customer and starts it. For the throwaway machines of CI, not for your own computer.
# Windows also sells something. Mac and Linux check that the app starts, keeps running and creates the shop.
set -euo pipefail
installers=$1
mkdir -p screenshots

starts() {
	export PHARMASPOT_FOLDER; PHARMASPOT_FOLDER=$(mktemp -d)
	"$@" & local app=$!
	SECONDS=0
	until [ -s "$PHARMASPOT_FOLDER/shop.db" ] || [ $SECONDS -gt 90 ] || ! kill -0 $app; do sleep 0.5; done
	echo "started after $SECONDS s"; ls -l "$PHARMASPOT_FOLDER"
	sleep 8
	if [ "$(uname)" = Darwin ]; then screencapture -x screenshots/mac.png; else import -window root screenshots/linux.png; fi
	kill -0 $app || { echo "::error::The app closed by itself"; exit 1; }
	[ -s "$PHARMASPOT_FOLDER/shop.db" ] || { echo "::error::The app made no shop"; exit 1; }
	kill $app
	echo "ok  the installed app starts and keeps running"
}

case "$(uname)" in
MINGW* | MSYS*)
	folder="$(cygpath "$LOCALAPPDATA")/PharmaSpot 2"
	MSYS_NO_PATHCONV=1 "$(ls "$installers"/*.exe)" /S
	MSYS_NO_PATHCONV=1 reg add 'HKLM\Software\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments' /v pharmaspot2.exe /d --remote-debugging-port=9341 /f
	node scripts/desktop.mjs "$folder/pharmaspot2.exe" screenshots/windows.png
	MSYS_NO_PATHCONV=1 "$folder/uninstall.exe" /S
	for _ in $(seq 30); do [ -e "$folder/pharmaspot2.exe" ] || break; sleep 1; done
	[ ! -e "$folder/pharmaspot2.exe" ] || { echo "::error::Uninstall left the app behind"; exit 1; }
	echo "ok  uninstalled"
	;;
Darwin)
	volume=$(hdiutil attach -nobrowse "$(ls "$installers"/*.dmg)" | sed -n 's/.*\(\/Volumes\/.*\)/\1/p' | tail -1)
	cp -R "$volume/PharmaSpot 2.app" "$TMPDIR/"
	lipo -info "$TMPDIR/PharmaSpot 2.app/Contents/MacOS/pharmaspot2"
	codesign --verify --deep "$TMPDIR/PharmaSpot 2.app"
	starts "$TMPDIR/PharmaSpot 2.app/Contents/MacOS/pharmaspot2"
	;;
Linux)
	sudo apt-get install -yq dbus-x11 imagemagick "./$(ls "$installers"/*.deb)"
	rpm -qpl "$installers"/*.rpm | grep -x /usr/bin/pharmaspot2
	export DISPLAY=:99
	Xvfb :99 -screen 0 1366x900x24 & sleep 2
	eval "$(dbus-launch --sh-syntax)" # a real desktop always has this; without it the web view waits
	starts pharmaspot2
	;;
esac
