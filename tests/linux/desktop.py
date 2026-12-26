"""Fiber's windows on Hyprland: their keys and what's in them."""

import json
import os
import pathlib
import socket
import subprocess
import time

ROOT = pathlib.Path(__file__).resolve().parents[2]
OUT = pathlib.Path(__file__).resolve().parent / "out"
PROFILE = OUT / "profile"
# Where it looks for other browsers' profiles.
CONFIG = OUT / "config"
DOWNLOADS = OUT / "downloads"
RUNTIME = pathlib.Path(f"/run/user/{os.getuid()}")
os.environ |= {
    "XDG_RUNTIME_DIR": str(RUNTIME),
    "WAYLAND_DISPLAY": "wayland-1",
    "HYPRLAND_INSTANCE_SIGNATURE": os.listdir(RUNTIME / "hypr")[0],
    "PROFILE": str(PROFILE),
    "XDG_CONFIG_HOME": str(CONFIG),
}
# The windows that asked for the focus, or got it.
wanted = []


def windows():
    clients = json.loads(subprocess.check_output(["hyprctl", "clients", "-j"]))
    return [c for c in clients if c["class"] == "fiber"]


def window():
    """The one last used."""
    return min(windows(), key=lambda c: c["focusHistoryID"], default=None)


def watch_windows():
    """Notes the windows that ask for the focus, or get it."""
    with socket.socket(socket.AF_UNIX) as events:
        signature = os.environ["HYPRLAND_INSTANCE_SIGNATURE"]
        events.connect(str(RUNTIME / "hypr" / signature / ".socket2.sock"))
        for line in events.makefile():
            what, _, address = line.strip().partition(">>")
            if what in ("urgent", "activewindowv2"):
                wanted.append(address)


def title():
    return (window() or {}).get("title", "")


def key(name, mods=""):
    shortcut = f'mods = "{mods}", key = "{name}", window = "address:{window()["address"]}"'
    subprocess.run(
        ["hyprctl", "dispatch", f"hl.dsp.send_shortcut({{ {shortcut} }})"],
        stdout=subprocess.DEVNULL,
    )
    time.sleep(0.06)


def type_text(text):
    names = {".": "period", "/": "slash", " ": "space"}
    for c in text:
        key("semicolon", "SHIFT") if c == ":" else key(names.get(c, c))


def shot(name):
    time.sleep(0.4)
    subprocess.run(["grim", OUT / f"{name}.png"])


def pixel(x, y):
    """The color `x` and `y` into the window, from its bottom right corner if they're below 0."""
    (left, top), (width, height) = window()["at"], window()["size"]
    at = f"{left + x % width},{top + y % height} 1x1"
    return tuple(subprocess.check_output(["grim", "-g", at, "-t", "ppm", "-"])[-3:])
