#!/usr/bin/env python3
"""check-base-deps.py - can every package we build find what it depends on?

The build chroot and the image only see two sources: the frozen base ([steamling-base]) and the
packages this tree builds. A PKGBUILD that depends on something neither has, or on a version the
base doesn't have, builds fine on a machine with live Arch Linux ARM and then fails halfway through
a real build, after everything before it took half an hour. This reads every PKGBUILD's depends and
makedepends (arch-specific and split-package ones too, and the opt-in packages a normal build
leaves out), plus config/packages/base.list and base-extras.list, and checks each one against the
base database and our own packages, then everything the base's packages need in turn.

It also names what config/packages/base-copies.list says was made for an older base package.

  (nothing)   the pinned base. Its database is fetched once per snapshot label into
              build/cache/base-db/ and reused, so this works offline after the first run. With no
              copy and no network it says so and passes.
  --db FILE   a base about to be published (make snapshot).
  --live      today's Arch Linux ARM, which the next base will be cut from (make base-check): a
              minute here instead of hours into scripts/own-base.fish.

Usage: check-base-deps.py [--db FILE | --live]     (exit 1 on anything unresolved)
"""
import argparse
import atexit
import os
import pathlib
import subprocess
import sys
import tempfile
import time
import urllib.request

sys.dont_write_bytecode = True
from alpm import Package, Repos, meets, parse_dep, read_db, vercmp  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parent.parent

# Prints one "KIND value" line per entry. Split packages keep their own depends/provides inside
# package_<name>(); `declare -f` prints those arrays on one line, so they can be eval'd on their own.
EXTRACT = r'''
# makepkg's own environment for this dir (the kernel and bootloader recipes take their names from it)
source "$1/scripts/lib.sh" >/dev/null 2>&1 || exit 3
eval "export $(pkg_env "${PWD}")"
startdir="${PWD}"
. ./PKGBUILD >/dev/null 2>&1 || exit 3
echo "VER ${epoch:+${epoch}:}${pkgver}-${pkgrel}"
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
    # Kept under this snapshot's name from here on, so it has to be this one: GitHub can hand out the
    # file it replaced for minutes, but not to an address with a query it hasn't seen.
    fresh = f"?fresh={time.time_ns()}" if url.startswith("http") else ""
    try:
        with urllib.request.urlopen(f"{url}/{repo}.db{fresh}", timeout=30) as r:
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


def live_dbs():
    """Arch Linux ARM's own databases, in pacman.conf order."""
    mirror = conf_value("STEAMLING_ALARM_PKG_MIRROR")
    out = []
    with tempfile.TemporaryDirectory() as d:
        for repo in ("core", "extra", "alarm", "aur"):
            path = os.path.join(d, repo)
            try:
                with urllib.request.urlopen(f"{mirror}/{repo}/{repo}.db", timeout=60) as r, open(path, "wb") as f:
                    f.write(r.read())
            except OSError as e:
                sys.exit(f"couldn't fetch {mirror}/{repo}/{repo}.db ({e}): try again in a while")
            out.append(read_db(path))
    return out


def pkgbuilds():
    for pattern in ("packages/*/*/PKGBUILD", "devices/*/packages/*/PKGBUILD"):
        yield from sorted(ROOT.glob(pattern))


def ours():
    """({name: Package} we build, [(pkgbuild dir, kind, dep)])"""
    built, needs = {}, []
    for pb in pkgbuilds():
        out = subprocess.run(["bash", "-c", EXTRACT, "_", str(ROOT)], cwd=pb.parent, capture_output=True, text=True)
        if out.returncode:
            needs.append((pb.parent, "PKGBUILD", "does not source cleanly"))
            continue
        got = {}
        for line in out.stdout.splitlines():
            kind, _, value = line.partition(" ")
            if value:
                got.setdefault(kind, []).append(value.strip())
        for name in got.get("NAME", ()):
            built[name] = Package(name, got["VER"][0], got.get("DEP", ()), got.get("PROV", ()))
        needs += [(pb.parent, kind, dep) for kind in ("DEP", "MAKE") for dep in got.get(kind, ())]
    return built, needs


def listed(name):
    """The entries of a list in config/packages: [[field, ...], ...]"""
    p = ROOT / "config/packages" / name
    if not p.is_file():
        return []
    return [line.split("#", 1)[0].split() for line in p.read_text(encoding="utf-8").splitlines()
            if line.split("#", 1)[0].strip()]


def outdated_copies(base):
    """What was made for an older version of a base package than this base has."""
    for name, made_for, path in listed("base-copies.list"):
        have = base.packages.get(name)
        if have and vercmp(have.version.split(":", 1)[-1].rpartition("-")[0], made_for) > 0:
            yield f"{name} is {have.version} there, and {path} was made for {made_for} (config/packages/base-copies.list)"


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    which = ap.add_mutually_exclusive_group()
    which.add_argument("--db", help="read this base db instead of the pinned one")
    which.add_argument("--live", action="store_true", help="check against today's Arch Linux ARM")
    args = ap.parse_args()

    if args.live:
        base, where = Repos(*live_dbs()), "Arch Linux ARM"
    else:
        db, why = base_db(args.db)
        if db is None:
            print(f"skipped: {why}")
            return 0
        base, where = Repos(read_db(db)), "the base"
    built, needs = ours()
    both = Repos(built, base.packages)

    def lacks(dep):
        """Why nothing satisfies `dep`, or None."""
        name, op, want = parse_dep(dep)
        # our packages' versions against each other are check-pkg-versions.py's job
        if both.find(dep) or (name in built and op):
            return None
        if both.find(name) is None:
            return f"neither {where} nor this tree has"
        have = both.packages.get(name)
        return f"but {where} has {have.version}" if have and not meets(have.version, op, want) else f"which {where} doesn't have"

    problems = set()
    for d, kind, dep in needs:
        if kind == "PKGBUILD":
            problems.add(f"{d.relative_to(ROOT)}: {dep}")
        elif why := lacks(dep):
            what = "depends on" if kind == "DEP" else "builds with"
            problems.add(f"{d.relative_to(ROOT)} {what} {dep}, {'which ' if why.startswith('neither') else ''}{why}")
    # base.list installs from ALARM-in-the-base only; base-extras.list is hosted from it.
    roots = [dep for _, kind, dep in needs if kind != "PKGBUILD"]
    for name in ("base.list", "base-extras.list"):
        for (pkg, *_) in listed(name):
            roots.append(pkg)
            if pkg not in base.packages:
                problems.add(f"config/packages/{name} names {pkg}, which {where} doesn't carry")
    # What those need in turn: Arch Linux ARM caught between a library and what links it, or a base
    # that lost something on the way.
    for dep, who in both.closure(roots)[1].items():
        if who in base.packages:
            problems.add(f"{who} {base.packages[who].version} needs {dep}, {lacks(dep) or 'which nothing has'}")

    for p in sorted(problems):
        print(p)
    if problems and args.live:
        print("A line about one of our packages needs fixing here first. One about Arch Linux ARM's own is usually "
              "gone in a day, once it has rebuilt everything.")
    elif problems and not args.db:
        print("Add what's missing to a base (make extend-base for light packages, a new snapshot for "
              "anything heavier), or drop the dependency.")
    elif not problems:
        print(f"ok ({len(needs)} dependencies, {len(base.packages)} packages in {where}, {len(built)} of ours)")
    for line in outdated_copies(base):
        print(f"worth a look: {line}")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
