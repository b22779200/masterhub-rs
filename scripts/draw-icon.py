#!/usr/bin/env python3
"""Draws `packaging/masterhub.ico` and `app/logo.svg`, the sign of Starlatch.

Two clasps lock into each other, and the gap between them opens into a star. Up to 48 pixels every
size has measures of its own, so that the gap and the steps fall on whole pixels.
"""

from math import acos, atan2, cos, hypot, pi, sin, tan
from pathlib import Path
import struct
import zlib

ROOT = Path(__file__).resolve().parent.parent
FINE = 16  # Lines of a pixel. Along a line the share is exact.
AMBER, PAPER, NIGHT = (0xFF, 0xB0, 0x57), (0xF4, 0xF2, 0xF7), (0x23, 0x22, 0x28)
# Size of the picture: width of the sign, width of the gap.
SMALL = {16: (13, 1), 20: (15, 1), 24: (18, 2), 32: (24, 2), 40: (30, 2), 48: (36, 2)}
LARGE = (64, 128, 256)


def clasps(left: float, width: float, corner: float, gap: float, star: float, waist: float, step: float, rise: float, soft: float) -> list:
    """The upper and the lower clasp, as corners (x, y, radius). The lower one is the upper one turned by half."""
    middle, right, half = left + width / 2, left + width, gap / 2
    inner = left + step
    arm = inner + (middle - inner - waist) * half / waist
    upper = [
        (left, left, corner), (right, left, corner),
        (right, middle - rise - half, soft), (2 * middle - inner - half, middle - rise - half, 0),
        (2 * middle - inner - half, middle - half, 0), (2 * middle - arm, middle - half, 0),
        (middle + waist, middle - waist, 0), (middle, middle - star, 0), (middle - waist, middle - waist, 0),
        (arm, middle - half, 0), (inner - half, middle - half, 0),
        (inner - half, middle + rise - half, soft), (left, middle + rise - half, soft),
    ]
    return [upper, [(2 * middle - x, 2 * middle - y, r) for x, y, r in upper]]


def sign(size: int) -> tuple:
    """The square behind it and the two clasps, in pixels."""
    if size in SMALL:
        width, gap = SMALL[size]
        step = round(width * 0.223 - gap / 2) + gap / 2
        parts = clasps((size - width) // 2, width, width * 0.23, gap, width * (0.367 if width < 28 else 0.38),
                       width * (0.107 if width < 22 else 0.098), step, max(2, round(width * 0.17)), width * 0.025)
        corner = size * 0.22
    else:
        parts = [[(x * size / 64 * 0.8 + size * 0.1, y * size / 64 * 0.8 + size * 0.1, r * size / 64 * 0.8) for x, y, r in part]
                 for part in clasps(4, 56, 13, 4, 21.5, 5.1, 12.5, 10, 1.5)]
        corner = size * 14 / 64
    return [(0, 0, corner), (size, 0, corner), (size, size, corner), (0, size, corner)], parts


def rounded(corners: list):
    """Every corner as (start, end, middle of the circle, radius, whether it turns right), or a plain point."""
    for i, (x, y, r) in enumerate(corners):
        if not r:
            yield (x, y), None
            continue
        (ax, ay, _), (bx, by, _) = corners[i - 1], corners[(i + 1) % len(corners)]
        a, b = hypot(ax - x, ay - y), hypot(bx - x, by - y)
        ux, uy, vx, vy = (ax - x) / a, (ay - y) / a, (bx - x) / b, (by - y) / b
        angle = acos(max(-1, min(1, ux * vx + uy * vy)))
        cut, far = r / tan(angle / 2), r / sin(angle / 2)
        mx, my = ux + vx, uy + vy
        centre = (x + mx / hypot(mx, my) * far, y + my / hypot(mx, my) * far)
        yield (x + ux * cut, y + uy * cut), ((x + vx * cut, y + vy * cut), centre, r, uy * vx - ux * vy > 0)


def outline(corners: list) -> list:
    """The same as points close to each other."""
    points = []
    for start, arc in rounded(corners):
        points.append(start)
        if arc:
            end, (cx, cy), r, _ = arc
            first, last = atan2(start[1] - cy, start[0] - cx), atan2(end[1] - cy, end[0] - cx)
            turn = (last - first + pi) % (2 * pi) - pi
            points += [(cx + r * cos(first + turn * i / 24), cy + r * sin(first + turn * i / 24)) for i in range(1, 25)]
    return points


def path(corners: list) -> str:
    """The same for an SVG."""
    def number(value: float) -> str:
        return f"{value:.2f}".rstrip("0").rstrip(".")
    text = ""
    for (x, y), arc in rounded(corners):
        text += f"{'L' if text else 'M'}{number(x)} {number(y)}"
        if arc:
            (ex, ey), _, r, right = arc
            text += f"A{number(r)} {number(r)} 0 0 {int(right)} {number(ex)} {number(ey)}"
    return text + "Z"


def cover(corners: list, size: int) -> list:
    """How much of every pixel lies inside, 0 to 1."""
    points, share = outline(corners), [[0.0] * size for _ in range(size)]
    edges = list(zip(points, points[1:] + points[:1]))
    for line in range(size * FINE):
        y = (line + 0.5) / FINE
        cuts = sorted(ax + (y - ay) * (bx - ax) / (by - ay) for (ax, ay), (bx, by) in edges if (ay <= y) != (by <= y))
        for start, end in zip(cuts[::2], cuts[1::2]):
            for column in range(max(0, int(start)), min(size, int(end) + 1)):
                share[line // FINE][column] += max(0, min(end, column + 1) - max(start, column)) / FINE
    return share


def picture(size: int) -> bytes:
    """A PNG."""
    square, parts = sign(size)
    ground, upper, lower = (cover(part, size) for part in [square, *parts])
    rows = bytearray()
    for y in range(size):
        rows.append(0)
        for x in range(size):
            a, b = min(1, upper[y][x]), min(1, lower[y][x])
            rows += bytes(round(n * (1 - a - b) + m * a + p * b) for n, m, p in zip(NIGHT, AMBER, PAPER))
            rows.append(round(255 * min(1, ground[y][x])))

    def chunk(kind: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    head = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(bytes(rows), 9)) + chunk(b"IEND", b"")


def main() -> None:
    sizes = [*SMALL, *LARGE]
    pictures = [picture(size) for size in sizes]
    at = 6 + 16 * len(sizes)
    head = struct.pack("<HHH", 0, 1, len(sizes))
    for size, data in zip(sizes, pictures):
        head += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(data), at)
        at += len(data)
    (ROOT / "packaging/masterhub.ico").write_bytes(head + b"".join(pictures))

    square, parts = sign(32)
    fills = zip([square, *parts], (NIGHT, AMBER, PAPER))
    shapes = "".join(f'<path fill="#{bytes(colour).hex()}" d="{path(part)}"/>' for part, colour in fills)
    logo = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><title>Starlatch</title>{shapes}</svg>\n'
    (ROOT / "app/logo.svg").write_text(logo, encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
