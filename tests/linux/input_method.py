"""An input method of our own, over Wayland's input-method protocol, as for writing Japanese."""

import struct
import threading

from wayland import Connection, string

SEAT, MANAGER, METHOD = 4, 5, 6
ACTIVATE, DEACTIVATE, SURROUNDING, CONTENT, DONE = 0, 1, 2, 4, 5


class InputMethod(Connection):
    def __init__(self):
        super().__init__()
        # Whether a text field has the keyboard, what's around its caret, and what it's for.
        self.is_active, self.around, self.purpose = False, "", 0
        self.serial = 0
        self.bind("wl_seat", SEAT, 1)
        self.bind("zwp_input_method_manager_v2", MANAGER)
        self.send(MANAGER, 0, SEAT, METHOD)
        threading.Thread(target=self.listen, daemon=True).start()

    def listen(self):
        coming = {}
        for sender, event, body in self.events():
            if sender != METHOD:
                continue
            if event == ACTIVATE:
                coming = {"is_active": True, "around": "", "purpose": 0}
            elif event == DEACTIVATE:
                coming["is_active"] = False
            elif event == SURROUNDING:
                length = struct.unpack("<I", body[:4])[0]
                coming["around"] = body[4 : 4 + length - 1].decode()
            elif event == CONTENT:
                coming["purpose"] = struct.unpack("<II", body)[1]
            elif event == DONE:
                self.serial += 1
                self.__dict__.update(coming)

    def compose(self, text):
        """Shows it in the field, underlined, with the caret after it."""
        end = len(text.encode())
        self.send(METHOD, 1, string(text), end, end)
        self.send(METHOD, 3, self.serial)

    def commit(self, text):
        self.send(METHOD, 0, string(text))
        self.send(METHOD, 3, self.serial)

    def close(self):
        self.send(METHOD, 6)
        self.socket.close()
