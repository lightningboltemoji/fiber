"""The pages the tests open, and what they tell of themselves."""

import base64
import collections
import http.server
import threading
import time

PORT = 8123
# The field puts what's typed in the title, so the page's keys can be checked, and the page tells
# how big it is, and each time that it's shown.
PAGE = """<!doctype html><title>{0} page</title>
<style>body {{ font: 40px sans-serif; margin: 0; height: 100vh; color: white;
  background: repeating-linear-gradient(45deg, #174, #174 60px, #36c 60px, #36c 120px) }}
  input {{ font: inherit }}</style>
<h1>{0} page</h1><input autofocus oninput="document.title = value">
<p><a href="/second" {1}>second</a>
<script>(onresize = () => fetch("/width" + location.pathname + "/" + innerWidth + "x" + innerHeight))()
document.onvisibilitychange = () => document.hidden || fetch("/shown" + location.pathname)</script>
"""
# Each key has the page ask something, and the title says what the answer was.
ASK = """<!doctype html><title>Ask page</title>
<style>body { font: 40px sans-serif; margin: 0; height: 100vh; color: white;
  background: repeating-linear-gradient(45deg, #174, #174 60px, #36c 60px, #36c 120px) }</style>
<h1>Ask page</h1>
<script>
const told = (answer) => document.title = "told " + answer;
const asks = {
  c: () => told(confirm("Is it?")),
  p: () => told(prompt("What is it called?", "old")),
  n: () => Notification.requestPermission().then(told),
  g: () => navigator.geolocation.getCurrentPosition(() => told("where"), (e) => told(e.code)),
  m: () => location = "fibertest:page",
  u: () => { onbeforeunload = (event) => event.preventDefault(); told("ready"); },
};
onkeydown = (event) => asks[event.key]?.();
</script>
"""
# A link to click anywhere, which asks for a tab of its own.
OUT_LINK = """<!doctype html><title>Out page</title>
<style>body { font: 40px sans-serif; background: #a33; margin: 0 }
  a { position: fixed; inset: 0; color: white }</style>
<a href="/words" target="_blank">out</a>
"""
# In stripes, but green once it's much narrower than it was to begin with.
FITS = """<!doctype html><title>Fits page</title>
<style>html { height: 100%; background: repeating-linear-gradient(90deg, #000, #000 20px, #fff 20px, #fff 40px) }
  .narrow { background: #174 }</style>
<script>
const first = innerWidth;
onresize = () => document.documentElement.className = innerWidth < first * 0.8 ? "narrow" : "";
</script>
"""
# Goes in full screen once it's clicked, and says how wide it is.
FULL = """<!doctype html><title>Full page</title><body style="margin: 0; background: #362">
<script>
onclick = () => document.documentElement.requestFullscreen();
(onresize = () => document.title = "Full " + innerWidth)();
</script>
"""
# Says which of its words is selected.
WORDS = """<!doctype html><title>Words page</title>
<style>body { font: 40px sans-serif }</style>
<p>One fiber.<p>Two Fibers.<p>And a third fiber.
<script>
onkeydown = (event) => {
  if (event.key != "s") return;
  const at = getSelection().anchorNode?.parentElement;
  document.title = "at " + ([...document.querySelectorAll("p")].indexOf(at) + 1);
};
</script>
"""
# On the slow page, which is a link from there down.
LINK = 'style="position: fixed; inset: 60% 0 0 0"'
# Which says how the desktop would have it look.
LOOKS = """<!doctype html><script>
const [dark, still] = ["(prefers-color-scheme: dark)", "(prefers-reduced-motion)"].map((query) => matchMedia(query));
const tell = () => document.title = (dark.matches ? "Dark" : "Light") + (still.matches ? " and still" : "");
dark.onchange = still.onchange = tell;
tell();
</script>"""

# Which plays a quiet tone once it's clicked.
SOUND = """<!doctype html><title>Sound page</title><body style="margin: 0; background: white"><div title="A tooltip" style="margin: 250px 300px; width: 300px; height: 200px"></div><script>
const rate = 48000, count = rate * 12, bytes = new DataView(new ArrayBuffer(44 + 2 * count));
const words = (at, text) => [...text].forEach((c, i) => bytes.setUint8(at + i, c.charCodeAt()));
words(0, "RIFF"); words(8, "WAVEfmt "); words(36, "data");
[[4, 36 + 2 * count], [16, 16], [24, rate], [28, 2 * rate], [40, 2 * count]].forEach(([at, n]) => bytes.setUint32(at, n, true));
[[20, 1], [22, 1], [32, 2], [34, 16]].forEach(([at, n]) => bytes.setUint16(at, n, true));
for (let i = 0; i < count; i++) bytes.setInt16(44 + 2 * i, 30 * Math.sin(i / 20), true);
const sound = new Audio(URL.createObjectURL(new Blob([bytes], {type: "audio/wav"})));
onclick = () => sound.play().then(() => document.title = "Playing");
</script>"""

