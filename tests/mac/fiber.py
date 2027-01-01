#!/usr/bin/env python3
"""Drives Fiber in a Mac of its own (vm.sh), with its keys and mouse, and checks what accessibility
and Chrome say of it. Pictures go to out/.

Usage: make test-mac VM=<name> ONLY="part...", each a `go_` below, or else it's all of it.
"""

import sys
import time

from checks import PORT, check, failed, pages, targets, until
from drive import DOWNLOADS, FIBER, OUT
from drive import click, click_at, click_tab, drive, fingers, go_to, has, hold, in_omnibar, key, look_same, press
from drive import running, shot, shows, start, stop, tap, title, type_text, windows
from web_pages import let_go, serve

# By name, in the order they run.
parts = {}


def part(run):
    parts[run.__name__.removeprefix("go_")] = run
    return run


def is_title(wanted, seconds=3):
    return until(title, wanted, seconds) == wanted


def are_pages(*wanted):
    return until(pages, sorted(wanted)) == sorted(wanted)


def count(wanted):
    return until(lambda: len(windows()), wanted) == wanted


def tabs():
    """Opens them, if they aren't."""
    if not has('desc="Tabs"'):
        key("cmd+s", 0.8)


@part
def go_omnibar():
    start("first")
    key("cmd+l", 0.7)
    check("Cmd+L has the address", has('value="127.0.0.1:8123/first"'))
    type_text("firs")
    shot("omnibar")
    check("and suggestions", has("firs, Google Search", "First page, 127.0.0.1:8123/first"))
    key("escape")
    type_text("hix")
    check("the page has the keyboard after", is_title("hix"), title())
    go_to("second", by="cmd+t")
    check("Cmd+T opens a tab", are_pages("first", "second") and is_title("Second page"), pages())
    key("cmd+l")
    type_text("firs")
    key("tab", 0.1)
    key("tab")
    key("return", 0.8)
    check("an open page can be switched to", is_title("hix"), title())
    check("which opens nothing", are_pages("first", "second"), pages())
    go_to("words/one/two", by="cmd+t")
    key("cmd+l", 0.6)
    numbered = lambda: has('value="2"')
    check("a URL's parts have no numbers", not numbered())
    hold("\\r", "option", 0.4)
    time.sleep(1)
    key("cmd+l", 0.6)
    check("nor once Option+Return has let go of Option in the page", in_omnibar() and not numbered())


@part
def go_tabs():
    start("first", "second", "third")
    tabs()
    shot("tabs")
    key("down")
    key("return", 0.6)
    check("the arrows and Return go to a tab", is_title("Second page"), title())
    key("cmd+3")
    check("so does Cmd+3", is_title("Third page"), title())
    key("cmd+w", 0.6)
    check("Cmd+W closes one", are_pages("first", "second"), pages())
    key("cmd+shift+t", 1)
    check("and Cmd+Shift+T brings it back", are_pages("first", "second", "third"), pages())
    for times in range(1, 5):
        for _ in range(times):
            drive("key", "cmd+s")
        time.sleep(0.8)
        said = shows()
        same = ('desc="Tabs"' in said) == ("16x16" in said)
        check(f"the window's buttons come and go with the tabs ({times})", same)

    start("first", "second")
    tabs()
    click_tab("Second page", "--right")
    check("a tab can be pinned", press("Pin tab", "AXMenuItem") and has("Second page, Pinned"))
    click_tab("Second page", "--right")
    check("and unpinned", press("Unpin", "AXMenuItem") and has("Second page, 127"))
    start("first", "second")
    tabs()
    click_tab("Second page", "--right")
    shown = press("Show on right", "AXMenuItem") and has("Second page, On the right")
    check("or shown beside another", shown)
    key("escape", 0.6)
    shot("split")


@part
def go_idle():
    start("first", "second")
    # Only the list, as a seam in the page on its card may be drawn a little differently.
    (left, top, _, height) = windows()[0][1]
    area = f"{left},{top},370,{height}"
    tabs()
    shot("idle-before", area)
    key("escape")
    # Past UiSurfaceMac's kIdleTime.
    time.sleep(12)
    tabs()
    shot("idle-after", area)
    # Accessibility has it all even while none of it's drawn.
    same = look_same("idle-before", "idle-after")
    check("the tabs look the same once their memory has gone and come back", same)


