#!/usr/bin/env python3
# Build-time gate for version constraints between this tree's own packages: a depends= that no
# in-tree package satisfies, or a conflicts=/breaks= that hits a sibling's current version, fails
# here rather than at the rootfs step's pacman transaction, most of a build later. Constraints on
# packages this tree does not build resolve against the base repos and are not checked here.
import glob
import os
import re
import subprocess
import sys

sys.dont_write_bytecode = True
from alpm import meets, vercmp  # noqa: E402

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))

# Sources a PKGBUILD in a throwaway bash and prints its package metadata, one "KEY value" line
# each. A split PKGBUILD's package_*() functions may set their own arrays; declare -f prints each
# array assignment on one line, so those lines are evaluated per package.
DUMP = r'''
cd "$(dirname "$1")" || exit 1
startdir="$PWD"
source "$1" >/dev/null 2>&1 || exit 1
printf 'V %s:%s-%s\n' "${epoch:-0}" "${pkgver}" "${pkgrel}"
emit() {
  local x
  for x in "${pkgname[@]}"; do printf 'N %s\n' "$x"; done
  for x in "${provides[@]}"; do printf 'P %s\n' "$x"; done
  for x in "${depends[@]}" "${makedepends[@]}" "${checkdepends[@]}" "${optdepends[@]}"; do printf 'D %s\n' "$x"; done
  for x in "${conflicts[@]}" "${breaks[@]}"; do printf 'C %s\n' "$x"; done
}
fns="$(declare -F | awk '$3 ~ /^package_/ { print $3 }')"
if [ -z "${fns}" ]; then emit; exit 0; fi
for f in ${fns}; do
  (
    pkgname=("${f#package_}")
    eval "$(declare -f "$f" | grep -E '^[[:space:]]*(depends|provides|conflicts|breaks)\+?=\(.*\);?$')"
    emit
  )
done
for x in "${makedepends[@]}" "${checkdepends[@]}"; do printf 'D %s\n' "$x"; done
'''

CONSTRAINT = re.compile(r"^([A-Za-z0-9@._+-]+?)(>=|<=|=|<|>)(\S+)$")

pkgs = []  # (pkgbuild, names, version, deps, conflicts)
offers = {}  # name -> [(version, pkgbuild)]; pkgname and versioned provides= only, as pacman
errors = []
recipes = {}


def kernel_envs():
    # packages/soc/linux-steamling is one recipe for every SoC: build-packages.sh names and versions
    # it from kernel/<soc>/kernel.conf, so it is read once per SoC with that SoC's values.
    for kc in sorted(glob.glob(os.path.join(ROOT, "kernel/*/kernel.conf"))):
        soc = os.path.basename(os.path.dirname(kc))
        out = subprocess.run(["bash", "-c", '. "$1" >/dev/null 2>&1; printf "%s\\n%s\\n%s" '
                              '"${KERNEL_VERSION:-}" "${KERNEL_PKGREL:-}" "${KERNEL_LEGACY_NAMES:-}"',
                              "_", kc], capture_output=True, text=True).stdout.split("\n")
        yield {"STEAMLING_SOC": soc, "STEAMLING_KERNEL_PKG": f"linux-steamling-{soc}",
               "STEAMLING_KERNEL_VERSION": out[0], "STEAMLING_KERNEL_PKGREL": out[1],
               "STEAMLING_KERNEL_LEGACY_NAMES": out[2] if len(out) > 2 else "",
               "STEAMLING_BOOTLOADER": "none"}


runs = []
for pb in sorted(glob.glob(os.path.join(ROOT, "packages/*/*/PKGBUILD"))
                 + glob.glob(os.path.join(ROOT, "devices/*/packages/*/PKGBUILD"))):
    if os.path.relpath(pb, ROOT) == "packages/soc/linux-steamling/PKGBUILD":
        runs += [(pb, env) for env in kernel_envs()]
    elif os.path.relpath(pb, ROOT) == "packages/soc/steamling-bootloader/PKGBUILD":
        # one recipe per SoC too, named from STEAMLING_SOC
        runs += [(pb, {"STEAMLING_SOC": env["STEAMLING_SOC"]}) for env in kernel_envs()]
    else:
        runs.append((pb, {}))
for pb, extra in runs:
    rel = os.path.relpath(pb, ROOT)
    r = subprocess.run(["bash", "-c", DUMP, "_", pb], capture_output=True, text=True,
                       env={**os.environ, **extra})
    if r.returncode != 0:
        errors.append(f"{rel}: could not be sourced")
        continue
    ver, names, deps, conflicts = None, [], [], []
    for line in r.stdout.splitlines():
        key, _, val = line.partition(" ")
        if key == "V":
            ver = val
        elif key == "N":
            names.append(val)
            recipes[val] = ver
            offers.setdefault(val, []).append((ver, rel))
        elif key == "P":
            m = re.match(r"^([^=<>]+)=(\S+)$", val)
            if m:
                offers.setdefault(m.group(1), []).append((m.group(2), rel))
        elif key == "D":
            deps.append(val.split(":", 1)[0].strip())  # optdepends carry ": why"
        elif key == "C":
            conflicts.append(val)
    pkgs.append((rel, names, deps, conflicts))

for rel, names, deps, conflicts in pkgs:
    for d in sorted(set(deps)):
        m = CONSTRAINT.match(d)
        if not m or m.group(1) not in offers:
            continue
        name, op, want = m.groups()
        if not any(meets(v, op, want) for v, _ in offers[name]):
            have = ", ".join(sorted({v.removeprefix("0:") for v, _ in offers[name]}))
            errors.append(f"{rel}: depends on {d}, the tree builds {name} {have}")
    for c in sorted(set(conflicts)):
        m = CONSTRAINT.match(c)
        if not m or m.group(1) in names:
            continue
        name, op, want = m.groups()
        for v, src in offers.get(name, []):
            if meets(v, op, want):
                errors.append(f"{rel}: conflicts with {c}, the tree builds {name} {v.removeprefix('0:')} ({src})")

# An incremental build can legitimately leave the cached image behind the tree.
# Compare real package names only, never a versioned provides= from another package.
if len(sys.argv) == 2:
    local = os.path.join(sys.argv[1], "var/lib/pacman/local")
    for desc in sorted(glob.glob(os.path.join(local, "*/desc"))):
        parts = os.path.basename(os.path.dirname(desc)).rsplit("-", 2)
        if len(parts) != 3 or parts[0] not in recipes:
            continue
        name, version, release = parts
        installed = f"{version}-{release}"
        if vercmp(installed, recipes[name]) < 0:
            print(f"cached rootfs: {name} {installed}, tree {recipes[name].removeprefix('0:')}")

for e in errors:
    print(e)
sys.exit(1 if errors else 0)
