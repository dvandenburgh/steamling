#!/usr/bin/env python3
"""Ties Governor's committed bundle to the sources it was built from.

steamling-decky packages steamling-control/dist/index.js as committed (no node at package build
time), so a change to src/ that nobody rebuilt never reaches a handheld. `npm run build` ends by
running this with --write, which stores a hash of everything that goes into the bundle in
dist/.src-hash; scripts/check.sh runs it with --check and fails when src/ has moved on, or when the
source map isn't the one GitHub's own build gets.

    governor-src-hash.py [--write | --check]
"""
import hashlib
import json
import pathlib
import sys

PLUGIN = pathlib.Path(__file__).resolve().parent.parent / "packages/shared/steamling-decky/steamling-control"
STAMP = PLUGIN / "dist/.src-hash"
# What rollup reads: the sources and the build's own configuration. Line endings are left out,
# so a Windows checkout hashes the same as the WSL one that built the bundle.
INPUTS = ("src", "rollup.config.js", "tsconfig.json", "package.json", "package-lock.json")


def src_hash():
    h = hashlib.sha256()
    files = []
    for name in INPUTS:
        p = PLUGIN / name
        files += sorted(f for f in p.rglob("*") if f.is_file()) if p.is_dir() else [p]
    for f in sorted(files, key=lambda f: f.relative_to(PLUGIN).as_posix()):
        h.update(f.relative_to(PLUGIN).as_posix().encode() + b"\0")
        h.update(f.read_bytes().replace(b"\r\n", b"\n") + b"\0")
    return h.hexdigest()


def main():
    now = src_hash()
    if sys.argv[1:] == ["--write"]:
        STAMP.write_text(now + "\n")
        return 0
    if sys.argv[1:] == ["--check"]:
        try:
            built = STAMP.read_text().strip()
        except OSError:
            print("dist/.src-hash is missing: run npm run build in steamling-control")
            return 1
        if built != now:
            print("dist/index.js is older than src/: run npm run build in steamling-control and commit dist/")
            return 1
        # with a node_modules that's only a link, the map names the folder it leads to
        named = json.loads((PLUGIN / "dist/index.js.map").read_bytes())["sources"]
        if away := [f for f in named if ".." in f.split("/")]:
            print(f"dist/index.js.map names a file outside the plugin ({away[0]}): "
                  "run npm ci and npm run build in steamling-control and commit dist/")
            return 1
        return 0
    print(now)
    return 0


if __name__ == "__main__":
    sys.exit(main())
