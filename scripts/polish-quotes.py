"""Quoted Polish in the comments and documents of a tree, also without Polish letters (2026-11-27: two
of the owner's quotes typed without Polish letters went public past the export's check for Polish
letters). A quoted text counts as Polish
when it has two or more Polish function words and no English one. The app's translations are
strings in code, not comments, and are not read.

    python -I scripts/polish-quotes.py <tree>     # exit 1 and the lines when any is found
"""

import re
import sys
from pathlib import Path

PL = set(
    "i w z na nie jest sie ze to ta te ten tylko bez do jak czy ale bo co mi mnie juz tez sa ktore zeby "
    "moze jakos mega bym by tak dla po od jeszcze troche wiec tu tam usuniecia usunac usun dodaj dodac zrob "
    "zostaw schowaj fajnie fajne fajny spoko slabo slaby wyglada wygladaja chyba mozna bylo jakis jakies czemu "
    "dlaczego zamula wywal powinno powinny musi".split()
)
EN = set("the an of to and is in on it for with at by as be are was this that not one its his he from or if does what when where how why you your".split())
FOLD = str.maketrans("ąćęłńóśźż", "acelnoszz")
QUOTED = re.compile(r'["“„]([^"”]{3,300})["”]')
COMMENT = re.compile(r"^\s*(//|#|\*|/\*|<!--|--)")
SKIP_DIRS = {".git", "node_modules", "target", "locales"}
SKIP_FILES = {"i18n.ts", "localize.rs", "changelog.pl.md"}
TEXT = {".rs", ".ts", ".tsx", ".js", ".mjs", ".py", ".ps1", ".sh", ".wgsl", ".css", ".html", ".md", ".txt", ".m", ".toml", ".yml", ".yaml"}


def polish(text: str) -> bool:
    words = re.findall(r"[a-z]+", text.lower().translate(FOLD))
    return sum(w in PL for w in words) >= 2 and not any(w in EN for w in words)


def blocks(path: Path):
    """(first line number, text) of each run of comment or document lines, joined, so a quote that
    goes over a line break is read whole (a JSX comment over two lines went past a check by line)."""
    doc = path.suffix in (".md", ".txt")
    in_docstring = in_block = False
    start, parts = 0, []
    for n, line in enumerate(path.read_text(encoding="utf-8", errors="replace").split("\n"), 1):
        text = None
        if path.suffix == ".py" and line.count('"""') % 2 == 1:
            in_docstring = not in_docstring
            text = line
        elif doc or in_docstring or in_block or COMMENT.match(line):
            text = line
        elif " // " in line:
            text = line[line.find("//") :]
        elif "/*" in line:
            text = line[line.find("/*") :]
        if text is not None and "/*" in text and "*/" not in text[text.find("/*") :]:
            in_block = True
        if in_block and "*/" in line:
            in_block = False
        if text is None or (doc and not line.strip()):
            if parts:
                yield start, " ".join(parts)
            parts = []
            continue
        if not parts:
            start = n
        parts.append(COMMENT.sub("", text).strip())
    if parts:
        yield start, " ".join(parts)


def main() -> int:
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    root = Path(sys.argv[1])
    found = []
    for path in root.rglob("*"):
        if not path.is_file() or path.suffix not in TEXT or path.name in SKIP_FILES or SKIP_DIRS & set(path.relative_to(root).parts):
            continue
        for n, text in blocks(path):
            for m in QUOTED.finditer(text):
                if polish(m.group(1)):
                    found.append(f"{path.relative_to(root).as_posix()}:{n}: {m.group(1)[:120]}")
    for f in found:
        print(f)
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