# Which takes its time over every scroll.
WHEEL = """<!doctype html><title>Slow wheel</title><h1>Slow wheel</h1><script>
addEventListener("wheel", () => { const from = performance.now(); while (performance.now() - from < 200); }, {passive: false});
</script>"""

# Says what's dropped on its lower half.
DRAG = """<!doctype html><title>Drag page</title>
<style>body { font: 40px sans-serif } div { position: fixed; inset: 50% 0 0 0; background: #8cf }</style>
<a href="/second">a link to drag</a>
<div ondragover="event.preventDefault()" ondrop="drop_on(event)">drop here</div>
<script>
const drop_on = (event) => {
  event.preventDefault();
  const files = [...event.dataTransfer.files].map((file) => file.name + " " + file.size);
  document.title = "got " + (files.join() || event.dataTransfer.getData("text/plain"));
};
</script>
"""
KEYS = """<!doctype html><title>Keys page</title>
<script>
onkeydown = (event) => {
  if (!(event.ctrlKey || event.metaKey) || ["Control", "Meta"].includes(event.key)) return;
  event.preventDefault();
  document.title = "got " + event.key;
};
</script>
"""
# Says how many frames it's given a second, by the time most are apart.
FRAMES = """<!doctype html><title>Frames page</title><p>
<script>
const times = [], p = document.querySelector("p");
requestAnimationFrame(function frame(time) {
  p.textContent = times.push(time);
  if (times.length < 200) return requestAnimationFrame(frame);
  const gaps = times.slice(-150).map((time, i, late) => time - late[i - 1]).slice(1).sort((a, b) => a - b);
  document.title = "Frames " + Math.round(1000 / gaps[gaps.length >> 1]);
});
</script>
"""
SECRET = "Basic " + base64.b64encode(b"ada:love lace").decode()
# By page, as each says.
widths, heights = {}, {}
# How many times each was.
shown = collections.Counter()
# Until when a slow file stops halfway.
let_go = threading.Event()


# Orange as it comes, and then blue.
DUSK = """<!doctype html><title>Day page</title>
<style>html { height: 100%; background: #fc6 } .dusk { background: #36c }</style>
<script>setTimeout(() => { document.documentElement.className = "dusk"; document.title = "Dusk page" }, 900)</script>
"""


class Pages(http.server.BaseHTTPRequestHandler):
    def send_file(self, name):
        half = b"x" * 2_000_000
        self.send_response(200)
        self.send_header("Content-Type", "application/octet-stream")
        self.send_header("Content-Disposition", f'attachment; filename="{name}"')
        self.send_header("Content-Length", str(2 * len(half)))
        self.end_headers()
        try:
            self.wfile.write(half)
            self.wfile.flush()
            if name.startswith("slow"):
                let_go.wait(60)
            self.wfile.write(half)
        except OSError:
            pass

    def do_GET(self):
        name = self.path.strip("/") or "root"
        if name.startswith("file/"):
            self.send_file(name.removeprefix("file/"))
            return
        if name.startswith("width/"):
            page, width = name.split("/")[-2:]
            widths[page], heights[page] = map(int, width.split("x"))
            name = "favicon"
        if name.startswith("shown/"):
            shown[name.removeprefix("shown/")] += 1
            name = "favicon"
        if name == "secret" and self.headers.get("Authorization") != SECRET:
            self.send_response(401)
            self.send_header("WWW-Authenticate", 'Basic realm="Pages"')
            self.end_headers()
            return
        self.send_response(404 if "favicon" in name else 200)
        if name == "cookie":
            had = self.headers.get("Cookie", "none")
            self.send_header("Set-Cookie", "flavor=oat; Max-Age=1000000")
            self.send_header("Content-Type", "text/html")
            self.end_headers()
            self.wfile.write(f"<!doctype html><title>had {had}</title>".encode())
            return
        if name == "late":
            # Nothing at all of it for a while.
            time.sleep(1.5)
        self.send_header("Content-Type", "text/html")
        self.end_headers()
        if page := {"ask": ASK, "words": WORDS, "out": OUT_LINK, "keys": KEYS, "drag": DRAG, "wheel": WHEEL, "sound": SOUND, "looks": LOOKS, "full": FULL, "frames": FRAMES, "dusk": DUSK, "fits": FITS}.get(name):
            self.wfile.write(page.encode())
            return
        self.wfile.write(PAGE.format(name.capitalize(), LINK if name == "slow" else "").encode())
        if name == "slow":
            self.wfile.flush()
            time.sleep(3)

    def log_message(self, *args):
        pass


def serve():
    server = http.server.ThreadingHTTPServer(("127.0.0.1", PORT), Pages)
    threading.Thread(target=server.serve_forever, daemon=True).start()
