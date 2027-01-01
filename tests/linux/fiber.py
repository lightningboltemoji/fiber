#!/usr/bin/env python3
"""Drives out/Release's Fiber on Hyprland, with its keys and a mouse, and checks what Chrome says
is open. It takes over the keyboard and mouse. Pictures and logs go to out/, with the profile.

Usage: make test-linux ONLY="part...", each a `go_` below, or else it's all of it.
"""

import hashlib
import json
import os
import pathlib
import shutil
import signal
import statistics
import subprocess
import sys
import threading
import time
import urllib.request

try:
    import gi
except ImportError:
    gi = None

import motion
from checks import DEVTOOLS, check, close_page, failed, pages, until
from desktop import CONFIG, DOWNLOADS, OUT, PROFILE, ROOT
from desktop import key, pixel, shot, title, type_text, wanted, watch_windows, window, windows
from input_method import InputMethod
from keyboard import Keyboard
from pointer import MIDDLE, RIGHT, Pointer
from portal import Portal
from web_pages import PORT, heights, let_go, serve, shown, widths

# By name, in the order they run.
parts = {}
NEED_GI = ["screen-reader", "appearance"]


def part(run):
    parts[run.__name__.removeprefix("go_").replace("_", "-")] = run
    return run


@part
def go_omnibar(pointer):
    """With only the tab hix."""
    key("t", "CTRL")
    time.sleep(0.5)
    type_text(f"127.0.0.1:{PORT}/second")
    key("Return")
    until(title, "Second page")
    (left, top), (width, height) = window()["at"], window()["size"]
    # Its panel is a fifth of the way down, with rows 38 high below the field.
    row = lambda i: top + round(height * 0.2) + 6 + 57 + 6 + 38 * i + 19

    key("l", "CTRL")
    type_text("firs")
    time.sleep(0.6)
    shot("28-parts")
    pointer.click(left + width / 2 - 200, row(1), MIDDLE)
    both = ["first", "first", "second"]
    check("a middle click opens a suggestion in a tab", until(pages, both) == both, pages())
    check("behind this one", title() == "Second page", title())
    close_page("first")
    until(pages, ["second"])
    key("t", "CTRL")
    time.sleep(0.5)
    type_text(f"127.0.0.1:{PORT}/first")
    key("Return")
    until(title, "First page")

    key("l", "CTRL")
    type_text("secon")
    time.sleep(0.6)
    shot("29-switch")
    key("Tab")
    key("Tab")
    time.sleep(0.2)
    shot("30-switch-selected")
    key("Return")
    check("one that's open can be switched to", until(title, "Second page") == "Second page", title())
    check("which opens nothing", pages() == ["first", "second"], pages())

    key("l", "CTRL")
    type_text("firs")
    time.sleep(0.6)
    shot("31-to-remove")
    # Within the panel only while it has two rows.
    lowest = lambda: pixel(width // 2, round(height * 0.2) + 181 - 12)
    before = lowest()
    key("Delete", "SHIFT")
    time.sleep(0.5)
    shot("32-removed")
    after = lowest()
    changes = max(abs(a - b) for a, b in zip(before, after))
    check("Shift+Delete removes one", changes > 12, (before, after))
    key("Escape")
    key("w", "CTRL")
    until(pages, ["first"])
    type_text("hix")
    until(title, "hix")


@part
def go_page(pointer):
    """With only the tab hix."""
    blue = (0x3D, 0x8B, 0xFF)
    is_bar = lambda: all(abs(a - b) < 16 for a, b in zip(pixel(24, 1), blue))
    check("no load bar over a page that's loaded", not is_bar())
    key("t", "CTRL")
    time.sleep(0.5)
    type_text(f"127.0.0.1:{PORT}/slow")
    key("Return")
    check("a slow page has one", until(is_bar, True, 2.5))
    shot("25-loading")
    check("until it's loaded", not until(is_bar, False))

    (left, top), (width, height) = window()["at"], window()["size"]
    corners = lambda: (pixel(24, -24), pixel(-25, -24))
    pointer.move(left + width / 2, top + height * 0.3)
    time.sleep(0.5)
    before = corners()
    pointer.move(left + width / 2, top + height * 0.8)
    time.sleep(0.6)
    now = corners()
    same = lambda one, other: all(abs(a - b) < 6 for a, b in zip(one, other))
    is_left = not same(now[0], before[0]) and same(now[1], before[1])
    check("a link's URL shows in the left corner", is_left, (before, now))
    shot("26-link")
    pointer.move(left + 60, top + height - 20)
    time.sleep(0.6)
    now = corners()
    check("or the right, out of the pointer's way", not same(now[1], before[1]), now)
    shot("27-link-right")
    pointer.move(left + width / 2, top + height * 0.3)
    goes = lambda: all(same(*pair) for pair in zip(corners(), before))
    check("and goes", until(goes, True), (before, corners()))
    key("w", "CTRL")
    until(pages, ["first"])


def downloads_at(count):
    """Where the downloads are with one tab and two pins: their capsule, and with it open their
    list's buttons and those of its rows, by which it is from the right."""
    x, y = place(1, 2, what="downloads")
    right, bottom = x + 286, y + 28
    top = bottom - 40 - 20 - 54 * min(count, 6) + 2

    def at(row=None, button=None, all=False, clear=False):
        if row is not None:
            across = right - 200 if button is None else right - 32 - 28 * button
            return across, top + 10 + 54 * row + 26
        if all or clear:
            return right - 360 + (43 if all else 108), bottom - 20
        return x, y

    return at


def download(name):
    key("l", "CTRL")
    type_text(f"127.0.0.1:{PORT}/file/{name}")
    key("Return")


@part
def go_downloads(pointer):
    """With only the tab hix."""
    files = lambda: sorted(file.name for file in DOWNLOADS.glob("*"))
    going = lambda: len([name for name in files() if name.endswith(".crdownload")])
    whole = lambda *names: until(lambda: [n for n in files() if ".crd" not in n], [*names], 8)
    download("done.pdf")
    check("a file downloads", whole("done.pdf") == ["done.pdf"], files())
    download("slow.iso")
    download("slow.zip")
    check("two more start", until(going, 2) == 2, files())
    time.sleep(1)
    open_tabs(1)
    shot("29-downloads")
    at = downloads_at(3)
    pointer.click(*at())
    time.sleep(0.6)
    shot("30-downloads-open")
    pointer.click(*at(row=0, button=0))
    check("a row's button cancels one", until(going, 1) == 1, files())
    time.sleep(0.6)
    # It goes after the other, being done with.
    pointer.click(*at(row=1, button=1))
    check("and gets it again", until(going, 2) == 2, files())
    key("Escape")
    key("Escape")
    type_text("d")
    check("Escape closes the list and then the tabs", until(title, "hixd") == "hixd", title())
    key("BackSpace")
    until(title, "hix")

    key("w", "CTRL|SHIFT")
    time.sleep(1.5)
    shot("31-downloads-closing")
    check("closing the window waits for its downloads", len(windows()) == 1)
    key("Escape")
    time.sleep(0.5)
    type_text("d")
    check("or doesn't", until(title, "hixd") == "hixd", title())
    check("and opens no page of Chrome's", pages() == ["first"], pages())
    key("BackSpace")
    let_go.set()
    names = ["done.pdf", "slow.iso", "slow.zip"]
    check("and they finish", whole(*names) == names, files())
    open_tabs(1)
    at = downloads_at(4)
    pointer.click(*at())
    time.sleep(0.6)
    shot("32-downloads-finished")
    pointer.click(*at(all=True))
    page = ["chrome://downloads/", "first"]
    check("Show all opens Chrome's page", until(pages, page) == page, pages())
    key("w", "CTRL")
    until(pages, ["first"])
    open_tabs(1)
    pointer.click(*at())
    time.sleep(0.6)
    pointer.click(*at(clear=True))
    time.sleep(0.6)
    shot("33-downloads-cleared")
    key("Escape")
    type_text("d")
    check("and Clear takes them all off", until(title, "hixd") == "hixd", title())
    key("BackSpace")
    until(title, "hix")


def blue_button():
    """The middle of the tinted one, or None. The page has another blue."""
    (left, top), (width, height) = window()["at"], window()["size"]
    size = f"{left},{top} {width}x{height}"
    data = subprocess.check_output(["grim", "-s", "1", "-g", size, "-t", "ppm", "-"])
    _, across, down, _ = data[:32].split()[:4]
    across, pixels = int(across), data[-3 * int(across) * int(down) :]
    found = [
        i // 3 for i in range(0, len(pixels), 3) if pixels[i : i + 3] == bytes((0x3D, 0x8B, 0xFF))
    ]
    if len(found) < 200:
        return None
    xs, ys = sorted(i % across for i in found), sorted(i // across for i in found)
    # Near its left end, clear of its name.
    return left + xs[len(xs) // 50] + 4, top + ys[len(ys) // 2]


@part
def go_prompts(pointer):
    """With only the tab hix."""
    key("t", "CTRL")
    time.sleep(0.5)
    type_text(f"127.0.0.1:{PORT}/ask")
    key("Return")
    until(title, "Ask page")
    told = lambda wanted: until(title, f"told {wanted}", 3) == f"told {wanted}"

    def ask(what):
        type_text(what)
        time.sleep(1.8)

    ask("c")
    shot("34-confirm")
    key("Return")
    check("Enter answers a page's confirm()", told("true"), title())
    ask("c")
    key("Escape")
    check("and Escape says no", told("false"), title())
    ask("p")
    type_text("new")
    shot("35-prompt")
    key("Return")
    check("a page's prompt() gets what's typed", told("new"), title())
    ask("p")
    pointer.click(*blue_button())
    check("or what it had, by a click", told("old"), title())

    ask("n")
    shot("36-permission")
    key("Return")
    time.sleep(0.3)
    check("Enter doesn't allow a permission", title() == "told old", title())
    key("1", "CTRL")
    until(title, "hix")
    time.sleep(0.6)
    check("it goes with its tab", blue_button() is None)
    type_text("d")
    check("which leaves the other's keys alone", until(title, "hixd") == "hixd", title())
    key("BackSpace")
    until(title, "hix")
    key("2", "CTRL")
    time.sleep(2.2)
    check("and comes back with it", blue_button() is not None)
    pointer.click(*blue_button())
    check("a click allows it", told("granted"), title())
    ask("g")
    key("Escape")
    check("Escape dismisses one", told("1"), title())
    ask("m")
    shot("37-open-app")
    key("Escape")
    ask("u")
    check("the page has the keyboard again", told("ready"), title())
    key("w", "CTRL")
    time.sleep(1.4)
    shot("38-leave")
    check("Fiber asks before a page is left", blue_button() is not None)
    key("Escape")
    time.sleep(0.4)
    check("a page can have you stay", pages() == ["ask", "first"], pages())
    key("w", "CTRL")
    time.sleep(1.4)
    key("Return")
    check("or leave", until(pages, ["first"]) == ["first"], pages())

    key("t", "CTRL")
    time.sleep(0.5)
    type_text(f"127.0.0.1:{PORT}/secret")
    key("Return")
    time.sleep(2)
    type_text("ada")
    key("Tab")
    type_text("love lace")
    shot("39-sign-in")
    key("Return")
    check("signing in to a site", until(title, "Secret page") == "Secret page", title())
    key("w", "CTRL")
    until(pages, ["first"])


@part
def go_find(pointer):
    """With only the tab hix."""
    key("t", "CTRL")
    time.sleep(0.5)
    type_text(f"127.0.0.1:{PORT}/words")
    key("Return")
    until(title, "Words page")
    key("f", "CTRL")
    time.sleep(0.4)
    type_text("fiber")
    time.sleep(0.8)
    shot("40-find")
    key("Return")
    time.sleep(0.4)
    shot("41-find-next")
    key("Escape")
    # What's found stays selected, for the page to say which it is.
    type_text("s")
    check("find goes to the next match", until(title, "at 2") == "at 2", title())
    key("g", "CTRL")
    time.sleep(0.4)
    key("Escape")
    type_text("s")
    check("Ctrl+G goes on from there", until(title, "at 3") == "at 3", title())
    key("f", "CTRL")
    time.sleep(0.4)
    type_text("nowhere")
    time.sleep(0.5)
    shot("42-find-none")
    key("Escape")
    key("w", "CTRL")
    until(pages, ["first"])


@part
def go_menu(pointer):
    """With only the tab hix."""
    key("t", "CTRL")
    time.sleep(0.5)
    type_text(f"127.0.0.1:{PORT}/slow")
    key("Return")
    until(title, "Slow page")
    time.sleep(1)
    (left, top), (width, height) = window()["at"], window()["size"]
    link = left + width / 2, top + height * 0.8
    pointer.click(*link, RIGHT)
    time.sleep(0.5)
    shot("43-link-menu")
    key("Down")
    key("Return")
    both = ["first", "second", "slow"]
    check("a link's menu opens it in a tab", until(pages, both) == both, pages())
    field = left + 200, top + 230
    for name, close in [
        ("Escape", lambda: key("Escape")),
        ("a click off it", lambda: pointer.click(left + 700, top + 300)),
    ]:
        pointer.click(*field, RIGHT)
        time.sleep(1.5)
        shot("44-field-menu")
        before = title()
        close()
        time.sleep(0.3)
        type_text("k")
        after = until(title, before + "k" if before != "Slow page" else "k")
        check(f"{name} closes a page's menu", after.endswith("k") and after != before, after)
    key("w", "CTRL")
    until(pages, ["first", "second"])
    key("w", "CTRL")
    until(pages, ["first"])


@part
def go_notices(pointer):
    """With only the tab hix."""
    key("t", "CTRL")
    time.sleep(0.5)
    type_text(f"127.0.0.1:{PORT}/slow")
    key("Return")
    until(title, "Slow page")
    time.sleep(1)
    (left, top), (width, height) = window()["at"], window()["size"]
    pointer.click(left + width / 2, top + height * 0.8, MIDDLE)
    pointer.move(left + width / 2, top + height * 0.3)
    time.sleep(1.2)
    shot("45-opened-tab")
    # The top edge of its page, along the bottom of the window.
    edge = left + width / 2, top + height - 27
    shown = lambda: pixel(200, -30)
    noticed = shown()
    pointer.move(*edge)
    pointer.fingers(0, -90)
    pointer.move(left + width / 2, top + height * 0.3)
    time.sleep(0.8)
    check("two fingers pull a page's edge down", shown() != noticed, noticed)
    pointer.click(left + width / 2, top + height * 0.8, MIDDLE)
    pointer.move(left + width / 2, top + height * 0.3)
    time.sleep(1.2)
    pointer.click(*edge)
    check("the edge of a page goes to it", until(title, "Second page") == "Second page", title())
    # Both of them.
    close_page("second")
    until(pages, ["first", "slow"])
    key("w", "CTRL")
    until(pages, ["first"])

    key("t", "CTRL")
    time.sleep(0.5)
    type_text("chrome://kill")
    key("Return")
    time.sleep(1.5)
    shot("46-crashed")
    check("a page that crashed offers to reload", blue_button() is not None)
    key("w", "CTRL")
    until(pages, ["first"])

    key("t", "CTRL")
    time.sleep(0.8)
    shot("47-new-tab-short")
    check("a new tab has the end of the page before it over it", pixel(300, 20) != pixel(300, 200))
    key("Escape")
    check("Escape drops it", until(pages, ["first"]) == ["first"], pages())
    check("back to that page", until(title, "hix") == "hix", title())
    type_text("d")
    check("which has the keyboard", until(title, "hixd") == "hixd", title())
    key("BackSpace")
    until(title, "hix")
    key("t", "CTRL")
    time.sleep(0.5)
    key("w", "CTRL")
    check("so does Ctrl+W", until(pages, ["first"]) == ["first"], pages())
    until(title, "hix")

    key("n", "CTRL")
    until(lambda: len(windows()), 2)
    time.sleep(1)
    key("Escape")
    time.sleep(0.4)
    shot("47-mark")
    key("w", "CTRL")
    time.sleep(0.6)
    shot("48-again")
    check("Ctrl+W on a window's last New Tab page asks", len(windows()) == 2)
    key("w", "CTRL")
    check("and again closes the window", until(lambda: len(windows()), 1) == 1)


def middle_of(color):
    """Where that color is in the window, in the middle of it, or None."""
    (left, top), (width, height) = window()["at"], window()["size"]
    size = f"{left},{top} {width}x{height}"
    data = subprocess.check_output(["grim", "-s", "1", "-g", size, "-t", "ppm", "-"])
    _, across, down, _ = data[:32].split()[:4]
    across, pixels = int(across), data[-3 * int(across) * int(down) :]
    found = [i // 3 for i in range(0, len(pixels), 3) if pixels[i : i + 3] == color]
    if len(found) < 5000:
        return None
    xs, ys = [i % across for i in found], [i // across for i in found]
    return left + (min(xs) + max(xs)) / 2, top + (min(ys) + max(ys)) / 2


def extensions_menu():
    """Its left, in the middle of its button but for what's past the window."""
    middle = place(1, 2, what="puzzle")[0]
    return min(middle - 150, window()["at"][0] + window()["size"][0] - 12 - 300)


@part
def go_extensions(pointer):
    """With only the tab hix."""
    x, y = place(1, 2, row=0)
    puzzle, menu = place(1, 2, what="puzzle"), extensions_menu()
    row = lambda n: (menu + 90, puzzle[1] + 20 + 8 + 8 + 28 + 32 * n + 16)

    popup = lambda: middle_of(bytes((0xFF, 0xCC, 0x33)))
    told = OUT / "app.txt"
    check("an extension talks to an app of Chrome's", until(told.exists, True), told)
    open_tabs(1)
    shot("60-extensions")
    pointer.click(*puzzle)
    time.sleep(0.5)
    shot("61-extensions-menu")
    pointer.click(*row(0))
    time.sleep(1.2)
    shot("62-popup")
    check("an extension's popup opens", popup() is not None)
    type_text("hi")
    time.sleep(0.4)
    shot("63-popup-typed")
    key("Escape")
    time.sleep(0.5)
    check("Escape closes it", popup() is None)
    pointer.click(*puzzle)
    time.sleep(0.5)
    # Its pin.
    pointer.click(menu + 300 - 8 - 8 - 12, row(0)[1])
    time.sleep(0.6)
    key("Escape")
    time.sleep(0.4)
    shot("64-pinned")
    button = puzzle[0] - 30, puzzle[1]
    pointer.click(*button)
    time.sleep(1.2)
    check("its pinned button opens it too", popup() is not None)
    pointer.click(*button)
    time.sleep(0.6)
    check("and closes it", popup() is None)
    pointer.click(*button)
    time.sleep(1.2)
    pointer.click(x, y + 300)
    time.sleep(0.6)
    check("so does a click elsewhere", popup() is None)
    open_tabs(1)
    pointer.click(*button, RIGHT)
    time.sleep(0.6)
    shot("65-extension-menu")
    key("Escape")
    key("Escape")
    type_text("d")
    check("the page has the keyboard after", until(title, "hixd") == "hixd", title())
    key("BackSpace")
    until(title, "hix")
    url = f"http://127.0.0.1:{DEVTOOLS}/json/new?http://127.0.0.1:{PORT}/second"
    urllib.request.urlopen(urllib.request.Request(url, method="PUT")).close()
    until(title, "Second page")
    key("1", "CTRL")
    until(title, "hix")
    open_tabs(2)
    key("Down")
    time.sleep(0.6)
    button = place(2, 2, what="puzzle")
    pointer.click(button[0] - 30, button[1])
    check("with another tab's card up, it's for that", until(title, "Second page") == "Second page", title())
    check("and opens there", until(lambda: popup() is not None, True))
    check("by its button, with the tabs still open", (popup() or (9999, 0))[0] < window()["at"][0] + 500, popup())
    key("Escape")
    time.sleep(0.4)
    key("Escape")
    close_page("second")
    until(title, "hix")


@part
def go_cards(pointer):
    """With only the tab hix. The cards are of the pages as they are, and the keys go through them."""
    names = ["r1", "r2", "r3"]
    for name in names:
        url = f"http://127.0.0.1:{DEVTOOLS}/json/new?http://127.0.0.1:{PORT}/{name}"
        urllib.request.urlopen(urllib.request.Request(url, method="PUT")).close()
        until(title, f"{name.upper()} page")
    key("1", "CTRL")
    until(title, "hix")
    (left, top), (width, height) = window()["at"], window()["size"]
    at = open_tabs(4)
    # The pages that move under it have the browser say that it moved.
    pointer.move(*at(row=0))
    for _ in range(2):
        key("Down")
        time.sleep(0.4)
    key("Return")
    check("the keys go on from a row under a still pointer", until(title, "R2 page") == "R2 page", title())
    time.sleep(0.6)
    open_tabs(4)
    page = card()
    middle = lambda: pixel(round(page[0] - left + page[2] * 0.7), round(page[1] - top + page[3] * 0.7))
    # As near as a picture is that's been compressed.
    is_near = lambda color: all(abs(a - b) < 12 for a, b in zip(middle(), color))
    colors = lambda: is_near((0x33, 0x66, 0xCC)) or is_near((0x11, 0x77, 0x44))
    check("the page is on its card", until(colors, True), middle())
    key("Down")
    time.sleep(0.25)
    shot("108-card")
    check("and so is the next as it's gone to", until(colors, True, 0.2), middle())
    key("Escape")
    for name in names:
        close_page(name)
    until(pages, ["first"])
    until(title, "hix")


@part
def go_address(pointer):
    """With only the tab hix. The address, and a new tab's, from the tabs."""
    key("t", "CTRL")
    time.sleep(0.5)
    type_text(f"127.0.0.1:{PORT}/second")
    key("Return")
    until(title, "Second page")
    key("s", "CTRL")
    time.sleep(0.6)
    key("Up")
    time.sleep(0.6)
    key("l", "CTRL")
    check("Ctrl+L goes to the page on the card", until(title, "hix") == "hix", title())
    type_text(f"127.0.0.1:{PORT}/third")
    key("Return")
    both = ["second", "third"]
    check("whose address it edits", until(lambda: sorted(pages()), both) == both, pages())
    key("s", "CTRL")
    time.sleep(0.6)
    key("t", "CTRL")
    type_text(f"127.0.0.1:{PORT}/first")
    key("Return")
    every = ["first", "second", "third"]
    check("a new tab is typed in as it comes", until(lambda: sorted(pages()), every) == every, pages())
    close_page("second")
    close_page("third")
    until(pages, ["first"])
    type_text("hix")
    until(title, "hix")


@part
def go_resized(pointer):
    """With only the tab hix. A page's card never has it as it was laid out in a window of another size."""
    home = window()["address"]
    url = f"http://127.0.0.1:{DEVTOOLS}/json/new?http://127.0.0.1:{PORT}/fits"
    urllib.request.urlopen(urllib.request.Request(url, method="PUT")).close()
    until(title, "Fits page")
    time.sleep(0.5)
    key("1", "CTRL")
    until(title, "hix")
    time.sleep(0.5)
    wide = window()["size"][0]
    key("n", "CTRL")
    until(lambda: len(windows()), 2)
    to = f'hl.dsp.focus({{ window = "address:{home}" }})'
    subprocess.run(["hyprctl", "dispatch", to], stdout=subprocess.DEVNULL)
    until(lambda: window()["address"], home)
    time.sleep(0.8)
    page = card()
    check("a window beside another has cards", page is not None and window()["size"][0] < wide * 0.8, window()["size"])
    row = round(page[0] + page[2] * 0.7), round(page[1] + page[3] * 0.7), 40, 1

    def act():
        key("s", "CTRL")
        time.sleep(0.25)
        key("Down")

    _, frames = motion.watch(row, 1.2, act)
    # Red, which tells the stripes from all that's on the other page, and from a blur of them.
    reds = [pixels[2::4] for _, pixels in frames]
    apart = max(max(red) - min(red) for red in reds)
    check("no card is of a page as it was in a wider one", len(frames) > 60 and apart < 70, (len(frames), apart))
    now = frames[-1][1][:3]
    check("but as it is now", all(abs(a - b) < 12 for a, b in zip(now, (0x44, 0x77, 0x11))), tuple(now))
    shot("116-resized")
    key("Escape")
    time.sleep(0.5)
    other = next(w["address"] for w in windows() if w["address"] != home)
    subprocess.run(["hyprctl", "dispatch", to.replace(home, other)], stdout=subprocess.DEVNULL)
    until(lambda: window()["address"], other)
    key("w", "CTRL|SHIFT")
    until(lambda: len(windows()), 1)
    close_page("fits")
    until(pages, ["first"])
    until(title, "hix")


@part
def go_motion(pointer):
    """With only the tab hix. As the display is shown it: as many frames as it has, with each as far on
    from the last as it should be."""
    (left, top), (width, height) = window()["at"], window()["size"]
    # Out of the picture, which has it too.
    pointer.move(left + width / 2, top + height - 20)
    row = round(left), round(top + height * 0.3), round(width), 1
    # A page's stripes, which nothing beside it is as colorful as.
    is_page = lambda color: max(color) - min(color) > 80
    steps, held = [], 0
    for _ in range(3):
        strip, frames = motion.watch(row, 0.75, lambda: key("s", "CTRL"))
        edges = [(at, strip.edges(pixels, is_page)) for at, pixels in frames]
        path = [(at, edge[0]) for at, edge in edges if edge and edge[0] < strip.size[0] * 0.3]
        steps += motion.unevenness(path)
        moves = [b[0] - a[0] for a, b in zip(path, path[1:]) if a[1] != b[1]]
        held += sum(move > 1.5 * statistics.median(moves) for move in moves)
        key("Escape")
        time.sleep(0.8)
    # Over the backdrop, from the list's edge to the page's.
    row = round(left), round(place(1, 0, row=0)[1]), round(width), 1
    is_gap = lambda color: 20 < max(color) - min(color) <= 80
    gaps = []
    for _ in ("comes", "goes"):
        strip, frames = motion.watch(row, 0.75, lambda: key("s", "CTRL"))
        for _, pixels in frames:
            page = next(iter(strip.edges(pixels, is_page)), 0)
            colors = [pixels[i * 4 : i * 4 + 3] for i in range(page)]
            gap = next((n for n, color in enumerate(reversed(colors[:-3])) if not is_gap(color)), None)
            # With the page as wide as the window, there's nothing to go by.
            gaps += [gap + 3] if gap is not None and 120 < page < strip.size[0] * 0.3 else []
        time.sleep(0.5)
    apart = max(gaps, default=99) - min(gaps, default=0)
    check("the list comes and goes as far from it all the way", len(gaps) > 60 and apart <= 3, sorted(set(gaps)))
    check("a page steps back in even steps", len(steps) > 40 and statistics.median(steps) < 0.15, steps[:20])
    check("without missing more than a frame or two", held <= 3, held)


@part
def go_pins(pointer):
    """With only the tab hix, and two pins that aren't open. As the display is shown it, where the gap
    between two pages is as one takes the other's place."""
    (left, top), (width, height) = window()["at"], window()["size"]
    across = round(left), round(top + height * 0.5), round(width), 1
    down = round(left + width * 0.5), round(top), 1, round(height)
    listed = lambda: json.load(urllib.request.urlopen(f"http://127.0.0.1:{DEVTOOLS}/json/list"))
    target = lambda name: next(it["id"] for it in listed() if it["url"].endswith(f"/{name}"))

    def go(name, strip):
        url = f"http://127.0.0.1:{DEVTOOLS}/json/activate/{target(name)}"
        strip, frames = motion.watch(strip, 0.5, lambda: urllib.request.urlopen(url).read())
        long = max(strip.size[:2])
        edges = [strip.edges(pixels, lambda color: bytes(color) == bytes((0x20, 0x1C, 0x1C))) for _, pixels in frames]
        first = next((edge[0] / long for edge in edges if len(edge) > 1), None)
        time.sleep(0.4)
        return first

    for step in ("Up", "Right"):
        key("s", "CTRL")
        time.sleep(0.6)
        key(step)
        time.sleep(0.4)
        key("Return")
        time.sleep(1.2)
    from_left, from_right = go("pin-one", across), go("pin-two", across)
    check("the pin before comes from the left", from_left is not None and from_left > 0.5, from_left)
    check("and the next from the right", from_right is not None and from_right < 0.5, from_right)
    from_below, from_above = go("first", down), go("pin-one", down)
    check("a tab comes from under them", from_below is not None and from_below < 0.5, from_below)
    check("and they come from over it", from_above is not None and from_above > 0.5, from_above)
    go("pin-two", across)
    before = title()
    go("first", down)
    key("s", "CTRL")
    time.sleep(0.6)
    shot("114-under-the-pins")
    key("Up")
    time.sleep(0.4)
    key("Return")
    check("Up goes back to the one last used", until(title, before) == before, (title(), before))
    time.sleep(0.5)
    key("s", "CTRL")
    time.sleep(0.6)
    key("Down")
    time.sleep(0.4)
    key("s", "CTRL")
    check("Ctrl+S again stays on the page that's there", until(title, "hix") == "hix", title())
    time.sleep(0.5)
    key("s", "CTRL")
    time.sleep(0.6)
    key("Up")
    time.sleep(0.4)
    key("Escape")
    time.sleep(0.6)
    check("and Escape goes back", title() == "hix", title())

    def swipe(*ways):
        """Over the cards, each of them as far as a card, and goes to where that gets."""
        key("s", "CTRL")
        time.sleep(0.6)
        x, y, across, down = card()
        pointer.move(x + across / 2, y + down / 2)
        for way in ways:
            pointer.fingers(*(35 * by for by in way))
            time.sleep(0.4)
        shot(f"115-swiped-{len(ways)}")
        key("Return")
        time.sleep(0.5)
        return title()

    swiped = swipe((0, -1), (-1, 0))
    check("two fingers go up into the pins, and along them", swiped == "Pin-one page", swiped)
    swiped = swipe((-1, 0), (1, 0), (1, 0))
    check("as far as they go", swiped == "Pin-two page", swiped)
    swiped = swipe((0, 1))
    check("and back down to the tabs", swiped == "hix", swiped)
    for name in ("pin-one", "pin-two"):
        close_page(name)
    until(pages, ["first"])
    until(title, "hix")


@part
def go_windows(pointer):
    """With only the tab hix."""
    (left, top), (width, height) = window()["at"], window()["size"]
    puzzle = place(1, 2, what="puzzle")
    first = extensions_menu() + 90, puzzle[1] + 20 + 8 + 8 + 28 + 16
    page = lambda: middle_of(bytes((0x33, 0xCC, 0x99)))
    bubble = left + width - 38, top + 86
    open_tabs(1)
    pointer.click(*puzzle)
    time.sleep(0.5)
    pointer.click(*first)
    time.sleep(1.2)
    type_text("w")
    time.sleep(1.5)
    shot("66-extension-window")
    check("an extension's window is a bubble in this one", len(windows()) == 1 and page() is not None)
    pointer.click(*page())
    type_text("ok")
    time.sleep(0.4)
    shot("67-extension-window-typed")
    check("which has the keyboard, not the page", title() == "hix", title())
    key("s", "CTRL")
    check("Ctrl+S opens the tabs over it", until(page, None) is None, page())
    key("Escape")
    check("and Escape leaves it", until(lambda: page() is not None, True))
    pointer.click(*bubble)
    time.sleep(0.6)
    check("a click on the bubble closes its panel", page() is None)
    type_text("d")
    check("and the page has the keyboard again", until(title, "hixd") == "hixd", title())
    key("BackSpace")
    pointer.click(*bubble)
    time.sleep(0.6)
    there = page()
    check("another opens it", there is not None)
    key("l", "CTRL")
    time.sleep(0.5)
    shot("68-omnibar-over-it")
    check("the omnibar goes over it", page() is None)
    key("Escape")
    time.sleep(0.6)
    check("and it's back after", page() == there, (page(), there))
    pointer.drag(bubble, (left + 60, top + height - 100))
    time.sleep(0.8)
    shot("69-extension-window-moved")
    moved = page()
    check("it's dragged to another corner", moved and moved[0] < left + width / 2, moved)
    pointer.click(left + 60, top + height - 100 - 32)
    time.sleep(0.8)
    check("its button closes it", page() is None)
    type_text("d")
    check("leaving the page the keyboard", until(title, "hixd") == "hixd", title())
    key("BackSpace")
    until(title, "hix")

    open_tabs(1)
    pointer.click(*puzzle)
    time.sleep(0.5)
    pointer.click(*first)
    time.sleep(1.2)
    type_text("w")
    time.sleep(1.5)
    across, down = page()
    # Its field.
    pointer.click(across + 40, down - 92)
    type_text("r")
    check("it goes with its extension", until(page, None, 3) is None, page())
    time.sleep(1)
    shot("69-extension-gone")
    type_text("d")
    check("which leaves the page the keyboard too", until(title, "hixd") == "hixd", title())
    key("BackSpace")
    until(title, "hix")


@part
def go_swipe(pointer):
    """With only the tab hix."""
    key("t", "CTRL")
    time.sleep(0.5)
    for name in ("second", "third"):
        type_text(f"127.0.0.1:{PORT}/{name}")
        key("Return")
        until(title, f"{name.capitalize()} page")
        time.sleep(0.5)
        if name == "second":
            key("l", "CTRL")
            time.sleep(0.4)
    (left, top), (width, height) = window()["at"], window()["size"]
    pointer.move(left + width / 2, top + height * 0.6)
    # 2.5 times as far as the fingers.
    across = width / 2.5
    fingers = threading.Thread(target=pointer.fingers, args=(-0.6 * across, 0, 30, False))
    fingers.start()
    # The window's own color is grey, and the pages' stripes aren't. The scrollbar is, at the right.
    row, greys = f"{left},{top + height * 3 // 4} {width - 20}x1", []
    while fingers.is_alive():
        data = subprocess.check_output(["grim", "-s", "1", "-g", row, "-t", "ppm", "-"])
        colors = zip(*[iter(data[-3 * (width - 20) :])] * 3)
        greys.append(sum(max(color) - min(color) < 48 for color in colors))
    check("no gap opens between the pages", len(greys) > 5 and max(greys) < 3, greys)
    time.sleep(0.3)
    shot("103-swiping-back")
    check("the page follows two fingers", title() == "Third page", title())
    pointer.lift()
    check("and once they lift, goes back", until(title, "Second page") == "Second page", title())
    time.sleep(0.6)
    pointer.fingers(0.3 * across, 0, 5)
    check("a flick the other way goes forward", until(title, "Third page") == "Third page", title())
    time.sleep(0.6)
    pointer.fingers(-0.7 * across, 0, 20, lift=False)
    pointer.fingers(0.6 * across, 0, 20)
    time.sleep(1)
    check("one that goes back itself doesn't", title() == "Third page", title())
    pointer.fingers(-0.2 * across, 0, 20, lift=False)
    time.sleep(0.2)
    pointer.lift()
    time.sleep(1)
    check("nor does a short one", title() == "Third page", title())

    key("l", "CTRL")
    time.sleep(0.4)
    type_text(f"127.0.0.1:{PORT}/wheel")
    key("Return")
    until(title, "Slow wheel")
    time.sleep(0.5)
    pointer.fingers(-0.3 * across, 0, 2)
    check("a flick that's over before its page hears of it does", until(title, "Third page") == "Third page", title())

    names = ["ant", "bee", "cat", "dog", "elk", "fox", "gnu", "hen"]
    for name in names:
        key("l", "CTRL")
        time.sleep(0.4)
        type_text(f"127.0.0.1:{PORT}/{name}")
        key("Return")
        until(title, f"{name.capitalize()} page")
        time.sleep(0.4)
    # Its stripes are green and blue, which a blur of it, or the window's own color, isn't.
    row, blues = f"{left},{top + height * 3 // 4} {width // 4}x1", []
    for name in reversed(names[:-1]):
        pointer.fingers(-0.45 * across, 0, 12, lift=False)
        data = subprocess.check_output(["grim", "-s", "1", "-g", row, "-t", "ppm", "-"])
        blue = data[-3 * (width // 4) :][2::3]
        blues.append(max(blue) - min(blue))
        pointer.fingers(-0.25 * across, 0, 4)
        until(title, f"{name.capitalize()} page")
    check("each page back is as it was left, however far", title() == "Ant page" and min(blues) > 100, (title(), blues))
    key("w", "CTRL")
    until(pages, ["first"])


@part
def go_commands(pointer):
    """With only the tab hix: what the Mac has in its menu bar."""
    def run(name):
        key("p", "CTRL")
        time.sleep(0.4)
        type_text(name)
        time.sleep(0.4)

    run("settings")
    shot("105-settings-command")
    key("Return")
    there = lambda: "Settings" in (title() or "")
    check("the palette opens the settings", until(there, True), title())
    key("w", "CTRL")
    until(pages, ["first"])
    key("comma", "CTRL")
    check("as does Ctrl+comma", until(there, True), title())
    key("w", "CTRL")
    until(pages, ["first"])
    run("extensions")
    key("Return")
    check("and the extensions", until(lambda: "Extensions" in (title() or ""), True), title())
    key("w", "CTRL")
    until(pages, ["first"])

    run("incognito")
    key("Return")
    check("and an Incognito window", until(lambda: len(windows()), 2) == 2)
    time.sleep(1)
    key("Escape")
    time.sleep(0.3)
    key("s", "CTRL")
    time.sleep(0.8)
    shot("106-incognito-tabs")
    key("Escape")
    key("w", "CTRL|SHIFT")
    until(lambda: len(windows()), 1)


def check_unloaded(ours):
    """Of the window with Third page, whose others, Second page and one that's slow to come, Late page,
    haven't loaded since they came back."""
    third = next(w for w in ours() if w["title"] == "Third page")
    to = f'hl.dsp.focus({{ window = "address:{third["address"]}" }})'
    subprocess.run(["hyprctl", "dispatch", to], stdout=subprocess.DEVNULL)
    until(lambda: window()["address"], third["address"])
    # With the others beside it, it may be too narrow for cards.
    key("F11")
    until(lambda: window()["fullscreen"] > 0, True)
    time.sleep(0.5)
    page = card()
    (left, top) = window()["at"]
    middle = lambda: pixel(round(page[0] - left + page[2] * 0.7), round(page[1] - top + page[3] * 0.7))
    # As near as a picture is that's been compressed.
    is_near = lambda color: all(abs(a - b) < 12 for a, b in zip(middle(), color))
    striped = lambda: is_near((0x33, 0x66, 0xCC)) or is_near((0x11, 0x77, 0x44))
    open_tabs(3, 0)
    key("Up")
    # Gray, as a plain card is, isn't as far from it.
    colorful = lambda: max(middle()) - min(middle()) > 20
    check("a tab that hasn't loaded has a blur of its page from before", until(colorful, True, 0.6), middle())
    shot("109-saved")
    # Rested on, but not for as long as it takes.
    time.sleep(0.4)
    key("Up")
    check("a tab that hasn't loaded does as it's rested on", until(striped, True), middle())
    time.sleep(2.5)
    key("Down")
    time.sleep(0.25)
    shot("110-loaded")
    check("so does one left before it had", striped(), middle())
    key("Down")
    time.sleep(1)
    key("Up")
    # Dimmer until it's in the middle, but never gray, as a plain card is.
    seen = [middle() for _ in range(15)]
    check("which keeps its picture", min(max(c) - min(c) for c in seen) > 20 and until(striped, True), seen)
    key("Escape")
    time.sleep(0.5)
    key("F11")


def check_backdrop(ours):
    """Of the window with Words page, a peek, after Dusk page, which hasn't loaded since it came back."""
    words = next(w for w in ours() if w["title"] == "Words page")
    to = f'hl.dsp.focus({{ window = "address:{words["address"]}" }})'
    subprocess.run(["hyprctl", "dispatch", to], stdout=subprocess.DEVNULL)
    until(lambda: window()["address"], words["address"])
    # With the other beside it, it may be too narrow for cards.
    key("F11")
    until(lambda: window()["fullscreen"] > 0, True)
    time.sleep(0.6)
    # In the corner under the list, where there's only what's behind the cards.
    behind = lambda: pixel(20, window()["size"][1] - 20)
    is_blue = lambda: behind()[2] > behind()[0] + 25
    key("s", "CTRL")
    time.sleep(0.8)
    check("behind a peek it's as the page it's over", behind()[0] > behind()[1] + 25, behind())
    key("Up")
    check("behind one that loads on its card, it's as that ends up", until(is_blue, True, 6), behind())
    shot("115-behind-loaded")
    key("Escape")
    time.sleep(0.5)
    key("F11")


@part
def go_sessions(pointer):
    """With a profile of its own, which it quits, kills, and opens from other apps."""
    env = os.environ | {"PROFILE": str(OUT / "session-profile")}
    home = window()["address"]
    ours = lambda: [w for w in windows() if w["address"] != home]
    titles = lambda: sorted(w["title"] for w in ours())
    log = open(OUT / "session.log", "w")

    def start(*args):
        return subprocess.Popen([ROOT / "scripts/run.sh", *args], stdout=log, stderr=log, env=env)

    app = start(f"http://127.0.0.1:{PORT}/first")
    try:
        check("a page opens from the command line", until(titles, ["First page"], 15) == ["First page"], titles())
        start("--new-window", f"http://127.0.0.1:{PORT}/second").wait(15)
        both = ["First page", "Second page"]
        check("the launcher's New Window opens one in it", until(titles, both) == both, titles())
        start(f"http://127.0.0.1:{PORT}/late").wait(15)
        until(titles, ["First page", "Late page"], 15)
        start(f"http://127.0.0.1:{PORT}/third").wait(15)
        both = ["First page", "Third page"]
        check("and a link goes to the window last used", until(titles, both) == both, titles())
        # For Chrome to have written it down.
        time.sleep(4)
        for end, how in ((signal.SIGTERM, "quitting"), (signal.SIGKILL, "a crash")):
            app.send_signal(end)
            app.wait(15)
            until(titles, [])
            app = start()
            check(f"its windows come back after {how}", until(titles, both, 15) == both, titles())
            time.sleep(4)
        check_unloaded(ours)
        key("t", "CTRL")
        time.sleep(0.5)
        type_text(f"127.0.0.1:{PORT}/dusk")
        key("Return")
        until(title, "Dusk page")
        key("t", "CTRL")
        time.sleep(0.5)
        type_text(f"127.0.0.1:{PORT}/out")
        key("Return")
        until(title, "Out page")
        time.sleep(0.5)
        (left, top), (width, height) = window()["at"], window()["size"]
        pointer.click(left + width * 0.3, top + height * 0.6)
        both = ["First page", "Words page"]
        check("a peek opens in it", until(titles, both) == both, titles())
        time.sleep(4)
        app.send_signal(signal.SIGTERM)
        app.wait(15)
        until(titles, [])
        app = start()
        check("a window left on a peek comes back", until(titles, both, 15) == both, titles())
        time.sleep(1)
        check("and stays", app.poll() is None, app.returncode)
        shot("111-peek-back")
        check_backdrop(ours)
        app.send_signal(signal.SIGTERM)
        app.wait(15)
    finally:
        if app.poll() is None:
            app.kill()
        log.close()
    until(lambda: len(windows()), 1)


@part
def go_appearance(pointer):
    """With a profile of its own, on a desktop whose settings are ours to change."""
    home = window()["address"]
    portal = Portal(OUT)
    env = os.environ | portal.env | {"PROFILE": str(OUT / "looks-profile")}
    with open(OUT / "looks.log", "w") as log:
        app = subprocess.Popen([ROOT / "scripts/run.sh", f"http://127.0.0.1:{PORT}/looks"], stdout=log, stderr=log, env=env)
        try:
            until(lambda: len(windows()), 2, 15)
            until(lambda: window()["address"] != home, True)
            check("pages are light on a light desktop", until(title, "Light", 10) == "Light", title())
            portal.set("dark")
            check("and go dark with it", until(title, "Dark") == "Dark", title())
            portal.set("still")
            check("and still, if it is", until(title, "Dark and still") == "Dark and still", title())
            key("t", "CTRL")
            time.sleep(0.6)
            shot("107-dark-and-still")
            portal.set("light")
            portal.set("moving")
            key("Escape")
            check("and back", until(title, "Light") == "Light", title())
            key("w", "CTRL|SHIFT")
            check("which quits as ever", app.wait(15) == 0, app.returncode)
        finally:
            if app.poll() is None:
                app.kill()
            portal.close()


@part
def go_desktop(pointer):
    """What the rest of the desktop is told, with only the tab hix."""
    key("t", "CTRL")
    time.sleep(0.5)
    type_text(f"127.0.0.1:{PORT}/sound")
    key("Return")
    until(title, "Sound page")
    time.sleep(0.5)
    for x in (100, 390, 400):
        pointer.move(window()["at"][0] + x, window()["at"][1] + 300)
        time.sleep(0.2)
    time.sleep(1.5)
    shot("104-tooltip")
    # Beside the pointer, before the words start.
    found = {pixel(400 + x, 300 + y) for x in range(8, 20) for y in range(12, 24, 2)}
    check("a page's tooltip looks like Fiber's", (0x2B, 0x2B, 0x2B) in found, sorted(found)[:4])
    pointer.click(window()["at"][0] + 400, window()["at"][1] + 300)
    until(title, "Playing")
    players = lambda: "org.mpris.MediaPlayer2.fiber." in subprocess.check_output(["busctl", "--user", "list"], text=True)
    check("and what plays can be controlled, by Fiber's name", until(players, True))
    key("w", "CTRL")
    until(pages, ["first"])


@part
def go_devtools(pointer):
    """With only the tab hix."""
    whole = heights["first"]
    key("i", "CTRL|SHIFT")
    shorter = until(lambda: heights["first"] < whole, True, 8)
    check("DevTools dock under the page", shorter and len(windows()) == 1, heights["first"])
    time.sleep(1)
    shot("70-devtools")
    (left, top), _ = window()["at"], window()["size"]
    key("s", "CTRL")
    time.sleep(0.8)
    shot("70-devtools-card")
    page = card()
    x, y = page[0] - left, page[1] - top
    bottom = y + page[3] * heights["first"] / whole
    at = lambda x, y: pixel(round(x), round(y))
    is_page = lambda color: color in [(0x11, 0x77, 0x44), (0x33, 0x66, 0xCC)]
    # Its scroll bar is at the other one.
    corner = at(x + 2, bottom - 3)
    check("on its card, the page is square where it meets them", is_page(corner), corner)
    corners = [at(x + across, y + 1) for across in (1, page[2] - 2)]
    check("and round at the card's corners", not any(map(is_page, corners)), corners)
    key("Escape")
    time.sleep(0.6)
    key("i", "CTRL|SHIFT")
    check("and undock from it", until(lambda: heights["first"], whole) == whole, whole)
    time.sleep(0.5)
    type_text("d")
    check("leaving the page the keyboard", until(title, "hixd") == "hixd", title())
    key("BackSpace")
    until(title, "hix")


@part
def go_peek(pointer):
    """With only the tab hix."""
    key("t", "CTRL")
    time.sleep(0.5)
    type_text(f"127.0.0.1:{PORT}/out")
    key("Return")
    until(title, "Out page")
    time.sleep(0.5)
    (left, top), (width, height) = window()["at"], window()["size"]
    red = lambda x, y: abs(pixel(x, y)[0] - 0xAA) < 6 and pixel(x, y)[1] < 0x40
    pointer.click(left + width * 0.3, top + height * 0.6)
    time.sleep(0.12)
    subprocess.run(["grim", OUT / "71-peek-opening.png"])
    both = ["first", "out", "words"]
    check("a link that asks for a tab peeks", until(title, "Words page") == "Words page", title())
    time.sleep(1)
    shot("72-peek")
    around, inside = pixel(20, 300), pixel(300, 300)
    check("the page behind is darker around it", 0x40 < around[0] < 0xA0, around)
    check("its own is as it is", inside == (255, 255, 255), inside)
    pointer.move(left + width / 2, top + height - 20)
    row = round(left), round(top + height * 0.5), round(width), 1
    for way, name in ((1, "stepping back"), (-1, "landing")):
        strip, frames = motion.watch(row, 0.9, lambda: key("s", "CTRL"))
        edges = [strip.edges(pixels, lambda color: min(color) > 240)[:1] for _, pixels in frames]
        path = [edge[0] for edge in edges if edge]
        back = max((way * (a - b) for a, b in zip(path, path[1:])), default=99)
        check(f"{name}, its page never jumps the other way", len(path) > 20 and back <= 1, back)
        # In the last pixels before its right edge.
        reds = [[c[2] for c in zip(*[iter(pixels)] * 4) if c[2] > 0x5C and c[1] < 0x5C] for _, pixels in frames]
        reds = [red for on_row in reds for red in on_row[-20:-2]]
        faded = max(reds, default=99) - min(reds, default=0)
        check(f"{name}, the page behind doesn't fade at its edge", faded <= 2, faded)
        time.sleep(0.5)
    open_tabs(2)
    shot("73-peek-in-tabs")
    key("Escape")
    time.sleep(0.4)
    key("1", "CTRL")
    until(title, "hix")
    key("2", "CTRL")
    check("going back to its tab shows it", until(title, "Words page") == "Words page", title())
    time.sleep(0.4)
    open_tabs(2)
    key("Up")
    # For its page to be on the card.
    time.sleep(1)
    before = shown["first"]
    key("Return")
    until(title, "hix")
    time.sleep(0.8)
    check("a page that's on its card stays there as it's landed on", shown["first"] == before, shown["first"] - before)
    key("s", "CTRL")
    time.sleep(0.8)
    page = card()
    on_card = lambda x: pixel(round(page[0] - left + x), round(page[1] - top + page[3] * 0.6))
    has_both = lambda: 0x40 < on_card(10)[0] < 0xA0 and on_card(page[2] / 2) == (255, 255, 255)
    key("Down")
    time.sleep(0.32)
    check("on its card from another tab, it's over its page", until(has_both, True, 0.3), (on_card(10), on_card(page[2] / 2)))
    time.sleep(1.5)
    check("and so are the pages themselves", has_both(), (on_card(10), on_card(page[2] / 2)))
    strip, frames = motion.watch(row, 0.9, lambda: key("Return"))
    edges = [strip.edges(pixels, lambda color: min(color) > 240)[:1] for _, pixels in frames]
    path = [edge[0] if edge else 999 for edge in edges]
    back = max((b - a for a, b in zip(path, path[1:])), default=99)
    check("which is there all the way as it lands", len(path) > 20 and back <= 1 and max(path) < 999, (back, max(path)))
    time.sleep(0.4)
    pointer.click(left + 20, top + 400)
    check("a click beside it closes it", until(pages, both[:2]) == both[:2], pages())
    time.sleep(0.6)
    shot("74-peek-closed")
    check("and its page is back", until(title, "Out page") == "Out page" and red(20, 300), title())
    pointer.click(left + width * 0.3, top + height * 0.6)
    until(title, "Words page")
    time.sleep(1)
    key("Escape")
    time.sleep(0.5)
    check("Escape is its page's, which listens for keys", pages() == both, pages())
    key("Escape")
    check("and another closes it", until(pages, both[:2]) == both[:2], pages())
    time.sleep(0.6)
    pointer.click(left + width * 0.3, top + height * 0.6)
    until(title, "Words page")
    time.sleep(1)
    key("1", "CTRL")
    until(title, "hix")
    close_page("words")
    until(pages, both[:2])
    key("2", "CTRL")
    until(title, "Out page")
    time.sleep(0.5)
    check("one closed from elsewhere leaves its page clear", red(20, 300), pixel(20, 300))
    pointer.click(left + width * 0.3, top + height * 0.6)
    until(title, "Words page")
    time.sleep(1)
    # Expand, under Close.
    pointer.click(left + width - 25, top + 50 + 32 + 8 + 16)
    time.sleep(0.15)
    subprocess.run(["grim", OUT / "75-peek-expanding.png"])
    time.sleep(1)
    shot("76-peek-expanded")
    check("expanded, it fills the window", pixel(4, 300) == (255, 255, 255), pixel(4, 300))
    key("w", "CTRL")
    until(pages, both[:2])
    time.sleep(0.6)
    pointer.click(left + width * 0.3, top + height * 0.6)
    until(title, "Words page")
    time.sleep(1)
    # Down through the first word of each line.
    words = round(left) + 90, round(top), 30, round(height * 0.5)
    strip, frames = motion.watch(words, 1.5, lambda: key("i", "CTRL|SHIFT"))
    across, down, stride = strip.size
    is_dark = lambda row: any(max(row[i : i + 3]) < 60 for i in range(0, across * 4, 4))
    rows = lambda pixels: (pixels[y * stride : y * stride + across * 4] for y in range(down))
    line = lambda pixels: max(map(len, "".join("x" if is_dark(row) else " " for row in rows(pixels)).split()), default=0)
    lines = [line(pixels) for _, pixels in frames]
    check("DevTools never stretch a peek's page", len(lines) > 9 and 0 < max(lines) <= lines[-1] + 2, lines)
    shot("77-peek-devtools")
    check("DevTools make it a tab", pixel(4, 300) == (255, 255, 255), pixel(4, 300))
    check("and dock under it", pixel(4, -40) != (255, 255, 255) and len(windows()) == 1, pixel(4, -40))
    key("i", "CTRL|SHIFT")
    whole = until(lambda: pixel(4, 300) == pixel(4, -40) == (255, 255, 255), True)
    check("which it still is without them", whole, (pixel(4, 300), pixel(4, -40)))
    key("w", "CTRL")
    until(pages, both[:2])
    key("w", "CTRL")
    check("and is a tab like any other", until(pages, ["first"]) == ["first"], pages())


@part
def go_profiles(pointer):
    """With only the tab hix."""
    home = window()["address"]
    before = pixel(20, 300)
    key("m", "CTRL|SHIFT")
    time.sleep(0.15)
    subprocess.run(["grim", OUT / "80-profiles-coming.png"])
    time.sleep(1.2)
    shot("81-profiles")
    after = pixel(20, 300)
    check("the profiles are over a dark page", sum(after) < 0.7 * sum(before), (before, after))
    key("t", "CTRL")
    check("where shortcuts wait", pages() == ["first"], pages())
    key("Escape")
    until(lambda: pixel(20, 300), before)
    type_text("d")
    check("Escape gives the page the keyboard", until(title, "hixd") == "hixd", title())
    key("BackSpace")

    key("m", "CTRL|SHIFT")
    time.sleep(1)
    key("Left")
    key("Left")
    time.sleep(0.3)
    shot("82-profile-selected")
    key("Return")
    time.sleep(0.8)
    type_text("play")
    shot("83-new-profile")
    key("Return")
    check("a new profile has a window", until(lambda: len(windows()), 2, 15) == 2)
    until(lambda: window()["address"] != home, True)
    time.sleep(2)
    shot("84-its-window")
    key("Escape")
    time.sleep(0.3)
    key("m", "CTRL|SHIFT")
    time.sleep(1.2)
    shot("85-both")
    key("p")
    key("Return")
    time.sleep(0.5)
    check("picking its own only closes them", len(windows()) == 2)
    key("w", "CTRL|SHIFT")
    check("and it closes", until(lambda: len(windows()), 1) == 1)
    until(title, "hix")


@part
def go_palette(pointer):
    """With only the tab hix."""
    home = window()["address"]
    key("t", "CTRL")
    time.sleep(0.5)
    type_text(f"127.0.0.1:{PORT}/words")
    key("Return")
    until(title, "Words page")
    key("t", "CTRL")
    time.sleep(0.5)
    type_text(f"127.0.0.1:{PORT}/second")
    key("Return")
    until(title, "Second page")
    # Until the pages' text is read.
    time.sleep(1.5)
    key("p", "CTRL")
    time.sleep(0.4)
    shot("90-palette")
    key("Return")
    check("Enter goes back to the last tab", until(title, "Words page") == "Words page", title())
    key("p", "CTRL")
    type_text("secon")
    time.sleep(0.3)
    key("Return")
    check("a tab by its name", until(title, "Second page") == "Second page", title())

    key("p", "CTRL")
    type_text("third fiber")
    time.sleep(0.8)
    shot("91-page-text")
    key("Return")
    check("a page by its text", until(title, "Words page") == "Words page", title())
    time.sleep(1)
    key("s")
    check("which is found in it", until(title, "at 3") == "at 3", title())
    key("p", "CTRL")
    type_text("new tab")
    time.sleep(0.3)
    shot("92-command")
    key("Return")
    check("a command", until(title, "New Tab") == "New Tab", title())
    key("Escape")
    until(title, "at 3")

    key("n", "CTRL")
    until(lambda: len(windows()), 2)
    time.sleep(1)
    type_text(f"127.0.0.1:{PORT}/ask")
    key("Return")
    until(title, "Ask page")
    time.sleep(0.5)
    wanted.clear()
    key("p", "CTRL")
    type_text("words")
    time.sleep(0.3)
    shot("93-other-window")
    key("Return")
    # Hyprland only marks it urgent, unless misc:focus_on_activate is on.
    asks = lambda: home.removeprefix("0x") in wanted
    check("a tab in another window, which asks to come forward", until(asks, True), wanted)
    key("p", "CTRL")
    type_text("ask")
    time.sleep(0.3)
    key("Return")
    until(title, "Ask page")
    key("w", "CTRL|SHIFT")
    until(lambda: len(windows()), 1)
    time.sleep(0.5)
    key("p", "CTRL")
    type_text("ask page")
    time.sleep(0.5)
    shot("94-closed-window")
    key("Return")
    check("a closed window", until(lambda: len(windows()), 2) == 2, len(windows()))
    until(title, "Ask page")
    key("w", "CTRL|SHIFT")
    until(lambda: len(windows()), 1)
    for name in ("words", "second"):
        close_page(name)
    check("leaving the first page", until(pages, ["first"]) == ["first"], pages())
    until(title, "hix")


@part
def go_passthrough(pointer):
    """With only the tab hix."""
    key("t", "CTRL")
    time.sleep(0.5)
    type_text(f"127.0.0.1:{PORT}/keys")
    key("Return")
    until(title, "Keys page")
    time.sleep(0.5)
    key("s", "CTRL")
    check("the page doesn't get Ctrl+S", title() == "Keys page", title())
    time.sleep(0.3)
    key("Escape")
    time.sleep(0.3)
    key("p", "CTRL")
    type_text("passthrough")
    time.sleep(0.4)
    key("Return")
    time.sleep(0.8)
    shot("95-passthrough")
    key("s", "CTRL")
    check("but does with key passthrough", until(title, "got s") == "got s", title())
    key("p", "CTRL")
    check("and Ctrl+P", until(title, "got p") == "got p", title())
    (left, top), (width, _) = window()["at"], window()["size"]
    pointer.click(left + width - 38, top + 118)
    time.sleep(0.6)
    key("p", "CTRL")
    time.sleep(0.4)
    shot("96-after-passthrough")
    key("Escape")
    check("until its button ends it", title() == "got p", title())
    key("w", "CTRL")
    until(title, "hix")


@part
def go_drag(pointer):
    """With only the tab hix."""
    home = window()["address"]
    key("n", "CTRL")
    until(lambda: len(windows()), 2)
    time.sleep(1)
    type_text(f"127.0.0.1:{PORT}/drag")
    key("Return")
    until(title, "Drag page")
    time.sleep(1)
    (left, top), (width, height) = window()["at"], window()["size"]
    drop = left + width // 2, top + height * 3 // 4
    pointer.drag((left + 60, top + 45), drop)
    link = f"got http://127.0.0.1:{PORT}/second"
    check("a link is dragged in a page", until(title, link) == link, title())

    first = next(w for w in windows() if w["address"] == home)
    pointer.click(first["at"][0] + 20, first["at"][1] + first["size"][1] - 20)
    until(lambda: window()["address"], home)
    download("dragged.pdf")
    until(lambda: (DOWNLOADS / "dragged.pdf").exists(), True)
    time.sleep(1)
    open_tabs(1)
    at = downloads_at(1)
    pointer.click(*at())
    time.sleep(0.6)
    shot("96-to-drag")
    pointer.drag(at(row=0), drop)
    title_there = lambda: next(w["title"] for w in windows() if w["address"] != home)
    file = "got dragged.pdf 4000000"
    check("a download is dragged into another window", until(title_there, file) == file, title_there())
    shot("97-dragged")
    (DOWNLOADS / "dragged.pdf").unlink()
    pointer.click(*drop)
    until(lambda: window()["address"] != home, True)
    key("w", "CTRL|SHIFT")
    check("which closes", until(lambda: len(windows()), 1) == 1)
    until(title, "hix")
    key("t", "CTRL|SHIFT")
    check("Ctrl+Shift is the browser's with the tabs open", until(lambda: len(windows()), 2) == 2)
    key("w", "CTRL|SHIFT")
    until(lambda: len(windows()), 1)
    key("Escape")
    key("Escape")
    # The click on the page took the focus from its field.
    pointer.click(first["at"][0] + 300, first["at"][1] + 224)
    until(title, "hix")


def gpu_process():
    """The Fiber's that this started."""
    is_gpu = lambda path: b"--type=gpu-process" in (path / "cmdline").read_bytes()
    parent = lambda pid: int(pathlib.Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()[1])
    for path in pathlib.Path("/proc").glob("[0-9]*"):
        try:
            pid = int(path.name) if is_gpu(path) else 0
            ancestor = pid
            while ancestor > 1:
                ancestor = parent(ancestor)
                if ancestor == os.getpid():
                    return pid
        except OSError:
            continue


@part
def go_gpu(pointer):
    """With only the tab hix."""
    lost = gpu_process()
    os.kill(lost, signal.SIGKILL)
    found = until(lambda: gpu_process() not in (None, lost), True, 8)
    check("the GPU process comes back once it's gone", found)
    time.sleep(1.5)
    before = pixel(20, 300)
    check("and the page with it", before != (255, 255, 255), before)
    key("l", "CTRL")
    time.sleep(0.6)
    shot("98-new-gpu")
    after = pixel(20, 300)
    check("and the UI, which dims it", sum(after) < 0.8 * sum(before), (before, after))
    key("Escape")
    type_text("d")
    check("which goes on as before", until(title, "hixd") == "hixd", title())
    key("BackSpace")
    until(title, "hix")


@part
def go_frames(pointer):
    """With only the tab hix."""
    rate = json.loads(subprocess.check_output(["hyprctl", "monitors", "-j"]))[0]["refreshRate"]
    key("t", "CTRL")
    time.sleep(0.5)
    type_text(f"127.0.0.1:{PORT}/frames")
    key("Return")
    counted = lambda: title().removeprefix("Frames ").isdigit()
    until(counted, True, 10)
    given = int(title().removeprefix("Frames ")) if counted() else 0
    check("a page has as many frames as the display", abs(given - rate) < rate * 0.1, (title(), rate))
    key("w", "CTRL")
    until(pages, ["first"])


def make_chromium():
    """A profile for Chromium, made with Fiber, which keeps it the same way."""
    home = window()["address"]
    other = CONFIG / "chromium"
    run = [ROOT / "scripts/run.sh", f"http://127.0.0.1:{PORT}/cookie"]
    with open(OUT / "chromium.log", "w") as log:
        app = subprocess.Popen(run, stdout=log, stderr=log, env=os.environ | {"PROFILE": str(other)})
        until(lambda: len(windows()), 2, 15)
        until(lambda: window()["address"] != home, True)
        until(title, "had none")
        time.sleep(1)
        key("w", "CTRL|SHIFT")
        app.wait(15)
    mark = {"type": "url", "name": "Kept", "url": "https://example.com/kept", "id": "4"}
    folder = lambda number, name, children: {
        "type": "folder", "name": name, "id": number, "children": children
    }
    roots = {
        "bookmark_bar": folder("1", "Bookmarks bar", [mark]),
        "other": folder("2", "Other bookmarks", []),
        "synced": folder("3", "Mobile bookmarks", []),
    }
    (other / "Default/Bookmarks").write_text(json.dumps({"version": 1, "roots": roots}))


@part
def go_screen_reader(pointer):
    """With a profile of its own, as Chromium is only this slow for those who need it."""
    from screen_reader import ScreenReader

    home = window()["address"]
    run = [ROOT / "scripts/run.sh", "--force-renderer-accessibility"]
    run.append(f"http://127.0.0.1:{PORT}/first")
    # Which starting a screen reader sets for all of the desktop.
    other = {"PROFILE": str(OUT / "read-profile"), "ACCESSIBILITY_ENABLED": "1"}
    with open(OUT / "read.log", "w") as log:
        app = subprocess.Popen(run, stdout=log, stderr=log, env=os.environ | other)
        try:
            until(lambda: len(windows()), 2, 15)
            until(lambda: window()["address"] != home, True)
            until(title, "First page")
            reader = ScreenReader(window()["pid"])
            list(reader.all())
            heading = lambda: reader.find("First page", "heading") is not None
            check("a screen reader is told of the page", until(heading, True))

            key("t", "CTRL")
            field = ("entry", "Search or enter address")
            check("and of the omnibar's field", until(reader.focused, field) == field, reader.focused())
            type_text("fir")
            time.sleep(1)
            text = reader.text_in(field[1])
            check("with what's in it", text.startswith("fir"), text)
            key("Down")
            row = lambda: (reader.focused() or ("",))[0]
            check("and of a suggestion as it's selected", until(row, "list item") == "list item", reader.focused())

            key("s", "CTRL")
            tab = ("list item", "New Tab, fiber://newtab")
            check("and of the selected tab", until(reader.focused, tab) == tab, reader.focused())
            key("Up")
            tab = ("list item", "First page, 127.0.0.1:8123")
            check("and the next", until(reader.focused, tab) == tab, reader.focused())
            key("Down")
            time.sleep(0.4)
            reader.press(tab[1], tab[0])
            check("which it can press", until(title, "First page") == "First page", title())

            key("f", "CTRL")
            time.sleep(0.4)
            type_text("second")
            heard = lambda: reader.catch_up() or "1 of 1" in reader.heard
            check("it reads out what's found", until(heard, True), reader.heard)
            key("Escape")
            key("w", "CTRL|SHIFT")
            check("and all of that ends well", app.wait(15) == 0, app.returncode)
        finally:
            if app.poll() is None:
                app.kill()


@part
def go_import(pointer):
    """With only the tab hix, and after go_profiles(), as it leaves another profile."""
    make_chromium()
    home = window()["address"]
    key("m", "CTRL|SHIFT")
    time.sleep(1.2)
    shot("99-import-offered")
    key("Left")
    key("Left")
    key("Return")
    time.sleep(0.8)
    shot("99-import")
    key("Return")
    check("another browser's profile is imported", until(lambda: len(windows()), 2, 20) == 2)
    until(lambda: window()["address"] != home, True)
    time.sleep(1.5)
    type_text(f"127.0.0.1:{PORT}/cookie")
    key("Return")
    check("with its cookies", until(title, "had flavor=oat") == "had flavor=oat", title())
    kept = [str(path) for path in PROFILE.glob("*/Bookmarks") if "example.com/kept" in path.read_text()]
    check("and its bookmarks", len(kept) == 1, kept)
    key("w", "CTRL|SHIFT")
    until(lambda: len(windows()), 1)
    check("which leaves it as it was", (CONFIG / "chromium/Default/Cookies").exists())
    shutil.rmtree(CONFIG)
    until(title, "hix")


@part
def go_typing(pointer):
    """With only the tab hix, as with an input method."""
    method = InputMethod()
    check("the page's field has an input method", until(lambda: method.is_active, True), method.around)
    method.compose("\u306b")
    time.sleep(0.2)
    method.commit("\u65e5")
    check("which writes in it", until(title, "hix\u65e5") == "hix\u65e5", title())
    key("BackSpace")
    until(title, "hix")

    key("t", "CTRL")
    time.sleep(0.6)
    check("so has the omnibar", until(lambda: method.is_active, True))
    method.compose("\u306b\u307b\u3093")
    time.sleep(0.4)
    shot("100-composing")
    method.commit("\u65e5\u672c")
    time.sleep(0.6)
    shot("101-composed")
    key("Return")
    searched = lambda: any("%E6%97%A5%E6%9C%AC" in page for page in pages())
    check("and what it writes is searched for", until(searched, True, 8), pages())
    key("l", "CTRL")
    time.sleep(0.6)
    type_text(f"127.0.0.1:{PORT}/second")
    for name in "axv":
        key(name, "CTRL")
        time.sleep(0.2)
    key("BackSpace")
    type_text("d")
    key("Return")
    check("Ctrl+X and Ctrl+V move what's written", until(lambda: "second" in pages(), True), pages())
    key("w", "CTRL")
    until(pages, ["first"])

    key("s", "CTRL")
    time.sleep(0.6)
    check("the tabs, with no field, have none", until(lambda: method.is_active, False) is False)
    key("Escape")
    check("and the page's has again", until(lambda: method.is_active, True))

    # Not where the prompts are tested, as a site signed in to doesn't ask again.
    key("t", "CTRL")
    time.sleep(0.5)
    type_text(f"localhost:{PORT}/secret")
    key("Return")
    time.sleep(2)
    method.commit("ada")
    time.sleep(0.3)
    key("Tab")
    time.sleep(0.3)
    PASSWORD = 8
    is_secret = lambda: method.purpose == PASSWORD and not method.around
    check("a password's field says so, and not what's in it", until(is_secret, True), method.purpose)
    method.commit("love lace")
    time.sleep(0.3)
    shot("102-password")
    key("Return")
    check("but takes what it writes", until(title, "Secret page") == "Secret page", title())
    method.close()
    key("w", "CTRL")
    until(pages, ["first"])


def go_tabs():
    """With two tabs open, the second one active."""
    both = ["first", "second"]
    key("s", "CTRL")
    shot("9-tabs")
    type_text("z")
    check("the page gets no keys under the tabs", title() == "Second page", title())
    key("Up")
    key("Return")
    check("Ctrl+S, Up and Enter go to the first tab", until(title, "hix") == "hix", title())
    type_text("ho")
    check("the page gets keys once the tabs close", until(title, "hixho") == "hixho", title())
    key("s", "CTRL")
    key("2", "ALT")
    check("Alt+2 goes to the second", until(title, "Second page") == "Second page", title())
    key("s", "CTRL")
    key("s", "CTRL")
    type_text("q")
    check("Ctrl+S closes the tabs too", until(title, "q") == "q", title())

    key("s", "CTRL")
    key("w", "CTRL")
    check("Ctrl+W closes the selected tab", until(pages, ["first"]) == ["first"], pages())
    shot("10-tab-closed")
    type_text("y")
    check("and the tabs stay open", title() == "hixho", title())
    key("Escape")
    type_text("y")
    check("until Escape", until(title, "hixhoy") == "hixhoy", title())
    key("t", "CTRL|SHIFT")
    check("and Ctrl+Shift+T brings it back", until(pages, both) == both, pages())

    key("s", "CTRL")
    key("t", "CTRL")
    time.sleep(0.5)
    type_text(f"127.0.0.1:{PORT}/third")
    shot("11-new-tab-from-tabs")
    key("Return")
    three = [*both, "third"]
    check("Ctrl+T from the tabs opens one", until(pages, three) == three, pages())
    key("w", "CTRL")
    until(pages, both)


@part
def go_return(pointer):
    """With only the tab hix."""
    names = ["r1", "r2", "r3", "r4"]
    for name in names:
        url = f"http://127.0.0.1:{DEVTOOLS}/json/new?http://127.0.0.1:{PORT}/{name}"
        urllib.request.urlopen(urllib.request.Request(url, method="PUT")).close()
    until(pages, ["first", *names])
    goes = lambda wanted: until(title, wanted) == wanted
    # A page that's only starting to load loses keys.
    goes("R4 page")
    key("1", "CTRL")
    goes("hix")
    key("4", "CTRL")
    goes("R3 page")
    key("w", "CTRL")
    check("closing a tab goes back to where it was jumped to from", goes("hix"), title())
    key("t", "CTRL|SHIFT")
    check("bringing it back shows it", goes("R3 page"), title())
    key("w", "CTRL")
    check("and closing it goes back again", goes("hix"), title())
    key("2", "CTRL")
    goes("R1 page")
    key("Page_Down", "CTRL")
    goes("R2 page")
    key("w", "CTRL")
    check("one that was next goes on down the list", goes("R4 page"), title())
    key("1", "CTRL")
    key("3", "CTRL")
    goes("R4 page")
    close_page("first")
    until(pages, ["r1", "r4"])
    key("w", "CTRL")
    check("so does one whose way back has gone", goes("R1 page"), title())
    key("t", "CTRL")
    time.sleep(0.5)
    type_text(f"127.0.0.1:{PORT}/first")
    key("Return")
    goes("First page")
    key("w", "CTRL")
    check("a new tab goes back to the one it's from", goes("R1 page"), title())
    (left, top), (width, height) = window()["at"], window()["size"]
    key("t", "CTRL")
    until(title, "New Tab")
    time.sleep(0.8)
    shot("112-new-tab-from")
    pointer.click(left + width * 0.4, top + 26)
    check("whose card is at its top, for a click to go back", goes("R1 page"), title())
    key("t", "CTRL")
    until(title, "New Tab")
    time.sleep(0.8)
    # Beside its title, which is in the middle.
    on_card = lambda: (pixel(round(width * 0.3), 40), pixel(round(width * 0.3), 90))
    before = on_card()
    check("which isn't the new tab's color", before[0] != before[1], before)
    key("s", "CTRL")
    time.sleep(0.8)
    shot("113-new-tab-from-back")
    key("s", "CTRL")
    time.sleep(0.8)
    check("it's still there after stepping back", on_card() == before, on_card())
    key("1", "CTRL")
    goes("R1 page")
    key("2", "CTRL")
    until(title, "New Tab")
    time.sleep(0.8)
    check("and after going elsewhere", on_card() == before, on_card())
    key("Escape")
    check("for Escape to go back too", goes("R1 page"), title())
    key("t", "CTRL")
    time.sleep(0.5)
    type_text(f"127.0.0.1:{PORT}/slow")
    key("Return")
    until(pages, ["r1", "slow"])
    time.sleep(1)
    pointer.click(left + width / 2, top + height * 0.8, MIDDLE)
    until(pages, ["r1", "second", "slow"])
    key("w", "CTRL")
    check("one with a link opened behind it goes on to that", goes("Second page"), title())
    key("w", "CTRL")
    goes("R1 page")
    key("t", "CTRL|SHIFT")
    goes("Second page")
    key("w", "CTRL")
    goes("R1 page")
    key("t", "CTRL")
    time.sleep(0.5)
    type_text(f"127.0.0.1:{PORT}/first")
    key("Return")
    goes("First page")
    key("1", "CTRL")
    goes("R1 page")
    key("t", "CTRL")
    until(title, "New Tab")
    time.sleep(0.8)
    pointer.move(left + width - 59, top + 26)
    time.sleep(0.3)
    pointer.click(left + width - 59, top + 27)
    others = ["chrome://newtab/", "first"]
    check("or its close button to close that", until(pages, others) == others, pages())
    time.sleep(0.5)
    card_there = pixel(round(width * 0.3), 40)
    check("which takes it away", card_there == pixel(round(width * 0.3), 90), card_there)
    key("Escape")
    key("w", "CTRL")
    goes("First page")
    type_text("hix")
    until(title, "hix")


@part
def go_recent(pointer):
    """With only the tab hix."""
    names = ["r1", "r2", "r3"]
    for name in names:
        url = f"http://127.0.0.1:{DEVTOOLS}/json/new?http://127.0.0.1:{PORT}/{name}"
        urllib.request.urlopen(urllib.request.Request(url, method="PUT")).close()
    until(pages, ["first", *names])
    goes = lambda wanted: until(title, wanted) == wanted
    # So that they were last used in that order.
    for number, name in [("4", "R3 page"), ("3", "R2 page"), ("2", "R1 page"), ("1", "hix")]:
        key(number, "CTRL")
        goes(name)
    keyboard = Keyboard()
    try:
        keyboard.press("Control")
        keyboard.tap("Tab")
        keyboard.release("Control")
        check("a tap of Ctrl+Tab goes to the tab used last", goes("R1 page"), title())
        time.sleep(0.6)
        type_text("k")
        check("which has the keyboard", goes("k"), title())
        key("BackSpace")
        keyboard.press("Control")
        keyboard.tap("Tab")
        keyboard.release("Control")
        check("and another goes back", goes("hix"), title())
        time.sleep(0.6)

        keyboard.press("Control")
        for _ in range(3):
            keyboard.tap("Tab")
            time.sleep(0.4)
        shot("108-held")
        keyboard.release("Control")
        check("held, more of them go further", goes("R3 page"), title())
        time.sleep(0.6)
        keyboard.press("Control")
        keyboard.tap("Tab")
        keyboard.release("Control")
        check("and a tap from there goes back to where that began", goes("hix"), title())
        time.sleep(0.6)

        keyboard.press("Control")
        keyboard.press("Shift")
        keyboard.tap("Tab")
        keyboard.release("Shift")
        keyboard.release("Control")
        check("with Shift, it's the one used longest ago", goes("R2 page"), title())
        time.sleep(0.6)
        before = title()
        keyboard.press("Control")
        keyboard.tap("Tab")
        time.sleep(0.5)
        keyboard.tap("Escape")
        keyboard.release("Control")
        check("Escape goes back to where it began", until(title, before) == before, title())
        time.sleep(0.6)
        key("1", "CTRL")
        goes("hix")
        keyboard.press("Control")
        for _ in range(2):
            keyboard.tap("Tab")
            time.sleep(0.3)
        keyboard.release("Control")
        time.sleep(0.6)
        key("w", "CTRL")
        check("closing the tab it went to goes back too", goes("hix"), title())
    finally:
        keyboard.close()
    for name in names:
        close_page(name)
    until(pages, ["first"])


def card():
    """Where the page is once the window has stepped back from it, or None for one with no room, as
    core/frontend/src/tabs/layout.rs has it."""
    (left, top), (width, height) = window()["at"], window()["size"]
    room = width - 420, height - 144
    scale = min(room[0] / width, room[1] / height)
    across, down = round(width * scale), round(height * scale)
    if across < 300 or down < 220:
        return None
    x, y = 380 + round((room[0] - across) / 2), round((height - down) / 2)
    return left + x, top + y, across, down


def place(rows, pins, row=None, pin=None, bar=None, what="row"):
    """The middle of a row, by its index, or of a pin, or `bar` points along the shelf bar, or of
    `what` else there is: a row's "close" button, the split's "spot", the "address", the "puzzle"
    piece or the "downloads"."""
    (left, top), (width, height) = window()["at"], window()["size"]
    list_height = 18 + 36 * rows
    across = 308 if card() else min(440, width - 64)
    x = left + (32 if card() else round((width - across) / 2))
    above = 48 + 44 * -(-pins // ((across + 8) // 44))
    highest = 72 + above
    panel = highest + max(round((height - highest - 96 - list_height) / 2), 0)
    below = panel + list_height
    header = top + panel - above + 20
    puzzle = x + across - 21, header
    spot = x + across - 20, top + below + 28
    address = x + 30, header
    downloads = x + 60, top + below + 48 + 28
    if pin is not None:
        return x + pin * 44 + 18, top + panel - 26
    if bar is not None:
        return x + bar, top + below + 28
    places = {"puzzle": puzzle, "spot": spot, "address": address, "downloads": downloads}
    middle = x + across - 27 if what == "close" else x + across / 2
    return places.get(what) or (middle, top + panel + 27 + 36 * row)


def open_tabs(rows, pins=2):
    key("s", "CTRL")
    time.sleep(0.6)
    return lambda **at: place(rows, pins, **at)


def kept():
    """The pins' pages, those on shelves with the shelf's name, and the shelves, as saved."""
    saved = json.loads((PROFILE / "Default/Preferences").read_text())["fiber"]
    shelves = {shelf["id"]: shelf["name"] for shelf in saved.get("shelves", [])}
    pins = [(pin["url"].split("/")[-1], shelves.get(pin.get("shelf"))) for pin in saved["pins"]]
    return pins, list(shelves.values())


def go_mouse(pointer):
    """With the tabs hixhoy and Second page open, the second one active, and two pins."""
    both = ["first", "second"]
    at = open_tabs(2)
    pointer.click(*at(row=0))
    check("a click on a row goes to its tab", until(title, "hixhoy") == "hixhoy", title())
    type_text("a")
    check("and the page gets keys", until(title, "hixhoya") == "hixhoya", title())

    at = open_tabs(2)
    pointer.drag(at(row=0), at(row=1))
    shot("12-dragged")
    key("Escape")
    key("1", "CTRL")
    check("dragging a tab down moves it", until(title, "Second page") == "Second page", title())

    at = open_tabs(2)
    x, y = at(row=1, what="close")
    pointer.move(x - 3, y)
    shot("13-close-button")
    pointer.click(x, y)
    check("a row's close button closes its tab", until(pages, ["second"]) == ["second"], pages())
    pointer.click(x, y + 300)
    type_text("b")
    check("a click outside closes the tabs", until(title, "b") == "b", title())

    at = open_tabs(1)
    pointer.move(*at(pin=0))
    time.sleep(0.5)
    shot("14-pins")
    pointer.click(*at(pin=1))
    opened = ["pin-two", "second"]
    check("a click on a pin opens its page", until(pages, opened) == opened, pages())
    check("and goes to it", until(title, "Pin-two page") == "Pin-two page", title())

    at = open_tabs(1)
    # The pointer is still there from the last time.
    x, y = at(pin=1)
    pointer.move(x + 2, y)
    time.sleep(0.6)
    shot("15-bead")
    pointer.click(x + 17, y - 17)
    check("its bead closes its tab", until(pages, ["second"]) == ["second"], pages())
    key("Escape")
    at = open_tabs(1)
    pointer.click(*at(what="address"))
    time.sleep(0.4)
    shot("16-address")
    type_text(f"127.0.0.1:{PORT}/first")
    key("Return")
    check("the address opens the omnibar", until(pages, ["first"]) == ["first"], pages())


def pick_in_menu(pointer, at, across, down):
    """Right-clicks at `at`, and then clicks that far from there, which is the menu's corner."""
    pointer.click(*at, button=RIGHT)
    time.sleep(0.3)
    pointer.move(at[0] + 40, at[1] + down)
    time.sleep(0.5)
    shot(f"21-menu-{across}-{down}")
    pointer.click(at[0] + across, at[1] + down)
    time.sleep(0.4)


def go_split(pointer):
    """With one tab, First page, and two pins that aren't open."""
    both = ["first", "second"]
    key("t", "CTRL")
    time.sleep(0.5)
    type_text(f"127.0.0.1:{PORT}/second")
    key("Return")
    until(pages, both)
    at = open_tabs(2)
    # Rested on first, for its page to be on its card, as it is for someone who isn't in a hurry.
    x, y = at(row=0)
    pointer.move(x, y)
    pointer.move(x + 2, y)
    time.sleep(1)
    pointer.drag((x + 2, y), at(what="spot"))
    time.sleep(0.6)
    shot("23-split-tabs")
    if page := card():
        left, top = window()["at"]
        half = lambda share: pixel(round(page[0] - left + page[2] * share), round(page[1] - top + page[3] * 0.7))
        is_page = lambda color: any(
            all(abs(a - b) < 12 for a, b in zip(color, one)) for one in ((0x33, 0x66, 0xCC), (0x11, 0x77, 0x44))
        )
        both_there = lambda: is_page(half(0.25)) and is_page(half(0.75))
        check("the two are on the card at once", until(both_there, True), (half(0.25), half(0.75)))
    key("Escape")
    (left, top), (width, height) = window()["at"], window()["size"]
    halves = lambda: [round(widths.get(page, 0) / width, 1) for page in both]
    check("a tab dropped on the spot shows beside", until(halves, [0.5, 0.5]) == [0.5, 0.5], widths)
    shot("24-split")
    middle, y = left + width / 2, top + height * 0.5
    pointer.drag((middle, y), (left + width * 0.3, y))
    check("dragging the gap resizes them", until(halves, [0.7, 0.3]) == [0.7, 0.3], widths)
    shot("28-split-dragged")
    check("the gap is drawn", pixel(round(width * 0.3), 3) == (0x1C, 0x1C, 0x20))
    pointer.drag((left + width * 0.3, y), (left + 5, y))
    least = lambda: widths["second"]
    check("to no less than 280", until(least, 280) == 280, widths)
    pointer.click(left + 285, y)
    pointer.click(left + 285, y)
    check("and a double click evens them", until(halves, [0.5, 0.5]) == [0.5, 0.5], widths)
    for x, name in [(0.9, "First page"), (0.1, "Second page")]:
        pointer.click(left + width * x, top + height * 0.9)
        check(f"a click on {name} goes to it", until(title, name) == name, title())
    if page:
        url = f"http://127.0.0.1:{DEVTOOLS}/json/new?http://127.0.0.1:{PORT}/out"
        urllib.request.urlopen(urllib.request.Request(url, method="PUT")).close()
        until(title, "Out page")
        time.sleep(0.6)
        open_tabs(2)
        is_out = lambda: all(abs(a - b) < 12 for a, b in zip(half(0.25), (0xAA, 0x33, 0x33)))
        beside = lambda: is_out() and is_page(half(0.75))
        check("another tab takes the left of the card", until(beside, True), (half(0.25), half(0.75)))
        key("Up")
        check("and the right stays as others go by", until(both_there, True), (half(0.25), half(0.75)))
        shot("28-split-other")
        time.sleep(0.6)
        check("whose pages are as wide as they'll be", halves() == [0.5, 0.5], widths)
        key("Return")
        check("which is what it lands on", until(title, "Second page") == "Second page", title())
        close_page("out")
        until(pages, both)
    at = open_tabs(1)
    pick_in_menu(pointer, at(what="spot"), 40, 47)
    key("Escape")
    whole = lambda: halves()[1]
    check("its menu separates them", until(whole, 1.0) == 1.0 and pages() == both, widths)
    key("w", "CTRL")
    until(pages, ["first"])


def go_shelves(pointer):
    """With one tab, First page, and two pins that aren't open. Leaves First page pinned."""
    both = ["first", "second"]
    # Along the bar: its button while there's only Home, and then the first shelf.
    button, shelf = 65, 70

    def menu(at, across, down):
        pick_in_menu(pointer, at, across, down)

    key("t", "CTRL")
    time.sleep(0.5)
    type_text(f"127.0.0.1:{PORT}/second")
    key("Return")
    until(pages, both)
    at = open_tabs(2)
    pointer.click(*at(bar=button))
    time.sleep(0.5)
    type_text("read")
    shot("19-naming")
    key("Return")
    key("Escape")

    at = open_tabs(2)
    pointer.drag(at(row=0), at(bar=shelf))
    time.sleep(0.5)
    key("Right")
    shot("20-shelf")
    key("w", "CTRL")
    check("a page on a shelf closes", until(pages, ["second"]) == ["second"], pages())
    key("Return")
    check("and opens again from there", until(pages, both) == both, pages())
    check("and is gone to", until(title, "First page") == "First page", title())

    # They open on the shelf that the active tab is on.
    at = open_tabs(1)
    menu(at(row=0), 215, 75)
    key("Escape")
    at = open_tabs(2)
    # Home, it's an ordinary tab, and the first.
    menu(at(row=0), 40, 58)
    key("Escape")
    at = open_tabs(1, 3)
    menu(at(bar=shelf), 40, 58)
    key("z", "CTRL")
    time.sleep(0.4)
    key("Escape")
    at = open_tabs(1, 3)
    menu(at(bar=shelf), 40, 19)
    type_text("kept")
    key("Return")
    key("Escape")
    check("moving a page Home and pinning it leaves its tab", pages() == both, pages())
    wanted = ([("pin-one", None), ("pin-two", None), ("first", None)], ["kept"])
    check("the pins and shelves are saved", until(kept, wanted, 20) == wanted, kept())

    at = open_tabs(1, 3)
    menu(at(bar=shelf), 40, 58)
    shot("22-deleted")
    key("Escape")
    wanted = (wanted[0], [])
    check("a deleted shelf goes as the tabs close", until(kept, wanted, 20) == wanted, kept())
    # The keys count the tabs that aren't pins'.
    key("1", "CTRL")
    until(title, "Second page")
    key("w", "CTRL")
    left = ["chrome://newtab/", "first"]
    check("closing the last tab but a pin's leaves a new one", until(pages, left) == left, pages())


def go_many(pointer):
    """With a new tab, and the tab First page, pinned."""
    many = sorted(["chrome://newtab/", "first", *(f"p{i}" for i in range(30))])
    for i in range(30):
        url = f"http://127.0.0.1:{DEVTOOLS}/json/new?http://127.0.0.1:{PORT}/p{i}"
        urllib.request.urlopen(urllib.request.Request(url, method="PUT")).close()
    check("30 more tabs open", until(pages, many, 10) == many, pages())
    key("1", "CTRL")
    time.sleep(0.5)
    key("s", "CTRL")
    time.sleep(0.6)
    (left, top), (width, height) = window()["at"], window()["size"]
    x, _ = place(32, 1, row=0)
    pointer.move(x, top + height / 2)
    shot("17-many")
    pointer.wheel(8)
    time.sleep(0.6)
    shot("18-scrolled")
    size = f"{round(x) - 140},{top + round(height * 0.3)} 280x300"
    listed = lambda: subprocess.check_output(["grim", "-g", size, "-t", "ppm", "-"])
    before = listed()
    pointer.fingers(0, -60, 4)
    time.sleep(0.1)
    lifted = listed()
    check("fingers scroll the tabs", lifted != before)
    time.sleep(0.8)
    check("which coast after them", listed() != lifted)
    key("Escape")


def go():
    monitor = json.loads(subprocess.check_output(["hyprctl", "monitors", "-j"]))[0]
    pointer = Pointer(*(round(monitor[side] / monitor["scale"]) for side in ("width", "height")))
    check("a Fiber window opens", until(lambda: window() is not None, True, 15))
    time.sleep(1.5)
    shot("1-new-tab")
    type_text(f"127.0.0.1:{PORT}/first")
    shot("2-typed")
    key("Return")
    check("Enter opens the address", until(pages, ["first"]) == ["first"], pages())
    check("the window has the page's title", until(title, "First page") == "First page", title())
    type_text("hi")
    check("the page gets keys once the omnibar closes", until(title, "hi") == "hi", title())
    shot("3-page")

    key("l", "CTRL")
    shot("4-address")
    type_text("firs")
    shot("5-suggestions")
    key("Escape")
    type_text("x")
    check("and again after Escape", until(title, "hix") == "hix", title())

    only = sys.argv[1:]
    for name in only or parts:
        if name in NEED_GI and not gi:
            print("--  ", name, "needs Python's gi")
        else:
            parts[name](pointer)
    if only:
        return
    key("t", "CTRL")
    time.sleep(0.5)
    shot("6-second-tab")
    type_text(f"127.0.0.1:{PORT}/second")
    key("Return")
    both = ["first", "second"]
    check("Ctrl+T opens a tab", until(pages, both) == both, pages())
    key("1", "CTRL")
    check("Ctrl+1 goes to the first tab", until(title, "hix") == "hix", title())
    key("2", "CTRL")
    until(title, "Second page")
    key("w", "CTRL")
    check("Ctrl+W closes the tab", until(pages, ["first"]) == ["first"], pages())
    key("t", "CTRL|SHIFT")
    check("Ctrl+Shift+T brings it back", until(pages, both) == both, pages())

    go_tabs()
    go_mouse(pointer)
    go_split(pointer)
    go_shelves(pointer)
    go_many(pointer)

    key("F11")
    full = until(lambda: window()["fullscreen"] > 0, True)
    check("F11 fills the screen", full)
    shot("7-fullscreen")
    key("F11")
    check("and lets go of it", until(lambda: window()["fullscreen"], 0) == 0)

    for mods, name in [("CTRL", "Ctrl+N"), ("CTRL|SHIFT", "Ctrl+Shift+N")]:
        key("n", mods)
        check(f"{name} opens a window", until(lambda: len(windows()), 2) == 2)
        time.sleep(1)
        type_text(f"127.0.0.1:{PORT}/{name[-3:-2]}")
        shot(f"8-{name}")
        key("w", "CTRL|SHIFT")
        check("and closing it leaves the first", until(lambda: len(windows()), 1) == 1)


def register_app():
    """An app that the extension can talk to, with Chrome alone."""
    extension = ROOT / "tests/extension"
    digest = hashlib.sha256(str(extension).encode()).hexdigest()[:32]
    name = "".join(chr(ord("a") + int(digit, 16)) for digit in digest)
    app = OUT / "app.py"
    shutil.copy(ROOT / "tests/linux/native_host.py", app)
    hosts = CONFIG / "google-chrome/NativeMessagingHosts"
    hosts.mkdir(parents=True)
    host = {"name": "fiber.test", "description": "A test", "path": str(app), "type": "stdio"}
    host["allowed_origins"] = [f"chrome-extension://{name}/"]
    (hosts / "fiber.test.json").write_text(json.dumps(host))


def main():
    shutil.rmtree(OUT, ignore_errors=True)
    pins = [
        {"id": name, "url": f"http://127.0.0.1:{PORT}/pin-{name}", "title": f"Pin {name}"}
        for name in ("one", "two")
    ]
    (PROFILE / "Default").mkdir(parents=True)
    register_app()
    # Into the folder, as asking where would open a window of the desktop's.
    download = {"prompt_for_download": False, "default_directory": str(DOWNLOADS)}
    preferences = {"fiber": {"pins": pins}, "download": download}
    (PROFILE / "Default/Preferences").write_text(json.dumps(preferences))
    serve()
    threading.Thread(target=watch_windows, daemon=True).start()
    with open(OUT / "fiber.log", "w") as log:
        run = [ROOT / "scripts/run.sh", f"--remote-debugging-port={DEVTOOLS}"]
        run.append(f"--load-extension={ROOT / 'tests/extension'}")
        app = subprocess.Popen(run, stdout=log, stderr=log)
        try:
            go()
            key("w", "CTRL|SHIFT")
            check("closing the window quits", app.wait(10) == 0, app.returncode)
        finally:
            if app.poll() is None:
                app.kill()
    print("all passed" if not failed else f"{len(failed)} failed")


main()
