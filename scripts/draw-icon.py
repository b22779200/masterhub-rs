#!/usr/bin/env python3
"""Draws `packaging/masterhub.ico`, the sign at the top of the console."""

from pathlib import Path
import struct
import zlib

SIZES = (16, 20, 24, 32, 40, 48, 64, 128, 256)
FINE = 6  # Points of a pixel in each direction.
LAMP = (0xFF, 0xB0, 0x57)
# x, y, width, height, radius, of 30 units, as in `app/index.html`.
GROUND = (0, 0, 30, 30, 8)
DARK = [(6, 6, 8, 8, 2.5), (6, 16, 8, 8, 2.5), (16, 6.5, 9, 9, 4.5), (16.5, 18, 8, 5, 2.5)]


def inside(tile: tuple, x: float, y: float) -> bool:
    left, top, width, height, radius = tile
    dx = max(left + radius - x, x - (left + width - radius), 0)
    dy = max(top + radius - y, y - (top + height - radius), 0)
    return dx * dx + dy * dy <= radius * radius


def picture(size: int) -> bytes:
    """A PNG."""
    rows = bytearray()
    unit = 30 / size / FINE
    for row in range(size):
        rows.append(0)
        for column in range(size):
            ground = dark = 0
            for i in range(FINE * FINE):
                x = (column * FINE + i % FINE + 0.5) * unit
                y = (row * FINE + i // FINE + 0.5) * unit
                if inside(GROUND, x, y):
                    ground += 1
                    dark += any(inside(tile, x, y) for tile in DARK)
            light = 1 - dark / ground if ground else 0
            rows += bytes(round(part * light) for part in LAMP)
            rows.append(round(255 * ground / FINE**2))

    def chunk(kind: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    head = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(bytes(rows), 9)) + chunk(b"IEND", b"")


def main() -> None:
    pictures = [picture(size) for size in SIZES]
    at = 6 + 16 * len(SIZES)
    head = struct.pack("<HHH", 0, 1, len(SIZES))
    for size, data in zip(SIZES, pictures):
        head += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(data), at)
        at += len(data)
    path = Path(__file__).resolve().parent.parent / "packaging/masterhub.ico"
    path.write_bytes(head + b"".join(pictures))


if __name__ == "__main__":
    main()
