#!/usr/bin/env python3
"""check-base-deps.py - can every package we build find what it depends on?

The build chroot and the image only see two sources: the frozen base ([steamling-base]) and the
packages this tree builds. A PKGBUILD that depends on something neither has builds fine on a
machine with live Arch Linux ARM and then fails halfway through a real build, after everything
before it took half an hour. This reads every PKGBUILD's depends and makedepends (arch-specific
and split-package ones too), plus config/packages/base.list and base-extras.list, and checks each
name against the base database and our own pkgname/provides lists. Names only: the base is
frozen, so a version constraint it can't meet shows up at the first build anyway.

The base database is fetched once per snapshot label into build/cache/base-db/ and reused, so this
works offline after the first run. With no copy and no network it says so and passes.

Usage: check-base-deps.py [--db FILE]     (exit 1 on anything unresolved)
"""
import argparse
import atexit
import io
import os
import pathlib
import re
import subprocess
import sys
import tarfile
import tempfile
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent

# Prints one "KIND value" line per entry. Split packages keep their own depends/provides inside
# package_<name>(); `declare -f` prints those arrays on one line, so they can be eval'd on their own.
EXTRACT = r'''
# makepkg's own environment for this dir (the kernel and bootloader recipes take their names from it)
source "$1/scripts/lib.sh" >/dev/null 2>&1 || exit 3
eval "export $(pkg_env "${PWD}")"
. ./PKGBUILD >/dev/null 2>&1 || exit 3
for n in "${pkgname[@]}"; do echo "NAME $n"; done
for v in "${provides[@]}" "${provides_aarch64[@]}"; do echo "PROV $v"; done
for v in "${depends[@]}" "${depends_aarch64[@]}"; do echo "DEP $v"; done
for v in "${makedepends[@]}" "${makedepends_aarch64[@]}"; do echo "MAKE $v"; done
for n in "${pkgname[@]}"; do
  declare -f "package_${n}" >/dev/null || continue
  depends=(); provides=()
  while IFS= read -r l; do eval "${l%;}"; done < <(declare -f "package_${n}" | grep -E '^\s*(depends|provides)(_aarch64)?\+?=\(')
  for v in "${depends[@]}"; do echo "DEP $v"; done
  for v in "${provides[@]}"; do echo "PROV $v"; done
done
'''


def bare(dep):
    """A dependency's bare name: version constraints, soname versions and reasons go."""
    return re.split(r"[<>=:]", dep.strip(), maxsplit=1)[0].strip()


def conf_value(name):
    """A setting as the build sees it (lib.sh reads steamling.conf and local.conf)."""
    script = f'source scripts/lib.sh >/dev/null 2>&1; printf %s "${{{name}}}"'
    out = subprocess.run(["bash", "-c", script], cwd=ROOT, capture_output=True, text=True)
    return out.stdout.strip()


def base_db(path=None):
    """The base db: --db, else a cached copy for this snapshot, else a fresh download."""
    if path:
        return pathlib.Path(path), None
    label = conf_value("STEAMLING_BASE_SNAPSHOT")
    url = conf_value("STEAMLING_BASE_URL")
    repo = conf_value("STEAMLING_BASE_REPO") or "steamling-base"
    if not label or not url:
        return None, "no pinned base (STEAMLING_BASE_SNAPSHOT/STEAMLING_BASE_URL unset)"
    cache = ROOT / "build/cache/base-db" / label / f"{repo}.db"
    if cache.is_file() and cache.stat().st_size > 0:
        return cache, None
    try:
        with urllib.request.urlopen(f"{url}/{repo}.db", timeout=30) as r:
            data = r.read()
    except OSError as e:
        return None, f"base {label}: no cached database and the download failed ({e})"
    try:
        cache.parent.mkdir(parents=True, exist_ok=True)
        tmp = cache.with_suffix(".part")
        tmp.write_bytes(data)
        os.replace(tmp, cache)
    except OSError:
        # build/cache made by an earlier sudo run isn't ours to write: check this copy, keep none.
        fd, name = tempfile.mkstemp(suffix=".db")
        with os.fdopen(fd, "wb") as f:
            f.write(data)
        atexit.register(os.unlink, name)
        return pathlib.Path(name), None
    return cache, None


def read_db(path):
    """Every name and provide the db carries."""
    served = set()
    raw = path.read_bytes()
    if raw[:4] == b"\x28\xb5\x2f\xfd":  # zstd: older Pythons' tarfile can't read it
        raw = subprocess.run(["zstd", "-dc"], input=raw, capture_output=True, check=True).stdout
    with tarfile.open(fileobj=io.BytesIO(raw)) as tar:
        for m in tar.getmembers():
            if not m.name.endswith("/desc"):
                continue
            field = None
            for line in tar.extractfile(m).read().decode("utf-8", "replace").splitlines():
                if line.startswith("%") and line.endswith("%"):
                    field = line
                elif line and field in ("%NAME%", "%PROVIDES%"):
                    served.add(bare(line))
    return served


def pkgbuilds():
    for pattern in ("packages/*/*/PKGBUILD", "devices/*/packages/*/PKGBUILD"):
        yield from sorted(ROOT.glob(pattern))


def ours():
    """(names+provides we build, [(pkgbuild dir, kind, dep)])"""
    built, needs = set(), []
    for pb in pkgbuilds():
        out = subprocess.run(["bash", "-c", EXTRACT, "_", str(ROOT)], cwd=pb.parent, capture_output=True, text=True)
        if out.returncode:
            needs.append((pb.parent, "PKGBUILD", "does not source cleanly"))
            continue
        for line in out.stdout.splitlines():
            kind, _, value = line.partition(" ")
            if not value:
                continue
            if kind in ("NAME", "PROV"):
                built.add(bare(value))
            else:
                needs.append((pb.parent, kind, bare(value)))
    return built, needs


def listed(name):
    p = ROOT / "config/packages" / name
    if not p.is_file():
        return []
    out = []
    for line in p.read_text(encoding="utf-8").splitlines():
        line = line.split("#", 1)[0].strip()
        if line:
            out.append(line)
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--db", help="read this base db instead of the pinned one")
    args = ap.parse_args()

    db, why = base_db(args.db)
    if db is None:
        print(f"skipped: {why}")
        return 0
    base = read_db(db)
    built, needs = ours()
    have = base | built

    problems = []
    for where, kind, dep in needs:
        if kind == "PKGBUILD":
            problems.append(f"{where.relative_to(ROOT)}: {dep}")
        elif dep not in have:
            what = "depends on" if kind == "DEP" else "builds with"
            problems.append(f"{where.relative_to(ROOT)} {what} {dep}, which neither the base nor this tree has")
    # base.list installs from ALARM-in-the-base only; base-extras.list is hosted from it.
    for name in ("base.list", "base-extras.list"):
        for pkg in listed(name):
            if pkg not in base:
                problems.append(f"config/packages/{name} names {pkg}, which the base doesn't carry")

    for p in sorted(set(problems)):
        print(p)
    if problems:
        print("Add what's missing to a base (make extend-base for light packages, a new snapshot for "
              "anything heavier), or drop the dependency.")
        return 1
    print(f"ok ({len(needs)} dependencies, {len(base)} base entries, {len(built)} of ours)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
