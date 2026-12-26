"""What the browser tests share: their checks, and what Chrome says is open."""

import json
import time
import urllib.request

from web_pages import PORT

DEVTOOLS = 9333
# What didn't pass.
failed = []


def check(what, ok, detail=""):
    if not ok:
        failed.append(what)
    print("ok  " if ok else "FAIL", what, "" if ok else detail, flush=True)


def until(read, wanted, seconds=5):
    """What `read` gives once it's `wanted`, or after `seconds`."""
    end = time.monotonic() + seconds
    while (value := read()) != wanted and time.monotonic() < end:
        time.sleep(0.1)
    return value


def targets():
    try:
        with urllib.request.urlopen(f"http://127.0.0.1:{DEVTOOLS}/json") as reply:
            return json.load(reply)
    except OSError:
        return []


def pages():
    tabs = [target["url"] for target in targets() if target["type"] == "page"]
    return sorted(url.removeprefix(f"http://127.0.0.1:{PORT}/") for url in tabs)


def close_page(name):
    """As an extension would, with its tab in the background."""
    for tab in targets():
        if tab["url"].endswith("/" + name):
            urllib.request.urlopen(f"http://127.0.0.1:{DEVTOOLS}/json/close/{tab['id']}")
