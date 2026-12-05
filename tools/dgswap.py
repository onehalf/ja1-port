#!/usr/bin/env python3
"""Proof mod: put a Deadly Games merc into a JA1 profile slot, made only from DG files.

usage: .venv/bin/python tools/dgswap.py OUT_GAME_DIR [DG_ID] [JA_SLOT]
OUT_GAME_DIR = a new folder: symlinks to build/game113b plus the changed files (EDT/*, DAT/MAIN.DAT, AIM|DAY|PST/<slot>).
"""
import os, struct, sys
RE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))   # tools/, or the package's dgconvert/ folder
from datarc import members  # noqa: E402

GAME = os.path.join(RE, "build/game113b")
DG = os.path.join(RE, "third_party/deadly_games")
DG_HD, DG_CD = os.path.join(DG, "rom"), os.path.join(DG, "cd")

# JA1 profile offset <- DG PROF.EDT offset (found by value match over the 60 shared mercs, >= 54/60 equal)
PROF_MAP = {0x2A: 0x44, 0x2C: 0x45, 0x2D: 0x48, 0x2E: 0x47, 0x2F: 0x4D, 0x36: 0x53, 0x37: 0x54, 0x3A: 0x57, 0x3C: 0x58,
            0x40: 0x49, 0x41: 0x4A, 0x42: 0x46, 0x43: 0x4B, 0x44: 0x43, 0x48: 0x41, 0x49: 0x42, 0x4A: 0x4C}
# JA1 quote slot <- DG quote slot, by meaning (strategic.md refusal reasons; DG text of the shared mercs)
AIM_MAP = {0: 0, 1: 1, 2: 2, 3: 3, 7: 7, 8: 8, 10: 10}
DAY_MAP = {0: 1, 1: 41, 2: 2, 3: 3, 4: 4, 5: 5, 6: 6, 7: 7, 8: 8, 9: 9, 10: 10, 12: 21, 13: 13, 14: 14, 15: 15, 16: 16,
           19: 19, 22: 22, 23: 23, 29: 20, 30: 30, 32: 32}
PST_MAP = {1: 1, 2: 2, 3: 3, 6: 6, 12: 12}
CATS = {"AIM": ("AIMQUOTE.EDT", 14, "AIM.EDT", 33, AIM_MAP, "AIM", "AIM"),
        "DAY": ("DAYQUOTE.EDT", 33, "DAY.EDT", 44, DAY_MAP, "DAY", "DAY"),
        "PST": ("PSTQUOTE.EDT", 15, "POST.EDT", 15, PST_MAP, "PST", "PST")}
NEW_DG = range(60, 70)


def rd(*p):
    return open(os.path.join(*p), "rb").read()


def arc_read(path):
    d = rd(path)
    return [(n, d[o:o + s]) for n, o, s in members(d)], d[:16]


def arc_write(name16, items, cap=80):
    """Sir-tech archive: entry 0 = header (name, cap, count = members + 1), entries 1.., data at cap * 0x20."""
    cap = max(cap, len(items) + 1)
    head = bytearray(name16.ljust(16, b"\0")[:16] + struct.pack("<II", cap, len(items) + 1) + bytes(8))
    data_at = cap * 0x20
    body = bytearray()
    for n, b in items:
        head += n.encode("latin-1").ljust(16, b"\0") + struct.pack("<II", data_at + len(body), len(b)) + bytes(8)
        body += b
    head += bytes(data_at - len(head))
    return bytes(head) + bytes(body)


def pcx_decode(b):
    x0, y0, x1, y1 = struct.unpack_from("<4H", b, 4)
    w, h, pitch = x1 - x0 + 1, y1 - y0 + 1, struct.unpack_from("<H", b, 66)[0]
    out, i = bytearray(), 128
    while len(out) < pitch * h:
        c = b[i]; i += 1
        if c >= 0xC0:
            out += bytes([b[i]]) * (c & 0x3F); i += 1
        else:
            out.append(c)
    px = bytearray()
    for y in range(h):
        px += out[y * pitch:y * pitch + w]
    return w, h, px, b[-769:]


def pcx_encode(w, h, px, pal769, hdr):
    hdr = bytearray(hdr[:128])
    struct.pack_into("<4H", hdr, 4, 0, 0, w - 1, h - 1)
    struct.pack_into("<H", hdr, 66, w)
    out = bytearray()
    for y in range(h):
        row, x = px[y * w:(y + 1) * w], 0
        while x < w:
            c, n = row[x], 1
            while x + n < w and row[x + n] == c and n < 63:
                n += 1
            if n > 1 or c >= 0xC0:
                out += bytes([0xC0 | n, c])
            else:
                out.append(c)
            x += n
    return bytes(hdr) + bytes(out) + pal769


