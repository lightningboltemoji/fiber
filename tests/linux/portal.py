"""A desktop's settings of our own, on a bus of our own, as its portal tells them."""

import os
import subprocess
import sys

# Without what a session's bus could start, which would be the desktop's own.
BUS = """<busconfig><type>session</type><listen>unix:tmpdir=/tmp</listen><policy context="default">
<allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>"""
NAME, PATH = "org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop"
SETTINGS = "org.freedesktop.portal.Settings"
APPEARANCE, GNOME = "org.freedesktop.appearance", "org.gnome.desktop.interface"


class Portal:
    """`env` has what's started with it use it. `set("dark")`, "light", "still" or "moving"."""

    def __init__(self, folder):
        config = folder / "bus.conf"
        config.write_text(BUS)
        self.bus = subprocess.Popen(
            ["dbus-daemon", f"--config-file={config}", "--nofork", "--print-address"], stdout=subprocess.PIPE, text=True
        )
        self.env = {"DBUS_SESSION_BUS_ADDRESS": self.bus.stdout.readline().strip()}
        self.portal = subprocess.Popen(
            [sys.executable, __file__], env=os.environ | self.env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True
        )
        self.portal.stdout.readline()

    def set(self, what):
        self.portal.stdin.write(what + "\n")
        self.portal.stdin.flush()

    def close(self):
        self.portal.kill()
        self.bus.kill()


def serve():
    from gi.repository import Gio, GLib

    values = {APPEARANCE: {"color-scheme": GLib.Variant("u", 2)}, GNOME: {"enable-animations": GLib.Variant("b", True)}}
    words = {
        "dark": (APPEARANCE, "color-scheme", GLib.Variant("u", 1)),
        "light": (APPEARANCE, "color-scheme", GLib.Variant("u", 2)),
        "still": (GNOME, "enable-animations", GLib.Variant("b", False)),
        "moving": (GNOME, "enable-animations", GLib.Variant("b", True)),
    }
    interface = Gio.DBusNodeInfo.new_for_xml(
        f"""<node><interface name="{SETTINGS}">
        <method name="ReadAll"><arg type="as" direction="in"/><arg type="a{{sa{{sv}}}}" direction="out"/></method>
        <signal name="SettingChanged"><arg type="s"/><arg type="s"/><arg type="v"/></signal>
        </interface></node>"""
    ).interfaces[0]
    loop = GLib.MainLoop()

    def call(_, __, ___, ____, method, _____, invocation):
        invocation.return_value(GLib.Variant("(a{sa{sv}})", (values,)))

    def hear(_, __):
        told = os.read(sys.stdin.fileno(), 4096).decode().split()
        for word in told:
            space, key, value = words[word]
            values[space][key] = value
            bus.emit_signal(None, PATH, SETTINGS, "SettingChanged", GLib.Variant("(ssv)", (space, key, value)))
        return bool(told)

    bus = Gio.bus_get_sync(Gio.BusType.SESSION)
    bus.register_object(PATH, interface, call, None, None)
    Gio.bus_own_name_on_connection(bus, NAME, Gio.BusNameOwnerFlags.NONE, lambda *_: print("ready", flush=True), None)
    GLib.io_add_watch(sys.stdin, GLib.IO_IN, hear)
    loop.run()


if __name__ == "__main__":
    serve()
