#!/usr/bin/env python3
"""Copy the user guides in docs/ into packages/shared/steamling-docs/guide/, as plain Markdown
for reading on the handheld itself (installed to /usr/share/doc/steamling).

The copy is text only: banners, screenshots and logos are left out, links between guides point
at their new places, and links to the rest of the repo go to GitHub. The guides are grouped into
numbered folders so they read in order in a file manager, and README.md is a fresh index of them.

  scripts/render-os-docs.py           rewrite the copy
  scripts/render-os-docs.py --check   exit 1 if the copy is out of date (make check runs this)"""
import posixpath
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DOCS = ROOT / "docs"
OUT = ROOT / "packages/shared/steamling-docs/guide"
GITHUB = "https://github.com/Steamling/steamling/blob/main/"

# (folder, title, intro, [docs/ pages in reading order])
SECTIONS = [
    ("1-getting-started", "Getting started", "Putting Steamling on a handheld, and which handhelds it runs on.",
     ["install.md", "install-to-internal.md", "devices.md"]),
    ("2-playing", "Playing and everyday use", "Governor, heavy games, emulation, other game stores, game streaming, Android apps and the desktop.",
     ["governor.md", "heavy-games.md", "npu.md", "emulation-setup.md", "heroic.md", "cloud-gaming.md", "game-streaming.md",
      "waydroid.md", "desktop-controls.md"]),
    ("3-updates", "Updates and rollback", "Keeping the system current, and undoing an update that went wrong.",
     ["updating.md", "snapshots.md"]),
    ("4-when-something-is-wrong", "When something is wrong", "What doesn't work yet, and how to measure a change.",
     ["known-issues.md", "recovering-the-bootloader.md", "benchmarking.md"]),
    ("5-building", "Building Steamling", "Making your own images and packages from source, on a PC.",
     ["building/README.md", "building/linux-host.md", "building/wsl.md", "building/advanced.md",
      "building/own-base.md", "building/publishing.md", "building/updating-from-your-pc.md",
      "building/troubleshooting.md"]),
    ("6-about", "About", "Where Steamling comes from and how it is licensed.",
     ["about.md", "licensing.md"]),
]


# docs/README.md describes the user guides; the build guides get theirs here.
BUILD_NOTES = {
    "building/README.md": "from nothing to a flashable SD card image, step by step",
    "building/linux-host.md": "setting up an x86_64 or aarch64 Linux PC as the build host",
    "building/wsl.md": "building on a Windows 10 or 11 PC with WSL2",
    "building/advanced.md": "every build option, and how the build fits together",
    "building/own-base.md": "building from live Arch Linux ARM and hosting a frozen base of your own",
    "building/publishing.md": "putting out packages and images, for whoever makes the releases",
    "building/updating-from-your-pc.md": "updating a handheld straight from your own build",
    "building/troubleshooting.md": "the errors a build host is most likely to hit, and their fixes",
}


def placed():
    """docs/ path -> path inside the copy."""
    out = {}
    for folder, _, _, pages in SECTIONS:
        for page in pages:
            name = "building.md" if page == "building/README.md" else posixpath.basename(page)
            out[page] = f"{folder}/{name}"
    return out


def descriptions():
    """The one-line descriptions docs/README.md gives each guide."""
    text = (DOCS / "README.md").read_text(encoding="utf-8")
    out = {}
    for m in re.finditer(r"^- \[[^\]]+\]\(([^)]+)\) - (.*?)(?=^- |^\n|^##|\Z)", text, re.M | re.S):
        out[m.group(1)] = " ".join(m.group(2).split())
    return out


