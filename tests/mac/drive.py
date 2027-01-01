"""Fiber's windows on the Mac, by `drive` (the VM's tool for its screen, keys and mouse): their keys
and what's in them, as accessibility tells it."""

import json
import pathlib
import re
import shutil
import subprocess
import time

from checks import DEVTOOLS, pages, until
from web_pages import PORT

HERE = pathlib.Path(__file__).resolve().parent
APP = HERE.parents[1] / "Fiber.app"
OUT = HERE / "out"
PROFILE = OUT / "profile"
DOWNLOADS = OUT / "downloads"
FIBER = "zip.tanner.fiber"


def drive(*args):
    return subprocess.run(["drive", *map(str, args)], capture_output=True, text=True, timeout=30)


def start(*names, keep=False):
    """Opens Fiber on those pages, with a new profile unless it's to `keep` the last one."""
    drive("quit", FIBER, "--force")
    if not keep:
        shutil.rmtree(PROFILE, ignore_errors=True)
        shutil.rmtree(DOWNLOADS, ignore_errors=True)
        DOWNLOADS.mkdir()
        (PROFILE / "Default").mkdir(parents=True)
        download = {"prompt_for_download": False, "default_directory": str(DOWNLOADS)}
        (PROFILE / "Default/Preferences").write_text(json.dumps({"download": download}))
    flags = [f"--user-data-dir={PROFILE}", f"--remote-debugging-port={DEVTOOLS}"]
    flags += ["--no-first-run", "--no-default-browser-check", "--use-mock-keychain"]
    # It copies the app at each launch, and a killed one leaves its copy.
    flags.append("--disable-features=MacAppCodeSignClone")
    flags.append(f"--load-extension={HERE.parent / 'extension'}")
    drive("launch", APP, "--", *flags, *(f"http://127.0.0.1:{PORT}/{name}" for name in names))
    drive("front", FIBER)
    if names:
        until(lambda: set(names) <= set(pages()), True)
    time.sleep(1)


def stop(signal):
    subprocess.run(["pkill", f"-{signal}", "-f", f"MacOS/Fiber .*{PROFILE}"])
    until(lambda: windows(), [])


def key(name, wait=0.4):
    drive("key", name)
    time.sleep(wait)


def hold(name, modifier, seconds):
    script = f'''tell application "System Events"
      key down {modifier}
      key down "{name}"
      delay {seconds}
      key up "{name}"
      key up {modifier}
    end tell'''
    subprocess.run(["osascript", "-e", script], capture_output=True)


def tap(name, modifier, wait=0.8):
    """With the modifier pressed and let go of itself, which `drive key` only says is down."""
    hold(name, modifier, 0)
    time.sleep(wait)


def type_text(text, wait=0.4):
    drive("type", text)
    time.sleep(wait)


def in_omnibar():
    return has('AXTextField desc="Search or enter address"')


def go_to(name, by="cmd+l"):
    key(by, 0.6)
    type_text(f"127.0.0.1:{PORT}/{name}")
    key("return", 1)


def shows():
    """What's in the front window, as accessibility has it."""
    return drive("tree", FIBER).stdout


def has(*texts):
    said = shows()
    return all(text in said for text in texts)


def press(text, role="AXButton", wait=0.7):
    pressed = drive("press", FIBER, text, "--role", role).returncode == 0
    time.sleep(wait)
    return pressed


def click(text, *flags, role="AXButton", wait=0.7):
    line = drive("find", FIBER, text, "--role", role).stdout
    at = re.search(r"\[(-?\d+),(-?\d+) (\d+)x(\d+)\]", line)
    if not at:
        return False
    x, y, width, height = map(int, at.groups())
    click_at(x + width // 2, y + height // 2, *flags, wait=wait)
    return True


def click_tab(name, *flags):
    """In the list or the pins, whose names go on after the tab's title. Its page's card has only that,
    and would be found first."""
    return click(f"{name}, ", *flags)


def click_at(x, y, *flags, wait=0.7):
    drive("click", f"{x},{y}", *flags)
    time.sleep(wait)


def fingers(dx, dy, wait=1.2):
    """Two of them on a touchpad, from where the pointer is."""
    subprocess.run([HERE / "out/fingers", str(dx), str(dy)], timeout=10)
    time.sleep(wait)


def windows():
    """Each one's title and frame, the front one first."""
    line = re.compile(r'\d+  Fiber  pid \d+  layer 0  \[(-?\d+),(-?\d+) (\d+)x(\d+)\]  "(.*)"')
    found = map(line.match, drive("windows").stdout.splitlines())
    return [(at[5], tuple(map(int, at.groups()[:4]))) for at in found if at and int(at[3]) > 600]


def title():
    front = windows()
    return front[0][0] if front else ""


def running():
    found = subprocess.run(["pgrep", "-f", f"MacOS/Fiber .*{PROFILE}"], capture_output=True)
    return found.returncode == 0


def shot(name, area=FIBER):
    with open(OUT / f"{name}.png", "wb") as file:
        # It fails if the app has no window on screen.
        subprocess.run(["drive", "shot", area], stdout=file, stderr=subprocess.DEVNULL, check=True)


def look_same(one, other):
    """Whether two pictures do, but for how the glass rounds its colors, which differs by a level or two
    from one time to the next."""

    def colors(name):
        bitmap = OUT / f"{name}.bmp"
        convert = ["sips", "-s", "format", "bmp", OUT / f"{name}.png", "--out", bitmap]
        subprocess.run(convert, capture_output=True, check=True)
        return bitmap.read_bytes()

    one, other = colors(one), colors(other)
    return len(one) == len(other) and all(abs(a - b) <= 4 for a, b in zip(one, other))
