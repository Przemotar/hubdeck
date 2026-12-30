"""Lamps that are not there, for trying `lamps.rs` without one: an Elgato Key Light (HTTP), a Philips Hue bridge (HTTPS with a
certificate of its own, as a real one has) and a Govee lamp (UDP), all on this computer and nowhere else. Written from the
documents named in `lamps.rs`; no real lamp was at hand.

    python scripts/device/lamps-standin.py [seconds]      # prints every command as one line of JSON

The ports are the ones `lamps.rs` tests expect: 19123 (Elgato), 18443 (Hue), 14003 (Govee). The bridge's button is pressed
two seconds after the start."""
import json, socket, ssl, subprocess, sys, tempfile, threading, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

began = time.time()
light = {"on": 1, "brightness": 20, "temperature": 213}
room = {"on": {"on": True}, "dimming": {"brightness": 40.0}}


def say(lamp, what):
    print(json.dumps({"at": round(time.time() - began, 2), "lamp": lamp, "got": what}), flush=True)


class Http(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def reply(self, v, code=200):
        b = json.dumps(v).encode()
        self.send_response(code)
        self.send_header("Content-Length", str(len(b)))
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(b)

    def body(self):
        return json.loads(self.rfile.read(int(self.headers.get("Content-Length") or 0)) or b"null")


class Elgato(Http):
    def do_GET(self):
        self.reply({"numberOfLights": 1, "lights": [light]})

    def do_PUT(self):
        b = self.body()
        say("elgato", b)
        light.update(b["lights"][0])
        self.reply({"numberOfLights": 1, "lights": [light]})


class Hue(Http):
    def do_POST(self):
        self.body()
        pressed = time.time() - began > 2
        self.reply([{"success": {"username": "stand-in-key", "clientkey": "00"}}] if pressed else [{"error": {"type": 101, "address": "", "description": "link button not pressed"}}])

    def known(self):
        ok = self.headers.get("hue-application-key") == "stand-in-key"
        if not ok:
            self.reply({"errors": [{"description": "forbidden"}]}, 403)
        return ok

    def do_GET(self):
        if self.known():
            what = self.path.rsplit("/", 1)[-1]
            lists = {"room": [{"id": "r1", "metadata": {"name": "Living room"}, "services": [{"rid": "g1", "rtype": "grouped_light"}]}], "light": [{"id": "l1", "metadata": {"name": "Desk"}}]}
            self.reply({"errors": [], "data": lists.get(what, [room])})

    def do_PUT(self):
        if self.known():
            b = self.body()
            say("hue", b)
            room.update({k: v for k, v in b.items() if k in room})
            self.reply({"errors": [], "data": [{"rid": "g1", "rtype": "grouped_light"}]})


def govee():
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    s.bind(("127.0.0.1", 14003))
    while True:
        b, who = s.recvfrom(4096)
        m = json.loads(b)["msg"]
        if m["cmd"] == "devStatus":
            s.sendto(json.dumps({"msg": {"cmd": "devStatus", "data": {"onOff": 1, "brightness": 30, "color": {"r": 255, "g": 0, "b": 0}, "colorTemInKelvin": 0}}}).encode(), who)
        else:
            say("govee", m)


def certificate():
    d = Path(tempfile.mkdtemp())
    key, crt = d / "k.pem", d / "c.pem"
    # named for the bridge's number, not for an address: as a real bridge's is
    subprocess.run(["openssl", "req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1", "-nodes", "-days", "2", "-subj", "/C=NL/O=Philips Hue/CN=ecb5fafffe000000", "-keyout", str(key), "-out", str(crt)], check=True, capture_output=True)
    return str(crt), str(key)


servers = [ThreadingHTTPServer(("127.0.0.1", 19123), Elgato), ThreadingHTTPServer(("127.0.0.1", 18443), Hue)]
tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
tls.load_cert_chain(*certificate())
servers[1].socket = tls.wrap_socket(servers[1].socket, server_side=True)
for run in [s.serve_forever for s in servers] + [govee]:
    threading.Thread(target=run, daemon=True).start()
print("ready", flush=True)
time.sleep(float(sys.argv[1]) if len(sys.argv) > 1 else 60)
