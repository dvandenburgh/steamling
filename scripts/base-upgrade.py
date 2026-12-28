#!/usr/bin/env python3
"""base-upgrade.py - what moving to a new base does to a handheld that runs the old one.

A build against a new base always comes out whole: everything in it was compiled together. A
handheld gets there by `pacman -Syu`, which is a different thing in two ways, and `make snapshot`
runs this before a base goes live to catch both.

  new release  When the base's Boost goes from .so.1.92 to .so.1.93, Cemu is compiled against the
               new one, but under the version number it already had, so pacman leaves the old copy
               where it is and Cemu no longer starts. Such a package needs a higher pkgrel.
  in the way   A package the new base no longer carries stays installed. If it insists on a version
               of something that moved, or owns a file another package now ships, pacman refuses the
               whole update. steamling-base-lock's replaces= takes it out in the same step.

  base-upgrade.py check --old DB:FILES --new DB:FILES [--ours DB:FILES ...] [--roots LIST ...]
                        [--rerelease OUT] < packages
      packages: one "<package dir>|<name>|<package file>" line for each package the build made,
      compiled against the new base. OUT gets the dirs that need a new release, one per line.
      Exit 3 when a leftover package would stop the update.
  base-upgrade.py bump <package dir>...
      Raises pkgrel in each PKGBUILD: 4 to 5, 4.1 to 4.2.
"""
import argparse
import importlib.machinery
import importlib.util
import os
import re
import subprocess
import sys
import tarfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
from alpm import Repos, read_db, vercmp  # noqa: E402

_loader = importlib.machinery.SourceFileLoader("check_depends", os.path.join(HERE, "check-depends.py"))
_spec = importlib.util.spec_from_loader("check_depends", _loader)
check_depends = importlib.util.module_from_spec(_spec)
_loader.exec_module(check_depends)

PYTHON_DIR = re.compile(r"^usr/lib/python(3\.\d+)/")
PKGREL = re.compile(r"^(pkgrel=)(\d+(?:\.\d+)*)[ \t]*$", re.M)


def database(spec):
    db, _, files = spec.partition(":")
    return read_db(db, files or None)


def libraries(packages):
    return {os.path.basename(f) for p in packages for f in p.files if ".so" in os.path.basename(f)}


def pythons(packages):
    return {m.group(1) for p in packages for f in p.files if (m := PYTHON_DIR.match(f))}


def links(path):
    """(the libraries a package's arm64 programs load, whether they use Qt's private symbols)"""
    needed, private = set(), False
    with subprocess.Popen(["zstd", "-dcq", path], stdout=subprocess.PIPE) as proc:
        with tarfile.open(fileobj=proc.stdout, mode="r|") as t:
            for m in t:
                if not m.isfile():
                    continue
                f = t.extractfile(m)
                head = f.read(64)
                if head[:4] != check_depends.ELF_MAGIC:
                    continue
                data = head + f.read()
                libs = check_depends.elf_needed(data)
                if libs:
                    needed.update(libs)
                    private = private or b"_PRIVATE_API" in data
    return needed, private


def rereleases(built, old, new, ours):
    """{package dir: why} for what a handheld has to get again, at a version it doesn't have"""
    had, has, mine = libraries(old.values()), libraries(new.values()), libraries(ours.values())
    lasting = pythons(old.values()) & pythons(new.values())
    qt = [tuple(db["qt6-base"].version.split(":")[-1].split(".")[:2]) for db in (old, new) if "qt6-base" in db]
    out = {}
    for pkgdir, name, path in built:
        why = []
        if name in ours:
            for v in sorted(pythons([ours[name]]) - lasting):
                why.append(f"has files for Python {v}")
        if not path.endswith("-any.pkg.tar.zst"):
            needed, private = links(path)
            why += sorted(n for n in needed if n in has and n not in had and n not in mine)
            if private and len(qt) == 2 and qt[0] != qt[1]:
                why.append(f"Qt {'.'.join(qt[1])}'s private interface")
        if why:
            out.setdefault(pkgdir, []).append(f"{name}: {', '.join(why)}")
    return out


