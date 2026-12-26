"""A mouse of our own, over Wayland's wlr-virtual-pointer protocol: Hyprland can send keys, but
not clicks."""

import time

from wayland import Connection

MANAGER, POINTER = 4, 5
LEFT, RIGHT, MIDDLE = 0x110, 0x111, 0x112


class Pointer(Connection):
    def __init__(self, width, height):
        """The screen's size, in points."""
        super().__init__()
        self.size = (width, height)
        self.bind("zwlr_virtual_pointer_manager_v1", MANAGER)
        self.send(MANAGER, 0, 0, POINTER)

    def event(self, request, *args):
        now = int(time.monotonic() * 1000) & 0x7FFFFFFF
        self.send(POINTER, request, now, *args)
        self.send(POINTER, 4)
        time.sleep(0.02)

    def move(self, x, y):
        self.at = (x, y)
        self.event(1, round(x), round(y), *self.size)

    def button(self, down, button=LEFT):
        self.event(2, button, int(down))

    def click(self, x, y, button=LEFT):
        self.move(x, y)
        time.sleep(0.1)
        self.button(True, button)
        self.button(False, button)
        time.sleep(0.1)

    def drag(self, start, end):
        self.move(*start)
        self.button(True)
        for i in range(1, 11):
            self.move(*(a + (b - a) * i / 10 for a, b in zip(start, end)))
        self.button(False)

    def wheel(self, notches):
        """Down, or up if it's below 0."""
        for _ in range(abs(notches)):
            step = 1 if notches > 0 else -1
            self.send(POINTER, 5, 0)
            now = int(time.monotonic() * 1000) & 0x7FFFFFFF
            self.send(POINTER, 7, now, 0, step * 15 * 256, step)
            self.send(POINTER, 4)
            time.sleep(0.03)

    def fingers(self, across, down, steps=12, lift=True):
        """Two of them on a touchpad, moved that far, in points, and lifted."""
        now = lambda: int(time.monotonic() * 1000) & 0x7FFFFFFF
        # Hyprland takes the source to be of the axis before it.
        finger = lambda: self.send(POINTER, 5, 1)
        for _ in range(steps):
            for axis, by in ((0, down), (1, across)):
                if by:
                    self.send(POINTER, 3, now(), axis, round(by / steps * 256))
                    finger()
            self.send(POINTER, 4)
            time.sleep(0.012)
        if lift:
            self.lift()

    def lift(self):
        for axis in (0, 1):
            self.send(POINTER, 6, int(time.monotonic() * 1000) & 0x7FFFFFFF, axis)
            self.send(POINTER, 5, 1)
        self.send(POINTER, 4)
