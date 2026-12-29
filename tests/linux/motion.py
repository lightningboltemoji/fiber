"""What the display is really shown, frame by frame: a strip of it with the time of each, from Wayland's
screencopy protocol, and how evenly an edge in it moves. See .agents/TESTING.md."""

import mmap
import socket
import struct
import tempfile
import threading
import time

from wayland import Connection

SHM, OUTPUT, MANAGER = 4, 5, 6


class Strip(Connection):
    """`region` is its place on the display and its size, in points."""

    def __init__(self, region):
        super().__init__()
        self.region = region
        self.bind("wl_shm", SHM, 1)
        self.bind("wl_output", OUTPUT, 1)
        self.bind("zwlr_screencopy_manager_v1", MANAGER)
        self.memory = None
        self.last = MANAGER

    def record(self, seconds):
        """The time of each frame that changes it, in seconds, and its pixels, as rows of bytes."""
        frames = []
        end = time.monotonic() + seconds
        self.ask()
        for sender, event, body in self.events():
            if sender != self.frame:
                continue
            if event == 0 and not self.memory:
                self.make_buffer(*struct.unpack("<IIII", body))
            elif event == 6:
                # Once anything in it has changed.
                self.send(self.frame, 2 if frames else 0, self.into)
            elif event == 2:
                high, low, nanoseconds = struct.unpack("<III", body)
                frames.append(((high << 32 | low) + nanoseconds / 1e9, bytes(self.memory)))
                self.send(self.frame, 1)
                if time.monotonic() > end:
                    return frames
                self.ask()
            elif event == 3:
                raise RuntimeError("the compositor couldn't copy it")

    def new(self):
        """The compositor has them count up."""
        self.last += 1
        return self.last

    def ask(self):
        self.frame = self.new()
        self.send(MANAGER, 1, self.frame, 0, OUTPUT, *self.region)

    def make_buffer(self, format, width, height, stride):
        self.size = width, height, stride
        file = tempfile.TemporaryFile()
        file.truncate(stride * height)
        self.memory = mmap.mmap(file.fileno(), stride * height)
        pool, self.into = self.new(), self.new()
        message = struct.pack("<IIII", SHM, 16 << 16, pool, stride * height)
        socket.send_fds(self.socket, [message], [file.fileno()])
        self.send(pool, 0, self.into, 0, width, height, stride, format)

    def edges(self, pixels, is_page):
        """Where along the strip a page starts or ends, in pixels."""
        width, height, stride = self.size
        along = range(height) if height > width else range(width)
        step = stride if height > width else 4
        on = [is_page(pixels[i * step : i * step + 3]) for i in along]
        return [i for i in along if i and on[i] != on[i - 1]]


def watch(region, seconds, act):
    """Records the strip while `act` runs, from just before."""
    strip, got = Strip(region), []
    thread = threading.Thread(target=lambda: got.extend(strip.record(seconds)))
    thread.start()
    time.sleep(0.15)
    act()
    # Something has to change for the last one.
    thread.join(seconds + 3)
    return strip, got


def unevenness(path, least=4):
    """For each frame in which it moves by at least that much, how far that is from the middle of what
    the ones before and after it move by, as a share of that. An even motion has next to none."""
    steps = [(b[0] - a[0], b[1] - a[1]) for a, b in zip(path, path[1:])]
    found = []
    for (_, before), (_, step), (_, after) in zip(steps, steps[1:], steps[2:]):
        middle = (before + after) / 2
        if abs(middle) >= least:
            found.append(abs(step - middle) / abs(middle))
    return found
