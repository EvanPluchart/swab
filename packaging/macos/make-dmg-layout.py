#!/usr/bin/env python3
"""Writes packaging/macos/dmg-window.dsstore, the Finder layout of Swab's disk image, without Finder.

    python3 packaging/macos/make-dmg-layout.py

scripts/bundle-macos.sh copies the file into every image as the volume's .DS_Store, so a build needs no
Finder and GitHub's runner makes the same image as a Mac. It holds the window (bounds, no toolbar), the
icon view (128-point icons, the background picture .background/background.tiff found through an alias
to the volume named "Swab") and the places of Swab.app and the Applications link. Run it again after
changing any of these.

The file is a "Bud1" buddy-allocated store holding one B-tree (DSDB) of one leaf node. Its layout is
fixed here: a 32-byte header, the DSDB header block at 0x40, the leaf at 0x1000 (4 KiB), the
allocator's root block at 0x2000 (2 KiB); the free lists below are what that layout leaves free.
"""
import plistlib
import struct
from pathlib import Path

VOLUME = "Swab"
APP = "Swab.app"
BACKGROUND = ".background/background.tiff"
# The window shows the 640 × 400 background; its height counts the 28-point title bar.
WINDOW = "{{200, 220}, {640, 428}}"
# Icon centres: the places the background's arrow is drawn between.
PLACES = {APP: (160, 180), "Applications": (480, 180)}
# A fixed date for the alias (seconds since 1904): Finder finds the picture by the volume's name and
# the path, whatever the image's own date.
HFS_DATE = 0xE72B7854


def pascal(text: bytes, field: int) -> bytes:
    """A length-prefixed string in a fixed field of `field` bytes."""
    return bytes([len(text)]) + text + b"\0" * (field - 1 - len(text))


def tag(kind: int, data: bytes) -> bytes:
    out = struct.pack(">HH", kind, len(data)) + data
    return out + (b"\0" if len(data) % 2 else b"")


def utf16(text: str) -> bytes:
    return struct.pack(">H", len(text)) + text.encode("utf-16-be")


def background_alias() -> bytes:
    """A Mac OS alias record (version 2) to the background picture on the volume named VOLUME."""
    folder, name = BACKGROUND.split("/")
    body = (
        struct.pack(">HH", 2, 0)  # version 2, a file
        + pascal(VOLUME.encode(), 28)
        + struct.pack(">I", HFS_DATE)
        + b"BD"  # a fixed-disk HFS volume, as hdiutil makes
        + struct.pack(">H", 1)
        + struct.pack(">I", 0xFFFFFFFF)  # parent folder id: unknown
        + pascal(name.encode(), 64)
        + struct.pack(">I", 0xFFFFFFFF)  # file id: unknown
        + struct.pack(">I", HFS_DATE)
        + b"\0" * 8  # type and creator
        + struct.pack(">hh", -1, -1)  # levels to the volume root: unknown
        + struct.pack(">I", 0x00000E02)  # volume attributes, as Finder writes them for an image
        + b"cu"  # volume file system id
        + b"\0" * 10
        + tag(0, folder.encode())
        + tag(2, f"/:Volumes:{VOLUME}:{folder}:{name}".encode())
        + tag(14, utf16(name))
        + tag(15, utf16(VOLUME))
        + tag(18, f"/{BACKGROUND}".encode())
        + tag(19, f"/Volumes/{VOLUME}".encode())
        + struct.pack(">hH", -1, 0)  # end of tags
    )
    return b"\0" * 4 + struct.pack(">H", 6 + len(body)) + body


def record(name: str, code: bytes, kind: bytes, value: bytes) -> bytes:
    head = struct.pack(">I", len(name)) + name.encode("utf-16-be") + code + kind
    if kind == b"blob":
        return head + struct.pack(">I", len(value)) + value
    return head + value


def records() -> list[bytes]:
    window = plistlib.dumps(
        {
            "ContainerShowSidebar": False,
            "ShowPathbar": False,
            "ShowSidebar": False,
            "ShowStatusBar": False,
            "ShowTabView": False,
            "ShowToolbar": False,
            "WindowBounds": WINDOW,
        },
        fmt=plistlib.FMT_BINARY,
    )
    view = plistlib.dumps(
        {
            "arrangeBy": "none",
            "backgroundColorBlue": 1.0,
            "backgroundColorGreen": 1.0,
            "backgroundColorRed": 1.0,
            "backgroundImageAlias": background_alias(),
            "backgroundType": 2,
            "gridOffsetX": 0.0,
            "gridOffsetY": 0.0,
            "gridSpacing": 100.0,
            "iconSize": 128.0,
            "labelOnBottom": True,
            "showIconPreview": False,
            "showItemInfo": False,
            "textSize": 13.0,
            "viewOptionsVersion": 1,
        },
        fmt=plistlib.FMT_BINARY,
    )
    out = [
        record(".", b"bwsp", b"blob", window),
        record(".", b"icvp", b"blob", view),
        record(".", b"vSrn", b"long", struct.pack(">I", 1)),
    ]
    # Finder keeps records sorted by name (case-insensitive), then by code.
    for name in sorted(PLACES, key=str.lower):
        x, y = PLACES[name]
        out.append(record(name, b"Iloc", b"blob", struct.pack(">II", x, y) + b"\xff" * 6 + b"\0\0"))
    return out


def store() -> bytes:
    leaf = struct.pack(">II", 0, len(records())) + b"".join(records())
    assert len(leaf) <= 0x1000, "the leaf outgrew its 4 KiB block"
    dsdb = struct.pack(">IIIII", 2, 0, len(records()), 1, 0x1000)
    # Block addresses: offset | log2(size). Block 0 is the allocator's root, 1 the DSDB header, 2 the
    # leaf.
    addresses = [0x2000 | 11, 0x40 | 5, 0x1000 | 12]
    free = {
        5: [0x20, 0x60], 7: [0x80], 8: [0x100], 9: [0x200], 10: [0x400], 11: [0x800, 0x2800],
        12: [0x3000], **{size: [1 << size] for size in range(14, 31)},
    }
    root = struct.pack(">II", len(addresses), 0) + struct.pack(">%dI" % len(addresses), *addresses)
    root += b"\0" * 4 * (256 - len(addresses))
    root += struct.pack(">I", 1) + bytes([4]) + b"DSDB" + struct.pack(">I", 1)
    for size in range(32):
        offsets = free.get(size, [])
        root += struct.pack(">I", len(offsets)) + b"".join(struct.pack(">I", o) for o in offsets)
    assert len(root) <= 0x800, "the allocator's root outgrew its 2 KiB block"
    body = bytearray(0x2800)
    body[0:4] = b"Bud1"
    body[4:20] = struct.pack(">III", 0x2000, 0x800, 0x2000) + bytes.fromhex("0000100c")
    body[0x40 : 0x40 + len(dsdb)] = dsdb
    body[0x1000 : 0x1000 + len(leaf)] = leaf
    body[0x2000 : 0x2000 + len(root)] = root
    return struct.pack(">I", 1) + bytes(body)


if __name__ == "__main__":
    out = Path(__file__).with_name("dmg-window.dsstore")
    out.write_bytes(store())
    print(f"{out}: {out.stat().st_size} bytes")