def roots(files):
    for path in files:
        for line in open(path, encoding="utf-8"):
            if line := line.split("#", 1)[0].strip():
                yield line


def in_the_way(old, new, ours, wanted):
    """([(package, why)] that would stop the update, [packages the new base has older])"""
    was, served = Repos(ours, old), Repos(ours, new)
    before, _ = was.closure(wanted)
    after, _ = served.closure(wanted)
    left = {n: p for n, p in before.items() if n not in served.packages
            and not any(p.matches(r) for q in served.packages.values() for r in q.replaces)}
    rest = Repos(left)
    owner = {f: p.name for p in after.values() for f in p.files if not f.endswith("/")}
    blockers = []
    for name, p in sorted(left.items()):
        why = [f"needs {d}" for d in p.depends if was.find(d) and not served.find(d) and not rest.find(d)]
        for q in after.values():
            if any(p.matches(c) for c in q.conflicts) or any(q.matches(c) for c in p.conflicts):
                why.append(f"conflicts with {q.name} {q.version}")
        clash = sorted({owner[f] for f in p.files if f in owner})
        why += [f"owns files {q} now ships" for q in clash]
        if why:
            blockers.append((p, why))
    older = [(p, new[n]) for n, p in sorted(before.items())
             if n in new and n not in ours and vercmp(new[n].version, p.version) < 0]
    return blockers, older


def check(a):
    old, new = database(a.old), database(a.new)
    built = [line.rstrip("\n").split("|") for line in sys.stdin if line.strip()]
    # a retired package can sit in the local repo long after its PKGBUILD went
    names, ours = {name for _, name, _ in built}, {}
    for spec in a.ours:
        ours.update({n: p for n, p in database(spec).items() if n in names})
    again = rereleases(built, old, new, ours)
    if again:
        print("These use something the new base moved, so handhelds need them under a new release number:")
        for lines in again.values():
            for line in lines:
                print(f"  {line}")
    else:
        print("Nothing of ours uses a library the new base moved: no new release numbers needed.")
    if a.rerelease:
        with open(a.rerelease, "w", encoding="utf-8") as f:
            f.writelines(f"{d}\n" for d in sorted(again))
    blockers, older = in_the_way(old, new, ours, [*roots(a.roots), *ours])
    for p, q in older:
        print(f"Older in the new base: {p.name} {p.version} -> {q.version}. Handhelds keep the one they have.")
    if not blockers:
        return 0
    print("No longer in the base, and pacman would refuse the update because of them:")
    for p, why in blockers:
        print(f"  {p.name} {p.version}: {'; '.join(why)}")
    print("Add to replaces=() in packages/shared/steamling-base-lock/PKGBUILD:")
    print("  " + " ".join(f"'{p.name}<={p.version}'" for p, _ in blockers))
    return 3


def bump(dirs):
    for d in dirs:
        path = os.path.join(d, "PKGBUILD")
        text = open(path, encoding="utf-8").read()
        m = PKGREL.search(text)
        if not m:
            print(f"{path}: no plain pkgrel= line, raise its release by hand", file=sys.stderr)
            return 1
        head, _, last = m.group(2).rpartition(".")
        rel = f"{head}.{int(last) + 1}" if head else str(int(last) + 1)
        with open(path, "w", encoding="utf-8", newline="\n") as f:
            f.write(text[:m.start(2)] + rel + text[m.end(2):])
        print(f"{os.path.basename(d)}: pkgrel {m.group(2)} -> {rel}")
    return 0


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = ap.add_subparsers(dest="command", required=True)
    c = sub.add_parser("check")
    c.add_argument("--old", required=True, metavar="DB:FILES")
    c.add_argument("--new", required=True, metavar="DB:FILES")
    c.add_argument("--ours", action="append", default=[], metavar="DB:FILES")
    c.add_argument("--roots", action="append", default=[], metavar="LIST")
    c.add_argument("--rerelease", metavar="OUT")
    b = sub.add_parser("bump")
    b.add_argument("dirs", nargs="+")
    a = ap.parse_args()
    return check(a) if a.command == "check" else bump(a.dirs)


if __name__ == "__main__":
    sys.exit(main())
