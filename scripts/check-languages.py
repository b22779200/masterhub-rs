#!/usr/bin/env python3
"""Checks the languages in `app/lang` against everything that the program says.

The code says it in Traditional Chinese, and that text is the key in the files. This finds
- texts that a file does not have, and texts that nothing uses any more;
- Chinese in the page that does not go through `T('…')` or `Tk('…')`;
- places such as `{0}` or HTML that a translation has lost, and names too long for a key.

`--list` prints every text with its kind and the file it is in.
"""

from __future__ import annotations

from html.parser import HTMLParser
import json
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parent.parent
HAN = re.compile(r"[\u3400-\u9fff\uff00-\uffef\u3000-\u303f]")
LANGUAGES = ["en", "zh-Hans", "ja", "de"]
LONGEST_NAME = 12
LEVEL = re.compile(r"(?:音量|亮度)( \{\d\}%)$")
# Developers only.
SKIPPED = ["hub-probe"]
# The names of what a key can do; they go through `hub_lang::key` later.
NAMES = re.compile(r"const BLOCKS\b.*?\n\];", re.S)
# Chinese that is no text for people: what these mean is explained where they are.
NOT_SHOWN = re.compile(r"//\s*not shown", re.I)

ESCAPES = {"n": "\n", "t": "\t", "r": "\r", "0": "\0"}


def unescape(raw: str) -> str:
    raw = re.sub(r"\\\r?\n\s*", "", raw)
    raw = re.sub(r"\\u\{?([0-9a-fA-F]{1,6})\}?", lambda m: chr(int(m[1], 16)), raw)
    return re.sub(r"\\(.)", lambda m: ESCAPES.get(m[1], m[1]), raw)


def rust_strings(code: str):
    """(where, text) of every string. Comments and characters are left out."""
    token = re.compile(
        r"""//[^\n]*|/\*.*?\*/|r(\#*)"(?P<raw>.*?)"\1|"(?P<text>(?:[^"\\]|\\.)*)"|'(?:[^'\\\n]|\\[^\n]{1,8}?)'""",
        re.S,
    )
    for match in token.finditer(code):
        if match["raw"] is not None:
            yield match.start(), match["raw"]
        elif match["text"] is not None:
            yield match.start(), unescape(match["text"])


def script_strings(code: str):
    """(where, text, whether it is a template) of every string of a script."""
    at, depth, templates = 0, 0, []
    before = ""  # The last thing that was not a blank, to tell a division from a pattern.

    def template(start: int) -> tuple[int, str, bool]:
        """To the next place of a template or to its end."""
        i = start
        while code[i] != "`" and code[i : i + 2] != "${":
            i += 2 if code[i] == "\\" else 1
        return i, code[start:i], code[i] == "`"

    while at < len(code):
        c = code[at]
        if c.isspace():
            at += 1
            continue
        if code.startswith("//", at):
            at = code.find("\n", at) if "\n" in code[at:] else len(code)
            continue
        if code.startswith("/*", at):
            at = code.index("*/", at) + 2
            continue
        if c in "'\"":
            end = at + 1
            while code[end] != c:
                end += 2 if code[end] == "\\" else 1
            yield at, unescape(code[at + 1 : end]), False
            at, before = end + 1, "x"
            continue
        if c == "`" or (c == "}" and templates and templates[-1] == depth):
            if c == "}":
                templates.pop()
            end, text, done = template(at + 1)
            yield at, text, True
            if done:
                at, before = end + 1, "x"
            else:
                templates.append(depth)
                at, before = end + 2, "{"
            continue
        if c == "/" and (not before or before in "(,=:[!&|?{};+-*%~^<>" or before == "return"):
            end, group = at + 1, False
            while code[end] != "/" or group:
                if code[end] == "\\":
                    end += 1
                elif code[end] in "[]":
                    group = code[end] == "["
                end += 1
            at, before = end + 1, "x"
            continue
        word = re.compile(r"[\w$]+").match(code, at)
        if word:
            before = "return" if word[0] in ("return", "typeof", "case") else "x"
            at = word.end()
            continue
        depth += {"{": 1, "}": -1}.get(c, 0)
        before = "x" if c in ")]" else c
        at += 1


