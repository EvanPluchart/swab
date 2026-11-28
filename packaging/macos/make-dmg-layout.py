#!/usr/bin/env python3
import plistlib
import struct
from pathlib import Path

VOLUME = "Swab"
APP = "Swab.app"
BACKGROUND = ".background/background.tiff"
WINDOW = "{{200, 220}, {640, 428}}"
ICON_CENTRES = {APP: (160, 180), "Applications": (480, 180)}
HFS_DATE = 0xE72B7854


def pascal(text: bytes, field_size: int) -> bytes:
    return bytes([len(text)]) + text + b"\0" * (field_size - 1 - len(text))


def tag(kind: int, data: bytes) -> bytes:
    out = struct.pack(">HH", kind, len(data)) + data

    return out + (b"\0" if len(data) % 2 else b"")


def utf16(text: str) -> bytes:
    return struct.pack(">H", len(text)) + text.encode("utf-16-be")


def background_alias() -> bytes:
    folder, name = BACKGROUND.split("/")

    version_2_of_a_file = struct.pack(">HH", 2, 0)
    fixed_disk_hfs_volume = b"BD"
    unknown_parent_folder_id = struct.pack(">I", 0xFFFFFFFF)
    unknown_file_id = struct.pack(">I", 0xFFFFFFFF)
    no_type_nor_creator = b"\0" * 8
    unknown_levels_to_the_volume_root = struct.pack(">hh", -1, -1)
    image_volume_attributes = struct.pack(">I", 0x00000E02)
    volume_file_system_id = b"cu"
    end_of_tags = struct.pack(">hH", -1, 0)

    body = (
        version_2_of_a_file
        + pascal(VOLUME.encode(), 28)
        + struct.pack(">I", HFS_DATE)
        + fixed_disk_hfs_volume
        + struct.pack(">H", 1)
        + unknown_parent_folder_id
        + pascal(name.encode(), 64)
        + unknown_file_id
        + struct.pack(">I", HFS_DATE)
        + no_type_nor_creator
        + unknown_levels_to_the_volume_root
        + image_volume_attributes
        + volume_file_system_id
        + b"\0" * 10
        + tag(0, folder.encode())
        + tag(2, f"/:Volumes:{VOLUME}:{folder}:{name}".encode())
        + tag(14, utf16(name))
        + tag(15, utf16(VOLUME))
        + tag(18, f"/{BACKGROUND}".encode())
        + tag(19, f"/Volumes/{VOLUME}".encode())
        + end_of_tags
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

    for name in sorted(ICON_CENTRES, key=str.lower):
        centre_x, centre_y = ICON_CENTRES[name]
        place = struct.pack(">II", centre_x, centre_y) + b"\xff" * 6 + b"\0\0"
        out.append(record(name, b"Iloc", b"blob", place))

    return out


def store() -> bytes:
    leaf = struct.pack(">II", 0, len(records())) + b"".join(records())
    assert len(leaf) <= 0x1000, "the leaf outgrew its 4 KiB block"

    dsdb = struct.pack(">IIIII", 2, 0, len(records()), 1, 0x1000)

    allocator_root_block = 0x2000 | 11
    dsdb_header_block = 0x40 | 5
    leaf_block = 0x1000 | 12
    addresses = [allocator_root_block, dsdb_header_block, leaf_block]

    free_lists_by_size = {
        5: [0x20, 0x60], 7: [0x80], 8: [0x100], 9: [0x200], 10: [0x400], 11: [0x800, 0x2800],
        12: [0x3000], **{size: [1 << size] for size in range(14, 31)},
    }

    root = struct.pack(">II", len(addresses), 0) + struct.pack(">%dI" % len(addresses), *addresses)
    root += b"\0" * 4 * (256 - len(addresses))
    root += struct.pack(">I", 1) + bytes([4]) + b"DSDB" + struct.pack(">I", 1)
    for size in range(32):
        offsets = free_lists_by_size.get(size, [])
        root += struct.pack(">I", len(offsets)) + b"".join(struct.pack(">I", offset) for offset in offsets)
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
