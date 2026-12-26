#!/usr/bin/env python3
"""An app that an extension talks to: writes what it's told to the file its name is, with .txt."""

import json
import pathlib
import struct
import sys

message = sys.stdin.buffer.read(struct.unpack("=I", sys.stdin.buffer.read(4))[0])
pathlib.Path(sys.argv[0]).with_suffix(".txt").write_bytes(message)
reply = json.dumps({}).encode()
sys.stdout.buffer.write(struct.pack("=I", len(reply)) + reply)