def main():
    out = sys.argv[1]
    dg_id = int(sys.argv[2]) if len(sys.argv) > 2 else 60
    slot = int(sys.argv[3]) if len(sys.argv) > 3 else 1
    os.makedirs(out, exist_ok=True)
    for e in os.listdir(GAME):
        if e not in ("EDT", "DAT") and not os.path.lexists(os.path.join(out, e)):
            os.symlink(os.path.join(GAME, e), os.path.join(out, e))
    for sub in ("EDT", "DAT"):
        os.makedirs(os.path.join(out, sub), exist_ok=True)
        for e in os.listdir(os.path.join(GAME, sub)):
            if not os.path.lexists(os.path.join(out, sub, e)):
                os.symlink(os.path.join(GAME, sub, e), os.path.join(out, sub, e))

    def put(rel, data):
        p = os.path.join(out, rel)
        if os.path.lexists(p):
            os.remove(p)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        open(p, "wb").write(data)

    # 1. profile
    ja = bytearray(rd(GAME, "EDT/NEWPROF.EDT"))
    dg = rd(DG_HD, "EDT/PROF.EDT")
    d = dg[12 + 144 * dg_id:12 + 144 * (dg_id + 1)]
    r = bytearray(ja[90 * slot:90 * (slot + 1)])
    r[0x00:0x0A] = d[0x18:0x22]
    r[0x0A:0x28] = d[0x22:0x40]
    struct.pack_into("<H", r, 0x28, min(struct.unpack_from("<I", d, 0x14)[0], 0xFFFF))
    for jo, do in PROF_MAP.items():
        r[jo] = d[do]
    for jo in (0x3A, 0x3C):        # hate targets: a DG-only merc (or 100) is not in JA1
        if r[jo] in NEW_DG or r[jo] >= 60:
            r[jo] = 99
    if r[0x2F] > 8 or r[0x2F] == 7:  # DG traits 9/10 have no JA1 rule; 7 = JA1 native (no pay)
        r[0x2F] = 0
    ja[90 * slot:90 * (slot + 1)] = r
    put("EDT/NEWPROF.EDT", bytes(ja))
    print("profile", slot, "<-", d[0x18:0x22].split(b"\0")[0].decode(), "salary", struct.unpack_from("<H", r, 0x28)[0],
          "trait", r[0x2F], "hates", r[0x3A])

    # 2. text + voices
    for cat, (jf, js, df, ds, mp, jdir, ddir) in CATS.items():
        t = bytearray(rd(GAME, "EDT", jf))
        dt = rd(DG_HD, "EDT", df)
        for q in range(js):            # clear the old merc's lines: a slot with no DG line has no text
            t[200 * (js * slot + q):200 * (js * slot + q + 1)] = bytes(200)
        for jq, dq in mp.items():
            t[200 * (js * slot + jq):200 * (js * slot + jq + 1)] = dt[200 * (ds * dg_id + dq):200 * (ds * dg_id + dq + 1)]
        put(f"EDT/{jf}", bytes(t))
        dname = f"{dg_id}_B" if cat == "DAY" else str(dg_id)
        items, name16 = arc_read(os.path.join(DG_CD, ddir, dname))
        byname = {n.upper(): b for n, b in items}
        new = []
        for jq, dq in sorted(mp.items()):
            for suf in ("", "A", "B"):
                k = f"{dg_id}{cat}{dq}{suf}.8"
                if k in byname:
                    new.append((f"{slot}{cat}{jq}{suf}.8", byname[k]))
        put(f"{jdir}/{slot}", arc_write(str(slot).encode(), new))
        print(cat, "text", len(mp), "voice members", len(new))

    # 3. bio (320-byte records)
    b = bytearray(rd(GAME, "EDT/BIOQUOTE.EDT"))
    b[320 * slot:320 * (slot + 1)] = rd(DG_HD, "EDT/BIO.EDT")[320 * dg_id:320 * (dg_id + 1)]
    put("EDT/BIOQUOTE.EDT", bytes(b))

    # 4. faces: the big face sheet member and the small FACES.PCX cell
    items, name16 = arc_read(os.path.join(GAME, "DAT/MAIN.DAT"))
    ditems = dict(arc_read(os.path.join(DG_CD, "DAT/MAIN.DAT"))[0])
    w, h, dpx, _ = pcx_decode(ditems["FACES.PCX"])
    new = []
    for n, data in items:
        if n == str(slot):
            data = ditems[str(dg_id)]
        elif n == "FACES.PCX":
            jw, jh, px, pal = pcx_decode(data)
            sx, sy = 28 * (dg_id % 11), 29 * (dg_id // 11)
            tx, ty = 28 * (slot % 11), 29 * (slot // 11)
            for rr in range(29):
                px[(ty + rr) * jw + tx:(ty + rr) * jw + tx + 28] = dpx[(sy + rr) * w + sx:(sy + rr) * w + sx + 28]
            data = pcx_encode(jw, jh, px, pal, data)
            assert pcx_decode(data)[2] == px
        new.append((n, data))
    put("DAT/MAIN.DAT", arc_write(name16.split(b"\0")[0], new, cap=160))
    print("faces: MAIN.DAT member", slot, "+ FACES.PCX cell", slot)


if __name__ == "__main__":
    main()
