"""A keyboard of our own, over Wayland's virtual-keyboard protocol, for keys that are held: Hyprland's
own come up again at once, and it says nothing of the modifiers."""

import os
import socket
import struct
import tempfile
import time

from wayland import DISPLAY, SYNC, Connection

SEAT, MANAGER, KEYBOARD, DONE = 4, 5, 6, 7
KEYMAP = """xkb_keymap {
  xkb_keycodes { include "evdev+aliases(qwerty)" };
  xkb_types { include "complete" };
  xkb_compat { include "complete" };
  xkb_symbols { include "pc+us+inet(evdev)" };
};
"""
# As Linux numbers them, and the modifiers' bits.
KEYS = {"Escape": 1, "Tab": 15, "Control": 29, "Shift": 42}
BITS = {"Shift": 1, "Control": 4}


class Keyboard(Connection):
    def __init__(self):
        super().__init__()
        self.held = set()
        self.bind("wl_seat", SEAT, 1)
        self.bind("zwp_virtual_keyboard_manager_v1", MANAGER)
        self.send(MANAGER, 0, SEAT, KEYBOARD)
        with tempfile.TemporaryFile() as file:
            file.write(KEYMAP.encode() + b"\0")
            file.flush()
            size = file.tell()
            message = struct.pack("<IIII", KEYBOARD, 16 << 16, 1, size)
            socket.send_fds(self.socket, [message], [os.dup(file.fileno())])
        # Until the compositor has it.
        self.send(DISPLAY, 0, DONE)
        for sender, _, _ in self.events():
            if sender == DONE:
                break

    def press(self, name, down=True):
        self.held = self.held | {name} if down else self.held - {name}
        now = int(time.monotonic() * 1000) & 0x7FFFFFFF
        self.send(KEYBOARD, 1, now, KEYS[name], int(down))
        self.send(KEYBOARD, 2, sum(BITS.get(held, 0) for held in self.held), 0, 0, 0)
        time.sleep(0.02)

    def release(self, name):
        self.press(name, down=False)

    def tap(self, name):
        self.press(name)
        self.release(name)

    def close(self):
        self.send(KEYBOARD, 3)
        self.socket.close()
