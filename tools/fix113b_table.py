#!/usr/bin/env python3
"""Insert #14729 part 1: the 1.13b data fix table of port/ja1front/src/fix113b.rs.

A plain GOG 1.13 folder holds the 1.13 DAT/XRA.DAT and DAT/QUESTS.DAT; the official 1.13b patch changes 4 + 204 bytes
of them (JA.EXE 1.13b = version text + padding only, #24). The port applies the byte table below to the 1.13 bytes
(gated by their SHA-256), so a GOG folder reads the 1.13b data with no patch download.

usage: ./t fix113b_table            print the generated block
       ./t fix113b_table --write    rewrite the block between the markers in fix113b.rs
       ./t fix113b_table --check    assert the block in fix113b.rs equals the one made from rom/ + the 1.13b patch
Sources: rom/DAT/<f> (1.13, equal to the CD copies) and third_party/ja115m/patch/JA113B/DAT/<f> (1.13b).
"""
import hashlib
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RS = os.path.join(ROOT, "port/ja1front/src/fix113b.rs")
BEGIN, END = "// BEGIN fix113b_table (generated)\n", "// END fix113b_table\n"
FILES = (("XRA", "XRA.DAT"), ("QUESTS", "QUESTS.DAT"))


def block():
    out = [BEGIN]
    for name, f in FILES:
        old = open(os.path.join(ROOT, "rom/DAT", f), "rb").read()
        new = open(os.path.join(ROOT, "third_party/ja115m/patch/JA113B/DAT", f), "rb").read()
        assert len(old) == len(new), f
        rows = [(i, a, b) for i, (a, b) in enumerate(zip(old, new)) if a != b]
        out.append(f"/// DAT\\{f}: SHA-256 of the 1.13 bytes ({len(old)} B) and of the 1.13b bytes.\n")
        out.append(f'pub const {name}_113: &str = "{hashlib.sha256(old).hexdigest()}";\n')
        out.append(f'pub const {name}_113B: &str = "{hashlib.sha256(new).hexdigest()}";\n')
        out.append(f"/// DAT\\{f}: (offset, 1.13 byte, 1.13b byte).\n")
        out.append(f"pub const {name}: [(u32, u8, u8); {len(rows)}] = [\n")
        for k in range(0, len(rows), 6):
            out.append("    " + " ".join(f"({i}, {a}, {b})," for i, a, b in rows[k:k + 6]) + "\n")
        out.append("];\n")
    out.append(END)
    return "".join(out)


def main():
    b = block()
    if len(sys.argv) < 2:
        sys.stdout.write(b)
        return 0
    src = open(RS).read()
    i, j = src.find(BEGIN), src.find(END)
    assert i >= 0 and j > i, "markers missing in " + RS
    have = src[i:j + len(END)]
    if sys.argv[1] == "--write":
        open(RS, "w").write(src[:i] + b + src[j + len(END):])
        print("fix113b_table: written")
        return 0
    if sys.argv[1] == "--check":
        if have != b:
            print("fix113b_table: FAIL (fix113b.rs table differs from rom/ + JA113B)")
            return 1
        print("fix113b_table: OK (XRA + QUESTS tables equal the 1.13 -> 1.13b bytes)")
        return 0
    print(__doc__)
    return 2


if __name__ == "__main__":
    sys.exit(main())
