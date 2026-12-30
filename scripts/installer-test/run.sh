# Installs one kind of installer from dl/ on a clean machine and tests the installed app.
set -euo pipefail
version=$(node -p "require('./package.json').version")
kind=$1; mkdir -p smoke-out
f() { find dl -name "$1" | head -1; }
setup() { echo "Installing $1"; "$1" --silent; for i in $(seq 60); do [ -f "$LOCALAPPDATA/PharmaSpot/$2/PharmaSpot.exe" ] && break; sleep 1; done; sleep 8; ls -la "$LOCALAPPDATA/PharmaSpot"; taskkill //F //IM PharmaSpot.exe 2>/dev/null || true; sleep 2; }
case $kind in
setup)
  setup "$(f '*etup.exe')" app-$version
  find "$USERPROFILE/Desktop" "$APPDATA/Microsoft/Windows/Start Menu" -iname '*pharma*' | sed 's/^/shortcut: /'
  node scripts/installer-test/smoke.js full "$LOCALAPPDATA/PharmaSpot/app-$version/PharmaSpot.exe"
  echo "Uninstalling"; "$LOCALAPPDATA/PharmaSpot/Update.exe" --uninstall -s || true; sleep 8
  [ ! -f "$LOCALAPPDATA/PharmaSpot/app-$version/PharmaSpot.exe" ] && echo "PASS app removed" || echo "NOTE app files remain"
  ls "$APPDATA/PharmaSpot/server/databases" && echo "PASS shop data kept after uninstall" ;;
msi)
  m=$(cygpath -w "$(f '*.msi')"); MSYS_NO_PATHCONV=1 msiexec /i "$m" /qn /norestart /l*v msi.log || { iconv -f utf-16 -t utf-8 msi.log | tail -40; exit 1; }
  find "/c/Program Files" "/c/Program Files (x86)" "$LOCALAPPDATA" -name 'PharmaSpot.exe' 2>/dev/null | tee found.txt
  exe=$(grep -E 'app-' found.txt | head -1 || true); exe=${exe:-$(head -1 found.txt)}; node scripts/installer-test/smoke.js full "$exe" ;;
upgrade)
  gh release download v1.5.3 -R "$GITHUB_REPOSITORY" -p '*Setup.exe' -D old
  setup "$(ls old/*Setup.exe)" app-1.5.3
  node scripts/installer-test/smoke.js seed "$LOCALAPPDATA/PharmaSpot/app-1.5.3/PharmaSpot.exe"; taskkill //F //IM PharmaSpot.exe 2>/dev/null || true
  setup "$(f '*etup.exe')" app-$version
  node scripts/installer-test/smoke.js upgraded "$LOCALAPPDATA/PharmaSpot/app-$version/PharmaSpot.exe" ;;
dmg)
  gh release download v1.5.3 -R "$GITHUB_REPOSITORY" -p '*.dmg' -D old; hdiutil attach old/*.dmg -mountpoint /tmp/old -nobrowse -quiet; codesign --verify --deep --strict /tmp/old/PharmaSpot.app 2>&1 | sed 's/^/gatekeeper 1.5.3: /' || true
  hdiutil attach "$(f '*.dmg')" -mountpoint /tmp/ps -nobrowse -quiet; ls -la /tmp/ps; cp -R /tmp/ps/PharmaSpot.app /Applications/
  codesign --verify --deep --strict -v /Applications/PharmaSpot.app 2>&1 | sed 's/^/gatekeeper verify: /'
  codesign -dv /Applications/PharmaSpot.app 2>&1 | head -8 || true; spctl -a -vv /Applications/PharmaSpot.app 2>&1 | sed 's/^/gatekeeper: /' || true
  node scripts/installer-test/smoke.js full /Applications/PharmaSpot.app/Contents/MacOS/PharmaSpot ;;
deb|network)
  sudo apt-get update -q; sudo apt-get install -yq xvfb "./$(f '*.deb')"
  dpkg -L pharmaspot | grep -E 'bin/|chrome-sandbox|\.desktop'; ls -la "$(dpkg -L pharmaspot | grep chrome-sandbox)"
  exe=$(dpkg -L pharmaspot | grep -E '^/usr/bin/' | head -1)
  if [ $kind = deb ]; then xvfb-run -a node scripts/installer-test/smoke.js full "$exe"; exit; fi
  # Two separate computers: the till gets its own network, joined by a cable.
  sudo ip netns add till; sudo ip link add shop0 type veth peer name till0; sudo ip link set till0 netns till
  sudo ip addr add 10.9.0.1/24 dev shop0; sudo ip link set shop0 up
  sudo ip netns exec till ip addr add 10.9.0.2/24 dev till0; sudo ip netns exec till ip link set till0 up; sudo ip netns exec till ip link set lo up
  Xvfb :77 -screen 0 1400x900x24 >/dev/null 2>&1 & Xvfb :78 -screen 0 1400x900x24 >/dev/null 2>&1 & sleep 2
  export SERVER_IP=10.9.0.1; mkdir -p "$HOME/a" "$HOME/b"
  DISPLAY=:77 XDG_CONFIG_HOME=$HOME/a node scripts/installer-test/smoke.js server "$exe" > server.txt 2>&1 & s=$!
  for i in $(seq 120); do [ -f smoke-out/server-ready ] && break; kill -0 $s 2>/dev/null || break; sleep 1; done
  c=0; [ -f smoke-out/server-ready ] && { sudo ip netns exec till sudo -u "$USER" env PATH="$PATH" HOME="$HOME" DISPLAY=:78 XDG_CONFIG_HOME="$HOME/b" SERVER_IP=$SERVER_IP "$(which node)" scripts/installer-test/smoke.js client "$exe" || c=1; } || c=1
  [ $c = 0 ] || touch smoke-out/client-done
  wait $s || c=1; echo "=== SERVER"; cat server.txt; exit $c ;;
rpm)
  dnf install -y "./$(f '*.rpm')" 2>&1 | tail -4; exe=$(rpm -ql PharmaSpot 2>/dev/null | grep -E '^/usr/bin/' | head -1 || true); exe=${exe:-$(ls /usr/bin/*harma* | head -1)}; echo "exe $exe"
  # Containers run as root, where Chromium needs this flag.
  APP_ARGS=--no-sandbox xvfb-run -a node scripts/installer-test/smoke.js full "$exe" ;;
esac
