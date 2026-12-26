"""Just enough of Wayland to use a protocol or two of the compositor's."""

import os
import socket
import struct

DISPLAY, REGISTRY, SYNC = 1, 2, 3


def string(text):
    data = text.encode() + b"\0"
    return struct.pack("<I", len(data)) + data + b"\0" * (-len(data) % 4)


class Connection:
    """Objects are the numbers that whoever asks for them gives them, from 4 on."""

    def __init__(self):
        self.socket = socket.socket(socket.AF_UNIX)
        self.socket.connect(f"{os.environ['XDG_RUNTIME_DIR']}/{os.environ['WAYLAND_DISPLAY']}")
        self.buffer = b""
        self.send(DISPLAY, 1, REGISTRY)
        self.send(DISPLAY, 0, SYNC)
        self.globals = {}
        for sender, _, body in self.events():
            if sender == SYNC:
                break
            if sender == REGISTRY:
                name, length = struct.unpack("<II", body[:8])
                interface = body[8 : 8 + length - 1].decode()
                self.globals[interface] = (name, *struct.unpack("<I", body[-4:]))

    def send(self, target, request, *args):
        body = b"".join(a if isinstance(a, bytes) else struct.pack("<i", a) for a in args)
        self.socket.sendall(struct.pack("<II", target, (8 + len(body)) << 16 | request) + body)

    def bind(self, interface, target, version=None):
        name, newest = self.globals[interface]
        self.send(REGISTRY, 0, name, string(interface), version or newest, target)

    def events(self):
        """Each one's sender, its number, and what's in it, as they come."""
        while True:
            while len(self.buffer) >= 8:
                sender, header = struct.unpack("<II", self.buffer[:8])
                if len(self.buffer) < header >> 16:
                    break
                body, self.buffer = self.buffer[8 : header >> 16], self.buffer[header >> 16 :]
                yield sender, header & 0xFFFF, body
            try:
                data = self.socket.recv(65536)
            except OSError:
                return
            if not data:
                return
            self.buffer += data