@part
def go_page():
    start("words")
    key("cmd+f", 0.6)
    type_text("fiber", 0.8)
    shot("find")
    check("the find bar counts", has("1 of 3"))
    key("return")
    key("escape", 0.6)
    type_text("s")
    check("and goes to the next", is_title("at 2"), title())
    key("cmd+g")
    key("escape")
    type_text("s")
    check("as Cmd+G does", is_title("at 3"), title())

    start("slow")
    (left, top, width, height) = windows()[0][1]
    link = left + width // 2, top + height * 4 // 5
    drive("move", f"{link[0]},{link[1]}")
    time.sleep(0.8)
    shot("link")
    click_at(*link, "--right")
    shot("link-menu")
    key("down")
    key("return", 1.2)
    check("a link's menu opens it in a tab", are_pages("second", "slow"), pages())
    check("and a notice says so", has("Opened Second page"))
    shot("opened-tab")
    click("Second page")
    check("which goes to it", is_title("Second page"), title())

    start("out")
    (left, top, width, height) = windows()[0][1]
    click_at(left + width // 3, top + height // 2, wait=1.5)
    shot("peek")
    check("a link that asks for a tab peeks", is_title("Words page"), title())
    click_at(left + 15, top + height // 2)
    check("a click beside it closes it", are_pages("out"), pages())
    click_at(left + width // 3, top + height // 2, wait=1.5)
    check("Expand makes it a tab", press("Expand") and not has('desc="Expand"'))

    start("keys")
    key("cmd+s", 0.7)
    check("the page doesn't get Cmd+S", title() == "Keys page" and has('desc="Tabs"'), title())
    key("escape")
    press("Key Passthrough", "AXMenuItem")
    key("cmd+s")
    check("until it's given the keyboard", is_title("got s"), title())


@part
def go_swipe():
    start("first")
    go_to("second")
    go_to("third")
    (left, top, width, height) = windows()[0][1]
    drive("move", f"{left + width // 2},{top + height * 2 // 3}")
    fingers(0.7 * width, 0)
    check("two fingers swipe back", is_title("Second page"), title())
    fingers(-0.7 * width, 0)
    check("and forward", is_title("Third page"), title())
    fingers(0.1 * width, 0)
    check("but not by a little", title() == "Third page", title())


@part
def go_typing():
    start("first")
    key("cmd+l", 0.6)
    type_text("caf")
    key("option+e", 0.1)
    key("e")
    check("a dead key composes a letter", has('value="café"'))
    type_text(" one two")
    key("option+left", 0.1)
    type_text("x")
    check("Option+Left goes back a word", has('value="café one xtwo"'))
    key("cmd+a", 0.1)
    key("cmd+c", 0.1)
    key("cmd+right", 0.1)
    key("cmd+v")
    check("Cmd+C and Cmd+V copy and paste", has('value="café one xtwocafé one xtwo"'))
    key("control+a", 0.1)
    type_text("z")
    key("control+e", 0.1)
    type_text("z")
    check("Control+A and Control+E go to its ends", has('value="zcafé', 'xtwoz"'))
    press("Select All", "AXMenuItem", 0.2)
    press("Cut", "AXMenuItem", 0.4)
    check("and so does the Edit menu", has("AXTextField") and not has("xtwo"))


@part
def go_column():
    """Where the window goes as its tabs open and close."""
    start("first", "second", "words")
    key("cmd+3", 0.8)
    key("cmd+1", 0.8)
    tap("\t", "control")
    check("Control+Tab goes to the tab used last", is_title("Words page"), title())
    tap("\t", "control")
    check("and back", is_title("First page"), title())
    hold("\t", "control", 1)
    time.sleep(0.8)
    check("letting go of Control closes the tabs", not has('desc="Tabs"'))
    key("cmd+1", 0.8)
    key("cmd+3", 0.8)
    shot("column-switched")
    key("cmd+w", 1)
    check("closing a tab goes back to where it was jumped to from", is_title("First page"), title())
    key("cmd+shift+t", 1.5)
    check("bringing it back shows it", is_title("Words page"), title())
    tabs()
    shot("column-back")
    key("escape", 0.8)
    key("cmd+t", 1)
    shot("column-new-tab")
    key("escape", 0.8)
    check("Escape drops a new tab", are_pages("first", "second", "words") and is_title("Words page"), pages())


@part
def go_shortcuts():
    """The browser's, while the UI has the keyboard."""
    start("first", "second")
    key("cmd+l", 0.6)
    key("cmd+2", 0.8)
    check("Cmd+2 leaves the omnibar for the tab", title() == "Second page" and not in_omnibar(), title())
    key("cmd+l", 0.6)
    tap("\t", "control")
    check("so does Control+Tab", title() == "First page" and not in_omnibar(), title())
    tabs()
    key("cmd+option+right", 0.8)
    check("Cmd+Option+Right goes on under the tabs", title() == "Second page" and has("New Shelf"), title())
    key("cmd+t", 1)
    check("Cmd+T closes them for the omnibar", in_omnibar() and not has("New Shelf"))
    key("return", 0.5)
    check("Return there with nothing typed does nothing", in_omnibar())
    type_text(f"127.0.0.1:{PORT}/words")
    key("cmd+return", 1.2)
    opened = [page for page in pages() if page == "words"]
    check("Cmd+Return opens it behind", opened == ["words"] and title() == "New Tab", (pages(), title()))
    key("escape", 0.5)
    key("cmd+1", 0.8)

    tabs()
    click_tab("Second page", "--control")
    shot("tab-menu")
    check("Control and a click open a tab's menu", has("Show on right") and title() == "First page", title())
    key("escape", 0.4)
    key("escape", 0.6)
    key("cmd+l", 0.6)
    key("option+1", 0.2)
    type_text("z")
    check("Option+1 selects up to a part of the URL", has('value="z"'))
    key("cmd+a", 0.1)
    key("cmd+c", 0.1)
    click("Search or enter address", "--right", role="AXTextField")
    shot("field-menu")
    click("Paste", role="AXMenuItem")
    click("Search or enter address", "--right", role="AXTextField")
    click("Select All", role="AXMenuItem")
    type_text("a")
    check("a field has a menu", has('value="a"') and in_omnibar())


@part
def go_full_screen():
    start("full", "second")
    tabs()
    click_tab("Second page", "--right")
    press("Show on right", "AXMenuItem")
    key("escape", 0.6)
    (left, top, width, height) = windows()[0][1]
    click_at(left + width // 4, top + height // 2, wait=3)
    shot("full-screen-split")
    wide = lambda: int(title().removeprefix("Full "))
    check("a page of a split fills the screen", wide() > width, title())
    key("cmd+s", 0.8)
    check("where there are no tabs to show", not has("New Shelf"))
    key("escape", 3)
    check("and goes back beside the other", wide() < width / 2, title())


@part
def go_prompts():
    start("ask")

    def ask(what):
        type_text(what, 1.6)

    ask("c")
    key("return")
    check("Return answers a page's confirm()", is_title("told true"), title())
    ask("p")
    type_text("new")
    shot("prompt")
    key("return")
    check("its prompt() gets what's typed", is_title("told new"), title())
    ask("n")
    shot("permission")
    key("return")
    check("Return doesn't allow a permission", title() == "told new", title())
    check("Allow does", press("Allow") and is_title("told granted"), title())
    ask("g")
    key("escape")
    check("Escape dismisses one", is_title("told 1"), title())
    ask("u")
    check("the page has the keyboard again", is_title("told ready"), title())
    key("cmd+w", 1.4)
    shot("leave")
    key("escape", 0.6)
    check("a page can have you stay", pages() == ["ask"], pages())
    hold("q", "command", 1)
    time.sleep(1)
    shot("leave-quitting")
    key("escape", 0.6)
    check("and not quit", pages() == ["ask"] and running())
    go_to("secret", by="cmd+t")
    type_text("ada")
    key("tab")
    type_text("love lace")
    shot("sign-in")
    key("return")
    check("signing in to a site", is_title("Secret page"), title())


@part
def go_downloads():
    files = lambda: sorted(file.name for file in DOWNLOADS.glob("*") if ".crd" not in file.name)
    going = lambda: len(list(DOWNLOADS.glob("*.crdownload")))
    let_go.clear()
    start("first")
    go_to("file/done.pdf")
    check("a file downloads", until(files, ["done.pdf"]) == ["done.pdf"], files())
    go_to("file/slow.iso")
    go_to("file/slow.zip")
    check("two more start", until(going, 2) == 2, going())
    tabs()
    click("Downloads")
    shot("downloads")
    check("they're listed", has("slow.iso", "slow.zip", "done.pdf"))
    key("escape")
    key("escape")
    hold("q", "command", 1)
    time.sleep(1)
    shot("downloads-quitting")
    check("quitting waits for them", has("2 downloads left") and running())
    let_go.set()
    check("and then does", until(running, False, 8) is False)
    everything = ["done.pdf", "slow.iso", "slow.zip"]
    check("with all of them whole", files() == everything, files())


@part
def go_extensions():
    start("first")
    opened = lambda name: any(target["url"].endswith(name) for target in targets())

    def popup():
        tabs()
        press("Extensions")
        press("Fiber Test", wait=1.2)

    popup()
    shot("popup")
    check("an extension's popup opens", opened("popup.html"))
    key("escape", 0.6)
    check("and Escape closes it", until(lambda: opened("popup.html"), False) is False)
    key("escape", 0.8)

    def extension_window():
        popup()
        type_text("w", 1.5)
        for _ in range(3):
            key("escape")
        (left, top, width, _) = windows()[0][1]
        # Its field.
        click_at(left + width - 198, top + 99)

    extension_window()
    shot("extension-window")
    check("its window is a bubble in this one", len(windows()) == 1 and opened("window.html"))
    key("cmd+w", 0.8)
    check("Cmd+W closes it", are_pages("first"), pages())
    type_text("hi")
    check("and the page has the keyboard", is_title("hi"), title())
    extension_window()
    type_text("r", 1.5)
    shot("extension-gone")
    check("which goes with its extension", are_pages("first"), pages())
    type_text("x")
    check("and leaves the page the keyboard", is_title("hix"), title())


@part
def go_windows():
    start("first")
    key("cmd+n", 1)
    shot("new-window")
    check("Cmd+N opens a window", count(2))
    key("escape")
    key("cmd+w", 0.6)
    asked = len(windows()) == 2 and has("⌘W again to close window")
    check("Cmd+W on its last New Tab page asks", asked)
    key("cmd+w", 0.6)
    check("and again closes it", count(1))
    key("cmd+shift+n", 1)
    check("Cmd+Shift+N opens an Incognito one", count(2) and has("Incognito"))
    shot("incognito")
    key("escape")
    key("cmd+shift+w", 0.6)
    check("Cmd+Shift+W closes it", count(1))
    key("cmd+m", 0.8)
    check("Cmd+M minimizes one", count(0))


@part
def go_profiles():
    start("first")
    key("cmd+shift+m", 1)
    shot("profiles")
    # The other way there may be one to import from Chrome.
    key("right")
    key("right")
    key("return", 0.9)
    type_text("plax")
    # Within it, to have it be "play".
    key("backspace", 0.1)
    type_text("y")
    key("left", 0.1)
    shot("new-profile")
    check("the arrows and Return go to a new profile's name", has('value="play"'))
    key("return", 1)
    check("and Return makes it, in a window", until(lambda: len(windows()), 2, 10) == 2)
    key("escape")
    key("cmd+shift+m", 1)
    check("where it's the current one", has("play, current profile", "Your Fiber"))


@part
def go_palette():
    start("words", "second")
    key("cmd+2")
    key("cmd+p", 0.6)
    type_text("third fiber", 0.8)
    shot("palette")
    key("return", 1)
    check("a page by its text", is_title("Words page"), title())
    type_text("s")
    check("which is found in it", is_title("at 3"), title())
    key("cmd+p", 0.6)
    type_text("new tab", 0.6)
    key("return", 1)
    check("a command", is_title("New Tab"), title())


@part
def go_sessions():
    start("first", "second")
    key("cmd+n", 0.8)
    type_text("127.0.0.1:8123/third")
    key("return", 1.5)
    everything = ["first", "second", "third"]
    stop("INT")
    start(keep=True)
    check("quitting and opening it brings all back", count(2) and are_pages(*everything), pages())
    stop("9")
    start(keep=True)
    check("so does a crash", count(2) and are_pages(*everything), pages())
    stop("9")
    start(keep=True)
    shot("reopen")
    check("a second one asks first", has("Fiber quit while reopening your windows"), pages())
    press("Reopen Windows", wait=2)
    check("and then does", count(2) and are_pages(*everything), pages())


def main():
    for picture in OUT.glob("*.png"):
        picture.unlink()
    serve()
    only = sys.argv[1:]
    for name in only or parts:
        parts[name]()
    drive("quit", FIBER, "--force")
    print("all passed" if not failed else f"{len(failed)} failed")
    sys.exit(bool(failed))


main()