class Page(HTMLParser):
    def __init__(self) -> None:
        super().__init__()
        self.found: list[str] = []

    def handle_data(self, data: str) -> None:
        self.found.append(data.strip())

    def handle_starttag(self, _tag, attrs) -> None:
        shown = ("aria-label", "title", "placeholder", "alt")
        self.found += [value for name, value in attrs if name in shown and value]


def collect() -> tuple[dict[tuple[str, str], str], list[str]]:
    """{(kind, text): file}, and what is wrong."""
    found: dict[tuple[str, str], str] = {}
    wrong: list[str] = []

    def add(kind: str, text: str, file: str) -> None:
        if HAN.search(text):
            found.setdefault((kind, text), file)

    page = Page()
    page.feed((ROOT / "app/index.html").read_text(encoding="utf-8"))
    for text in page.found:
        add("text", text, "index.html")
    for path in sorted((ROOT / "app").glob("*.js")):
        code = path.read_text(encoding="utf-8")
        for at, text, is_template in script_strings(code):
            call = re.search(r"\b(Tk?)\($", code[:at][-4:])
            if call and not is_template:
                add({"T": "text", "Tk": "keys"}[call[1]], text, path.name)
            elif HAN.search(text):
                line = code.count("\n", 0, at) + 1
                end = code.find("\n", at)
                if not NOT_SHOWN.search(code[at : end if end > 0 else None]):
                    wrong.append(f"app/{path.name}:{line}: not translated: {text[:60]!r}")
    for path in sorted((ROOT / "crates").glob("*/src/**/*.rs")):
        crate = path.relative_to(ROOT / "crates").parts[0]
        if crate in SKIPPED:
            continue
        if path.stem.endswith("tests"):
            continue
        code = path.read_text(encoding="utf-8")
        code = re.split(r"\n *#\[cfg\([^\n]*\btest\b[^\n]*\)\]\n *mod ", code)[0]
        names = [match.span() for match in NAMES.finditer(code)]
        for at, text in rust_strings(code):
            is_name = code[:at].rstrip().endswith("hub_lang::key(")
            is_name = is_name or any(start < at < end for start, end in names)
            end = code.find("\n", at)
            if not NOT_SHOWN.search(code[at:end]):
                add("keys" if is_name else "text", text, f"{crate}/{path.name}")
    for path in sorted((ROOT / "scripts").glob("start-*.ps1")):
        code = re.sub(r"(?m)^\s*#.*$", "", path.read_text(encoding="utf-8-sig"))
        for at in re.finditer(r"(\(T )?'([^']*)'", code):
            if at[1]:
                add("text", at[2], path.name)
            elif HAN.search(at[2]):
                wrong.append(f"scripts/{path.name}: not translated: {at[2]!r}")
    return found, wrong


def shape(text: str) -> tuple[list[str], list[str]]:
    places = {place.split("|")[0] for place in re.findall(r"\{([^{}]*)\}", text)}
    return sorted(places), sorted(re.findall(r"</?\w+", text))


def main() -> int:
    found, wrong = collect()
    if "--list" in sys.argv:
        sys.stdout.reconfigure(encoding="utf-8")
        for (kind, text), file in found.items():
            print(kind, file, json.dumps(text, ensure_ascii=False), sep="\t")
        return 0
    for language in LANGUAGES:
        file = json.loads((ROOT / f"app/lang/{language}.json").read_text(encoding="utf-8"))
        has = {(kind, key) for kind in ("text", "keys") for key in file[kind]}
        for kind, key in found.keys() - has:
            wrong.append(f"{language}: {kind} is missing: {key!r} ({found[kind, key]})")
        for kind, key in has - found.keys():
            wrong.append(f"{language}: {kind} is not used: {key!r}")
        for kind, key in has:
            text = file[kind][key]
            if shape(key) != shape(text) or '"' in text or not text.strip():
                wrong.append(f"{language}: places or HTML differ: {key!r} -> {text!r}")
            if kind == "keys" and len(text) > LONGEST_NAME:
                wrong.append(f"{language}: too long for a key: {text!r}")
            # The number at the end is read back as a level.
            level = LEVEL.search(key)
            if level and not text.endswith(level[1]):
                wrong.append(f"{language}: has to end in {level[1]!r}: {text!r}")
    for line in sorted(wrong):
        print(line)
    print(f"{len(found)} texts, {len(LANGUAGES)} languages, {len(wrong)} problems")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main())
