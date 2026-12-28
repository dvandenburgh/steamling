"""alpm.py - the little of pacman the base checks need: how it orders versions, what its repo
databases say, and which package satisfies a dependency. Imported by check-base-deps.py,
check-pkg-versions.py and base-upgrade.py."""
import io
import re
import subprocess
import tarfile

DEP = re.compile(r"^([^<>=]+?)(?:(>=|<=|=|<|>)(.+))?$")
SEGMENT = re.compile(r"[0-9]+|[A-Za-z]+")


def _verrevcmp(a, b):
    """alpm's rpmvercmp: runs of digits and of letters, compared one by one."""
    i = j = 0
    while i < len(a) and j < len(b):
        si, sj = i, j
        while i < len(a) and not (a[i].isascii() and a[i].isalnum()):
            i += 1
        while j < len(b) and not (b[j].isascii() and b[j].isalnum()):
            j += 1
        if i == len(a) or j == len(b):
            break
        if i - si != j - sj:  # more separators is the newer one
            return -1 if i - si < j - sj else 1
        x, y = SEGMENT.match(a, i).group(), SEGMENT.match(b, j).group()
        if x[0].isdigit() != y[0].isdigit():
            return 1 if x[0].isdigit() else -1
        i, j = i + len(x), j + len(y)
        if x[0].isdigit():
            x, y = int(x), int(y)
        if x != y:
            return 1 if x > y else -1
    left, right = a[i:], b[j:]
    if not left and not right:
        return 0
    # letters left over make a version older (a release candidate comes before the release), anything else newer
    if (not left and not right[0].isalpha()) or left[:1].isalpha():
        return -1
    return 1


def _split(version):
    epoch, sep, rest = version.partition(":")
    if not sep or not epoch.isdigit():
        epoch, rest = "0", version
    ver, _, rel = rest.rpartition("-")
    return (epoch, ver, rel) if ver else (epoch, rest, "")


def vercmp(a, b):
    """-1, 0 or 1, as vercmp(8). A missing release matches any."""
    if a == b:
        return 0
    (ea, va, ra), (eb, vb, rb) = _split(a), _split(b)
    return _verrevcmp(ea, eb) or _verrevcmp(va, vb) or (_verrevcmp(ra, rb) if ra and rb else 0)


def parse_dep(dep):
    """(name, operator or None, version or None)"""
    m = DEP.match(dep.strip())
    return m.groups() if m else (dep.strip(), None, None)


def meets(version, op, want):
    if op is None:
        return True
    if version is None:  # an unversioned provide never meets a versioned need
        return False
    c = vercmp(version, want)
    return {">=": c >= 0, "<=": c <= 0, "=": c == 0, "<": c < 0, ">": c > 0}[op]


class Package:
    def __init__(self, name, version, depends=(), provides=(), conflicts=(), replaces=(), files=()):
        self.name, self.version = name, version
        self.depends, self.provides = list(depends), list(provides)
        self.conflicts, self.replaces = list(conflicts), list(replaces)
        self.files = list(files)

    def matches(self, dep):
        """Whether this package is what `dep` names, by its own name or by something it provides."""
        name, op, want = parse_dep(dep)
        if name == self.name and meets(self.version, op, want):
            return True
        return any(n == name and meets(v, op, want) for n, _, v in map(parse_dep, self.provides))


def _open(path):
    raw = open(path, "rb").read()
    if raw[:4] == b"\x28\xb5\x2f\xfd":  # zstd: older Pythons' tarfile can't read it
        raw = subprocess.run(["zstd", "-dc"], input=raw, capture_output=True, check=True).stdout
    return tarfile.open(fileobj=io.BytesIO(raw))


def read_db(path, files=None):
    """{name: Package} from a repo database, repo-add's or Arch Linux ARM's (which keeps the
    dependencies in a file of their own), with file lists when a .files database is given."""
    entries = {}
    for source in filter(None, (path, files)):
        with _open(source) as tar:
            for m in tar:
                entry, _, kind = m.name.partition("/")
                if kind not in ("desc", "depends", "files"):
                    continue
                field, out = None, entries.setdefault(entry, {})
                if source is files and kind != "files":
                    continue
                for line in tar.extractfile(m).read().decode("utf-8", "replace").split("\n"):
                    if line.startswith("%") and line.endswith("%"):
                        field = line.strip("%")
                        out[field] = []
                    elif line and field:
                        out[field].append(line)
    return {e["NAME"][0]: Package(e["NAME"][0], e["VERSION"][0], e.get("DEPENDS", ()), e.get("PROVIDES", ()),
                                  e.get("CONFLICTS", ()), e.get("REPLACES", ()), e.get("FILES", ()))
            for e in entries.values() if "NAME" in e}


class Repos:
    """Several databases in pacman.conf order: the first one to carry a name wins."""

    def __init__(self, *databases):
        self.packages, self._provides = {}, {}
        for db in databases:
            for p in db.values():
                if p.name not in self.packages:
                    self.packages[p.name] = p
                    for v in p.provides:
                        self._provides.setdefault(parse_dep(v)[0], []).append(p)

    def names(self):
        return self.packages.keys() | self._provides.keys()

    def find(self, dep):
        """The package that satisfies `dep`, or None."""
        name = parse_dep(dep)[0]
        own = self.packages.get(name)
        if own and own.matches(dep):
            return own
        return next((p for p in self._provides.get(name, ()) if p.matches(dep)), None)

    def closure(self, roots):
        """({name: Package} the roots install, {dependency nothing satisfies: who needs it})"""
        seen, missing, todo = {}, {}, [(r, "") for r in roots]
        while todo:
            dep, why = todo.pop()
            p = self.find(dep)
            if p is None:
                missing.setdefault(dep, why)
            elif p.name not in seen:
                seen[p.name] = p
                todo.extend((d, p.name) for d in p.depends)
        return seen, missing
