#!/usr/bin/env bash
# Installs the app like a customer and starts it. For the throwaway machines of CI, not for your own computer.
# Windows also sells something. Mac and Linux check that the app starts, keeps running and creates the shop.
set -euo pipefail
installers=$1
mkdir -p screenshots

starts() {
	export PHARMASPOT_FOLDER; PHARMASPOT_FOLDER=$(mktemp -d)
	"$@" & local app=$!
	for _ in $(seq 60); do [ -s "$PHARMASPOT_FOLDER/shop.db" ] && break; sleep 0.5; done
	[ -s "$PHARMASPOT_FOLDER/shop.db" ] || { echo "::error::No shop after 30 seconds"; exit 1; }
	sleep 8
	kill -0 $app || { echo "::error::The app closed by itself"; exit 1; }
	if [ "$(uname)" = Darwin ]; then screencapture -x screenshots/mac.png; else import -window root screenshots/linux.png; fi
	kill $app
	echo "ok  the installed app starts and keeps running"
}

case "$(uname)" in
MINGW* | MSYS*)
	folder="$(cygpath "$LOCALAPPDATA")/PharmaSpot 2"
	MSYS_NO_PATHCONV=1 "$(ls "$installers"/*.exe)" /S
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
	sudo apt-get install -yq imagemagick "./$(ls "$installers"/*.deb)"
	rpm -qpl "$installers"/*.rpm | grep -x /usr/bin/pharmaspot2
	export -f starts
	xvfb-run --auto-servernum --server-args="-screen 0 1366x900x24" bash -euc 'starts pharmaspot2'
	;;
esac