IMAGE_LINE = re.compile(r"^\s*!\[[^\]]*\]\([^)]*\)\s*$")
HTML_BLOCK = re.compile(r"^<p\b.*?</p>\s*$", re.M | re.S)
# GitHub's alert boxes ("> [!NOTE]") become a bold label at the top of the quote.
ALERT = re.compile(r"^> \[!(NOTE|TIP|IMPORTANT|WARNING|CAUTION)\][ \t]*$", re.M)
# Folded <details> sections are shown open, with their <summary> as a bold line.
DETAILS = re.compile(r"^</?details>[ \t]*\n", re.M)
SUMMARY = re.compile(r"^<summary>(.*?)</summary>[ \t]*$", re.M)
LINK = re.compile(r"(?<!!)\[([^\]]*)\]\(([^)\s]+)\)")


def convert(page, where):
    text = (DOCS / page).read_text(encoding="utf-8")
    text = HTML_BLOCK.sub("", text)
    text = ALERT.sub(lambda m: f"> **{m.group(1).capitalize()}:**", text)
    text = DETAILS.sub("", text)
    text = SUMMARY.sub(r"**\1**", text)
    text = "\n".join(line for line in text.split("\n") if not IMAGE_LINE.match(line))
    here = posixpath.dirname(page)
    mine = posixpath.dirname(where[page])

    def relink(m):
        label, target = m.group(1), m.group(2)
        if re.match(r"[a-z]+:|#", target):
            return m.group(0)
        path, _, anchor = target.partition("#")
        full = posixpath.normpath(posixpath.join("docs", here, path))
        rel = full[len("docs/"):] if full.startswith("docs/") else None
        if rel is not None and rel in where:
            new = posixpath.relpath(where[rel], mine)
        elif rel is not None and rel.rstrip("/") == "building":
            new = posixpath.relpath(where["building/README.md"], mine)
        else:
            new = GITHUB + full
        return f"[{label}]({new}{'#' + anchor if anchor else ''})"

    text = LINK.sub(relink, text)
    text = re.sub(r"\n{3,}", "\n\n", text).strip("\n") + "\n"
    return text


def index(where):
    desc = descriptions()
    lines = ["# The Steamling guide", "",
             "These are Steamling's guides, the same ones as on GitHub, kept on the handheld so you can",
             "read them without a connection. Start with the first section if you are new; the folders are",
             "numbered in reading order.", "",
             f"The latest versions are always at {GITHUB}docs/README.md", ""]
    for folder, title, intro, pages in SECTIONS:
        lines += [f"## {title}", "", intro, ""]
        for page in pages:
            text = (DOCS / page).read_text(encoding="utf-8")
            heading = re.search(r"^# (.+)$", text, re.M).group(1).strip()
            about = desc.get(page) or BUILD_NOTES.get(page, "")
            lines.append(f"- [{heading}]({where[page]})" + (f": {about}" if about else ""))
        lines.append("")
    return "\n".join(lines).rstrip("\n") + "\n"


def outputs():
    where = placed()
    files = {OUT / "README.md": index(where)}
    for page, dest in where.items():
        files[OUT / dest] = convert(page, where)
    return files


def main():
    files = outputs()
    pages = {p.relative_to(DOCS).as_posix() for p in DOCS.rglob("*.md")}
    unknown = sorted(pages - set(placed()) - {"README.md"})
    stray = sorted(p for p in OUT.rglob("*.md") if p not in files) if OUT.exists() else []
    if "--check" in sys.argv[1:]:
        bad = [p for p, text in files.items() if not p.exists() or p.read_text(encoding="utf-8") != text]
        for p in bad:
            print(f"out of date: {p.relative_to(ROOT)} (run scripts/render-os-docs.py)")
        for page in unknown:
            print(f"docs/{page} is in no section of scripts/render-os-docs.py")
        for p in stray:
            print(f"left over: {p.relative_to(ROOT)} (run scripts/render-os-docs.py)")
        return 1 if bad or unknown or stray else 0
    for page in unknown:
        print(f"warning: docs/{page} is in no section, so the handheld copy leaves it out")
    for p in stray:
        p.unlink()
        print(f"removed {p.relative_to(ROOT)}")
    for p, text in files.items():
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text, encoding="utf-8", newline="\n")
    print(f"wrote {len(files)} files under {OUT.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
