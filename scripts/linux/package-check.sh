#!/bin/bash
# The Linux package on a clean system, as someone who installs it: run as root in a container of that system
# (.github/workflows/linux-packages.yml). Installs the package alone first, so that a dependency it forgot is missing here
# and not at a user's; starts HubDeck as an ordinary user, turns and presses a pretended deck, takes a picture of the window,
# updates it from a server on this machine, and takes the package off again.
#   package-check.sh <folder with new/ and next/ (next/latest.json, next/back.json)> <folder for pictures and logs>
set -u
pkg=$1 out=$2 bad=0
mkdir -p "$out"; chmod 777 "$out"
check() { if [ "$2" = 0 ]; then echo "PASS  $1${3:+: $3}"; else echo "FAIL  $1${3:+: $3}"; bad=$((bad + 1)); fi; }
. /etc/os-release
echo "== $PRETTY_NAME"
if command -v apt-get >/dev/null; then
    kind=deb file=$(ls "$pkg"/new/*.deb)
    export DEBIAN_FRONTEND=noninteractive
    apt-get update -qq >/dev/null
    install() { apt-get install -y -qq --no-install-recommends "$@"; }
    name=$(dpkg-deb -f "$file" Package)
    version() { dpkg-query -W -f '${Version}' "$name" 2>/dev/null; }
    files() { dpkg -L "$name"; }
    remove() { apt-get remove -y -qq "$name"; }
    tools="xvfb xauth curl imagemagick sudo dbus python3 procps x11-utils x11-xserver-utils udev pulseaudio pulseaudio-utils diffutils"
else
    kind=rpm file=$(ls "$pkg"/new/*.rpm)
    install() { dnf install -y -q --setopt=install_weak_deps=False "$@"; }
    name=$(rpm -qp --qf '%{NAME}' "$file")
    version() { rpm -q --qf '%{VERSION}' "$name" 2>/dev/null; }
    files() { rpm -ql "$name"; }
    remove() { dnf remove -y -q "$name"; }
    tools="xorg-x11-server-Xvfb xorg-x11-xauth curl ImageMagick sudo dbus-daemon python3 procps-ng xwininfo systemd-udev pulseaudio pulseaudio-utils diffutils"
fi
install "$file" > "$out/install.log" 2>&1
check "the package installs with what it asks for" $? "$name $(version)"
bin=$(files | grep '^/usr/bin/' | head -1)
missing=$(ldd "$bin" 2>&1 | grep 'not found')
[ -n "$bin" ] && [ -z "$missing" ]; check "every library is there" $? "$bin $missing"
files | grep -q '/udev/rules.d/70-masterhub.rules'; check "the rule for the deck came with it" $?
desktop=$(files | grep '\.desktop$' | head -1)
grep -q "^Exec=$(basename "$bin")" "$desktop"; check "it stands in the menu" $? "$(grep '^Name=' "$desktop")"
files | grep -q 'icons/hicolor/.*\.png'; check "with its icon" $?

install $tools > "$out/tools.log" 2>&1 || { tail -5 "$out/tools.log"; check "the tools of this check" 1; }
udevadm verify /usr/lib/udev/rules.d/70-masterhub.rules > "$out/udev.log" 2>&1; r=$?
if grep -qi 'unknown command\|unrecognized\|invalid' "$out/udev.log"; then echo "SKIP  udevadm here cannot check rules"; else check "udev reads the rule" $r "$(tail -1 "$out/udev.log")"; fi
useradd -m tester && echo 'tester ALL=(ALL) NOPASSWD: ALL' > /etc/sudoers.d/tester
cat > /tmp/as-user.sh <<'U'
#!/bin/bash
# as an ordinary user, in a desktop session of its own
bin=$1 out=$2 pkg=$3 kind=$4 name=$5 bad=0
check() { if [ "$2" = 0 ]; then echo "PASS  $1${3:+: $3}"; else echo "FAIL  $1${3:+: $3}"; bad=$((bad + 1)); fi; }
# the program as anyone starts it, with no deck: its window is drawn
"$bin" > "$out/plain.log" 2>&1 & p=$!
seen=1
for _ in $(seq 40); do sleep 1; xwininfo -root -tree 2>/dev/null | grep -q '"HubDeck".*[0-9][0-9][0-9]x' && { seen=0; break; }; done
for _ in $(seq 45); do
    sleep 1; import -window root "$out/window.png" 2>/dev/null
    colours=$(identify -format %k "$out/window.png" 2>/dev/null || echo 0)
    [ "$colours" -gt 200 ] && break
done
kill -0 $p 2>/dev/null; check "it starts and stays" $?
check "its window comes up" $seen
# KDE and GNOME find the icon of a window by its class (on Wayland the app id): the name of the .desktop file
desk=$(basename "$(ls /usr/share/applications/*ub?eck*.desktop | head -1)" .desktop)
xwininfo -root -tree 2>/dev/null | grep -q "(\"$desk\""; check "the window carries the name of its menu entry" $? "$desk; $(xwininfo -root -tree 2>/dev/null | grep -i -m1 -o "(\"hubdeck[^)]*)")"
[ "$colours" -gt 200 ]; check "and is not empty" $? "$colours colours"
timeout 20 "$bin" > "$out/second.log" 2>&1; r=$?; [ $r = 0 ] && kill -0 $p 2>/dev/null; check "a second start goes to the first one and ends" $? "it ended with $r"
pkill -x "$(basename "$bin")"; sleep 2; pkill -9 -x "$(basename "$bin")"
# a pretended deck
data=$HOME/test; mkdir -p "$data/profiles"
python3 - "$data" <<'P'
import json, sys
c = {"knobs.0": {"action": "core.nextPage", "params": {}, "look": {}}, "dial": {"action": "core.clock", "params": {}, "look": {}}}
for p, bg in (("", "#204060"), ("b/", "#602040")):
    for i in range(15):
        c[f"{p}keys.{i}"] = {"action": "core.text", "params": {"text": "x"}, "look": {"label": f"K{i}", "icon": "star", "bg": bg, "fg": "#ffffff"}}
json.dump({"id": "a", "name": "A", "apps": [], "pages": [{"id": "b", "name": "Music"}], "controls": c}, open(sys.argv[1] + "/profiles/a.json", "w"))
json.dump({"onboarded": True, "autoSwitch": False, "active": "a", "fallback": "a"}, open(sys.argv[1] + "/settings.json", "w"))
P
pulseaudio -n --daemonize=yes --exit-idle-time=-1 --load="module-null-sink sink_name=out" --load=module-native-protocol-unix > "$out/pulse.log" 2>&1
export HUBDECK_AUTOMATION=$data
"$bin" > "$out/deck.log" 2>&1 &
api() { curl -s -m 5 -X "$1" -H "Authorization: Bearer $(cat "$data/api-token")" -H 'Content-Type: application/json' "http://127.0.0.1:$(cat "$data/api-http-port")/api/$2" ${3:+-d "$3"}; }
up() { for _ in $(seq 60); do [ -f "$data/api-http-port" ] && api GET state 2>/dev/null | grep -q '"active":"a"' && return 0; sleep 1; done; return 1; }
up; check "with a pretended deck it answers" $?
sleep 5
pic() { api GET "deck/$1" | python3 -c 'import base64,json,sys; open(sys.argv[1],"wb").write(base64.b64decode(json.load(sys.stdin)["jpeg"]))' "$2" 2>/dev/null; }
pic keys "$out/keys-1.jpg"; pic dial "$out/dial-1.jpg"
api POST test/input '{"kind":"knobs","index":0,"gesture":"turn","value":1}' > /dev/null; sleep 1
api GET state | grep -q '"page":"b"'; check "a knob turns to the next page" $?
pic dial "$out/dial-2.jpg"; sleep 1; pic keys "$out/keys-2.jpg"
[ "$(stat -c %s "$out/keys-1.jpg" 2>/dev/null || echo 0)" -gt 3000 ] && ! cmp -s "$out/keys-1.jpg" "$out/keys-2.jpg"; check "the keys are drawn, and anew for the other page" $?
[ "$(stat -c %s "$out/dial-2.jpg" 2>/dev/null || echo 0)" -gt 2000 ] && ! cmp -s "$out/dial-1.jpg" "$out/dial-2.jpg"; check "the dial says the page" $?
# the doctor runs what a key runs and puts it back; a pretended deck's copy leaves the computer alone, so it goes without one
env -u HUBDECK_AUTOMATION "$bin" cli doctor > "$out/doctor.txt" 2>&1
for what in 'system volume' 'mute' 'microphone' 'installed apps' 'app icons' 'launch'; do
    line=$(grep -E "^ *(ok|FAIL|skip) +$what" "$out/doctor.txt" | head -1); echo "$line" | grep -q '^ *ok'; check "doctor: $what" $? "$(echo "$line" | sed -E "s/^ *(ok|FAIL|skip) +$what *//")"
done
# "Install and restart": the next version from a server on this machine, signed with the key this copy knows
( cd "$pkg/next" && exec python3 -m http.server 8765 --bind 127.0.0.1 ) > "$out/server.log" 2>&1 &
sleep 1
installed() { if [ "$kind" = deb ]; then dpkg-query -W -f '${Version}' "$name"; else rpm -q --qf '%{VERSION}' "$name"; fi 2>/dev/null; }
old=$(installed)
before=$(pgrep -o -x "$(basename "$bin")")
api POST test/update '{}' > /dev/null
# asked once more, dpkg may say nothing for a moment while it writes its list
r=1; for _ in $(seq 90); do case "$(installed)" in 99.0.0*) r=0; break ;; esac; sleep 1; done
check "Install and restart puts the next version in" $r "$(installed) $(grep -h 'the update:' "$out/deck.log" "$data"/logs/*.log 2>/dev/null | tail -1)"
for _ in $(seq 40); do now=$(pgrep -o -x "$(basename "$bin")"); [ -n "$now" ] && [ "$now" != "$before" ] && break; sleep 1; done
[ -n "$now" ] && [ "$now" != "$before" ] && up; check "and it is back, with the deck" $? "process $before, then $now"
[ $r = 0 ] || echo "      (going back says nothing: the next version never came)"
before=$now
api POST test/update "{\"back\": \"$old\", \"from\": \"http://127.0.0.1:8765/back.json\"}" > /dev/null
r=1; for _ in $(seq 60); do case "$(installed)" in "$old"*) r=0; break ;; esac; sleep 1; done
check "Go back brings the older version" $r "$(installed) $(grep -h 'the update:' "$out/deck.log" "$data"/logs/*.log 2>/dev/null | tail -1)"
for _ in $(seq 40); do now=$(pgrep -o -x "$(basename "$bin")"); [ -n "$now" ] && [ "$now" != "$before" ] && break; sleep 1; done
[ -n "$now" ] && [ "$now" != "$before" ] && up; check "and that one is back, too" $? "process $before, then $now"
cp "$data"/logs/*.log "$out/" 2>/dev/null
grep -l panicked "$data"/logs/*.log "$out"/*.log > /dev/null 2>&1 && r=1 || r=0; check "no panic in the logs" $r
pkill -9 -x "$(basename "$bin")"
exit $bad
U
chmod +x /tmp/as-user.sh
# -noreset: without it Xvfb starts itself anew when its last program leaves, which is HubDeck restarting after an update
sudo -u tester -H timeout 420 dbus-run-session -- xvfb-run -a -s '-screen 0 1400x900x24 -noreset' /tmp/as-user.sh "$bin" "$out" "$pkg" "$kind" "$name"
r=$?; [ $r = 0 ] || bad=$((bad + r)); [ $r -lt 100 ] || echo "FAIL  the walk as a user ended by itself ($r)"
rule=$(files | grep 70-masterhub.rules)
remove > "$out/remove.log" 2>&1; [ ! -e "$bin" ] && [ ! -e "$rule" ]; check "taken off, it leaves neither the program nor the rule" $?
echo "== $PRETTY_NAME: $bad failed"
exit $bad
