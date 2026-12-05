#!/usr/bin/env python3
"""Read files from an ISO 9660 CD image (the GOG JA1.gog / jadg.gog) in plain Python, without bsdtar.

The DG converter (tools/dgconvert.py, Insert #13992) uses it so a player needs only Python 3. Primary volume
descriptor only (the GOG images have no Rock Ridge and the game uses 8.3 upper-case names); a name loses its ";1"
version and a trailing dot. Lookups ignore letter case.

usage: python3 tools/isofs.py IMAGE [DIR]      list a folder of the image
"""
import struct
import sys

SECTOR = 2048


class Iso:
    def __init__(self, path):
        self.path = path
        self.f = open(path, "rb")
        pvd = self._read(16 * SECTOR, SECTOR)
        if pvd[1:6] != b"CD001" or pvd[0] != 1:
            raise ValueError(f"{path}: not an ISO 9660 image")
        self.root = self._record(pvd, 156)
        self._dirs = {}

    def close(self):
        self.f.close()

    def _read(self, at, n):
        self.f.seek(at)
        return self.f.read(n)

    @staticmethod
    def _record(buf, at):
        """(name, extent sector, size, is_dir) of the directory record at buf[at]."""
        ln = buf[at]
        extent, size = struct.unpack_from("<I", buf, at + 2)[0], struct.unpack_from("<I", buf, at + 10)[0]
        flags, nlen = buf[at + 25], buf[at + 32]
        name = buf[at + 33:at + 33 + nlen]
        if name in (b"\0", b"\1"):
            name = b"." if name == b"\0" else b".."
        name = name.decode("latin-1").split(";")[0]
        if name.endswith(".") and name not in (".", ".."):
            name = name[:-1]
        return name, extent, size, bool(flags & 2), ln

    def listdir(self, rel=""):
        """{UPPER name: (name, extent, size, is_dir)} of the folder rel ('' = root)."""
        key = rel.strip("/").upper()
        if key in self._dirs:
            return self._dirs[key]
        if key:
            parent, _, leaf = key.rpartition("/")
            e = self.listdir(parent).get(leaf)
            if e is None or not e[3]:
                raise FileNotFoundError(f"{self.path}:{rel}")
            extent, size = e[1], e[2]
        else:
            extent, size = self.root[1], self.root[2]
        data = self._read(extent * SECTOR, size)
        out, at = {}, 0
        while at < len(data):
            if data[at] == 0:                       # records do not cross a sector: skip to the next one
                at = (at // SECTOR + 1) * SECTOR
                continue
            name, ext, sz, isdir, ln = self._record(data, at)
            if name not in (".", ".."):
                out[name.upper()] = (name, ext, sz, isdir)
            at += ln
        self._dirs[key] = out
        return out

    def exists(self, rel):
        parent, _, leaf = rel.strip("/").upper().rpartition("/")
        try:
            return leaf in self.listdir(parent)
        except FileNotFoundError:
            return False

    def read(self, rel):
        parent, _, leaf = rel.strip("/").upper().rpartition("/")
        e = self.listdir(parent).get(leaf)
        if e is None or e[3]:
            raise FileNotFoundError(f"{self.path}:{rel}")
        return self._read(e[1] * SECTOR, e[2])


if __name__ == "__main__":
    if len(sys.argv) < 2:
        print(__doc__)
        sys.exit(2)
    iso = Iso(sys.argv[1])
    for k, (n, _, sz, d) in sorted(iso.listdir(sys.argv[2] if len(sys.argv) > 2 else "").items()):
        print(f"{n}/" if d else f"{n} {sz}")
