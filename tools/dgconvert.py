#!/usr/bin/env python3
"""#43 mod `dg_mercs`, slice 2: a game folder with 9 Deadly Games mercs as profiles 67, 69..76 (68 stays empty:
Hamous stays the JA1 guide 61, Insert #13986), made only from the
player's own DG install (no DG file goes into git; plan #43 c13867, traps and gear table c13865).

Players: scripts/dgconvert.sh / dgconvert.bat (README "Deadly Games mods") run
       python3 dgconvert.py --install [--ja DIR] [--dg DIR] [--base DIR]   convert into the JA1 game folder
       python3 dgconvert.py --remove  [--ja DIR] [--base DIR]              put the original files back
  Needs only Python 3 (no .venv): the CD images are read by tools/isofs.py. Folders: --ja / --dg, else searched in
  BASE/game, BASE (2 levels down) and the GOG install folders. Replaced originals go to <JA1>/DGMOD-BACKUP/.
  The package copies dgconvert.py, dgswap.py, datarc.py, common.py, le.py, isofs.py into a dgconvert/ folder.

usage: ./t dgconvert OUT [--game DIR] [--dg DIR]     OUT = a new folder: symlinks to the game folder + the files below
       ./t dgconvert --check                          build into build/dgconvert_check and assert every rule below

Files it writes (ids 0..66 keep their bytes; the port reads the game folder first, OpenCDFile 0x38304 order):
  EDT/NEWPROF.EDT   64 JA1 records, 3 zero records (64..66), then 67..76 (90 B each)
  EDT/AIMQUOTE.EDT, DAYQUOTE.EDT, PSTQUOTE.EDT, BIOQUOTE.EDT   zero records up to 66, then 67..76 (DG text by meaning)
  AIM/<id>, DAY/<id>, PST/<id>   voice archives with the mapped DG quotes; SNDS/<id> the DG barks (ATT/OK/HIT/DIE ...)
  DAT/MAIN.DAT      + members "67".."76" (DG big faces "60".."69"); FACES.PCX 203 rows with DG cells 60..69 at 67..76
  DAT/MF2.DAT       + MORF67..76.PCC (DG MORF60..69.PCC, the death morphs)
  DAT/DGEYES.DAT    10 eye rows of faces 67..76 (panel.rs PanelData::eye_row), derived by EYE RULE below
  DAT/DGGUNS.DAT    the Uzi (Insert #16242 part 3, mod `burst`): UZI.PIC (42 x 16), UZI.SPR (ground sprite), UZI.8 (shot),
                    SNAKE.PIC (the long revolver, 42 x 16), UZIMOD.PIC (the Modified Uzi, 42 x 16)
  DAT/DGMICK.DAT    the gun dealer Micky (Insert #16340 part 4, mod `micky`): MICK.PCC, MICKBOX.PCC, 96 (face strip),
                    MICKY.EDT (211 lines of 200 B), MIC<n>.8 (the voices of MICK_LINES), each byte as in Deadly Games
  DAT/DGGREED.DAT   10 greed bytes of 67..76 (g_greed 0x955ED holds 64; PayMercs? 0x44740 reads it per profile:
                    a merc whose carried cash is >= greed x salary runs off in the morning; past the table the
                    port reads 0 = he always runs): the greed of the template merc (nearest salary, see below)

Profile record (types.toml struct.profile): names, salary (DG u32 +0x14, clamped to 0xFFFF), the stat bytes of
dgswap.PROF_MAP (found by value match over the 60 shared mercs). Hate targets remap DG 60..69 -> 67..76 (DG 0..59
stay; any other value = 99 none). Trait (+0x2F) 9/10 (no JA1 rule) and 7 (native, no pay) -> 0. A byte that all 60
JA1 records share takes that value. The 10 raise / hire bytes with no DG source (+0x30..+0x35, +0x38, +0x39, +0x46,
+0x47; strategic.md "raise") come from the JA1 merc with the nearest salary (lowest id on a tie): a mod choice.
Kit +0x50..+0x59 = DG gear set 1 (DG record +0x60, places 0..9; places 10, 11 are empty) with hand places 0 and 1
swapped, DG items mapped to JA1 items by name (DG.EXE names 17 B x 126 at 0x10BD27, JA.EXE g_itemNames 15 B at
0x96AEF), plus the 2 swaps of c13865: Letter Opener -> Knife, Leather Vest -> Shielded Vest.

EYE RULE: a face cell is 28 x 29: rows 0..24 the face, rows 25..26 eye strip 0, rows 27..28 eye strip 1. The eye row =
the face row y (0..23) where rows y, y + 1 hold the most pixels equal to both strips. On the JA1 sheet it gives the
JAGGED.DAT byte for 59 of the 60 mercs; face 6 is the one other (rule 10, file 11: strip 0 equals face row 10
exactly, so the file row is one low; the original draws it there, the mod does not touch face 6).
"""
import contextlib
import functools
import re
import os
import shutil
import struct
import sys
import time

RE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(RE, "tools"))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))   # the package's dgconvert/ folder (PKG_FILES)
PKG_FILES = ("dgconvert.py", "dgswap.py", "datarc.py", "common.py", "le.py", "isofs.py")   # scripts/package.sh
import le  # noqa: E402
from dgswap import AIM_MAP, DAY_MAP, PST_MAP, PROF_MAP, arc_read, arc_write, pcx_decode, pcx_encode  # noqa: E402

GAME = os.path.join(RE, "build", "game113b")
DG = os.path.join(RE, "third_party", "deadly_games")
DG_IDS = range(60, 70)
SHIFT = 7                                    # DG 60..69 -> profile 67..76
NEW = [d + SHIFT for d in DG_IDS]
# the maintainer ruling (Insert #13986): DG Hamous (DG 61 -> 68) is not converted; Hamous stays the JA1 guide 61. Id 68 keeps its
# place (the other ids, DGGREED.DAT, DGEYES.DAT and the .DGM side file keep theirs) as a zero record like 64..66:
# no profile, text, voices, barks, faces or death morph.
DG_SKIP = 61
EMPTY = DG_SKIP + SHIFT
DG_IN = [d for d in DG_IDS if d != DG_SKIP]
MERCS = [d + SHIFT for d in DG_IN]           # the 9 mod mercs
# mod `dg_faces` (#43 c13935, Insert #13990): DG painted 8 JA1 mercs again (older: stubble, goatee, beard, grey
# moustache). Big portrait strips (148 x 69) of 7 of them; small FACES.PCX cells of all 8 (57 changes only there).
# Each id takes its big strip and its small cell as one set. DG MF1/MF2 morphs of 0..59 equal JA1's (checked 2026-11-26),
# and the eye rule gives the JAGGED.DAT row on all 8 DG cells, so no eye table.
FACE_BIG = (1, 33, 37, 39, 45, 47, 58)
FACE_SMALL = (1, 33, 37, 39, 45, 47, 57, 58)
FACE_ROWS = 203                              # cells of row 6 end at 6 * 29 + 29
SWAPS = {"Letter Opener": "Knife", "Leather Vest": "Shielded Vest"}
NO_SOURCE = (0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x38, 0x39, 0x46, 0x47)
CATS = (("AIM", "AIMQUOTE.EDT", 14, "AIM.EDT", 33, AIM_MAP, "{}"),
        ("DAY", "DAYQUOTE.EDT", 33, "DAY.EDT", 44, DAY_MAP, "{}_B"),
        ("PST", "PSTQUOTE.EDT", 15, "POST.EDT", 15, PST_MAP, "{}"))
# c13865 gear table (the check's expectation; the converter derives the kit from the DG files)
KITS = {"Malice": ["Knife", ".38 Revolver", "Radio", "2-Pocket Vest"],
        "Mouse": ["Camouflage Kit", ".38 Revolver", "Radio", "2-Pocket Vest"],
        "Postie": ["Knife", ".38 Revolver", "Radio", "2-Pocket Vest"],
        "Nails": [".12g Shotgun", "Helmet", "Sun Goggles", "Radio", "Shielded Vest", "3-Pocket Vest", ".12g Ammo(6)"],
        "Scope": ["Sniper Scope", ".12g Rifle", "Radio", "Kevlar Vest", "3-Pocket Vest", ".12g Ammo(6)", ".12g Ammo(6)"],
        "Leon": ["Colt .45", ".12g Shotgun", "Radio", "Kevlar Vest", "3-Pocket Vest", ".12g Ammo(6)", ".45 Ammo(6)"],
        "Dyno": ["Metal Detector", ".38 Revolver", "Radio", "2-Pocket Vest"],
        "Buzz": ["Colt .45", "Helmet", "Radio", "3-Pocket Vest", ".45 Ammo(6)", ".45 Ammo(6)"],
        "Spam": ["Tool Kit", ".12g Rifle", "Radio", "Kevlar Vest", "3-Pocket Vest", ".12g Ammo(6)", ".12g Ammo(6)"]}
# c13865 trap 6: A.I.M. answers with no DG line still need text, so the player sees why a merc says no. The slot
# meanings follow strategic.md "A.I.M. interview" (quote r - 1 for refusal reason r; 9 = fired; 13 = debt paid);
# neutral lines, no voice (the face talks 80 ms per text byte); MEMBER = the nickname the original puts in.
AIM_TEXT = {1: "Too many of your people come home in a box. No thanks!",
            2: "You go through mercs too fast. I want steady work.",
            3: "Things are going badly for you. Call me when you start winning.",
            7: "Somebody on your team and I don't get along. Not while he's with you!",
            4: "I checked your line of credit. Nobody would vouch for you. No deal!",
            5: "MEMBER is calling you the terminator! You want me, you pay me double!",
            6: "Not you! Poor MEMBER! I don't want to end up like that.",
            9: "Fine. Just don't ever call me again!",
            11: "You still owe me! Pay three times what you owe and we'll call it even.",
            12: "Go back there and look for MEMBER? No, thank you!",
            13: "I said we'd call it even. I never said I'd work for you!"}
# DAY / PST slots with no DG line (#43; JA1 mercs have a line in each reachable slot): a neutral line with the slot's
# meaning (the Needle line of the slot, `./t speech text DAY|PST`), no voice, so the balloon or box waits 80 ms per
# text byte (balloon.rs) instead of closing at once on an empty text. PST 7..11 are the informer lines (personality 1:
# Leon 73, Buzz 75); MEMBER = the nickname the original puts in.
DAY_TEXT = {11: "No... We came too late. Brenda is dead!",
            12: "This is bad!",
            17: "Nobody gets left behind. We take the wounded with us!",
            18: "Jack wants this piece. I'll hold on to it.",
            20: "It's Brenda... She's dead. They left her body here.",
            21: "This could be Brenda's.",
            24: "Brenda! She's alive!",
            25: "We have to get her back to the compound now.",
            26: "I'll carry her. She needs a doctor.",
            27: "I have the Fallow sapling!",
            28: "Time to go!",
            31: "This has to go back to the compound fast."}
PST_TEXT = {0: "That's not what you owe me! Don't think I didn't notice.",
            1: "Too many of us die here. I'm going home while I still can!",
            2: "You change the team every day. I want no part of it. I'm leaving!",
            3: "Another bad day? That's enough for me. I quit!",
            4: "You don't pay the people you owe. I'm leaving before you stiff me too!",
            5: "After what you did to MEMBER, I'm out of here!",
            6: "There is somebody here I can't work with. Get rid of him by morning, or I go!",
            7: "Keep this between us, okay?",
            8: "MEMBER wants to leave. Too many mercs are dying.",
            9: "MEMBER wants to quit. You keep changing the team.",
            10: "MEMBER might go. Says you're losing this war!",
            11: "MEMBER says your plans are bad and too many mercs don't get paid.",
            12: "I'll take the money, thanks. I'm going home.",
            13: "Okay. I'll take it.",
            14: "No way! Not for that money."}
# DG keeps unwritten lines as "Member <id> Bug <n>" placeholders (AIM 1/2/3/7, DAY 12, PST 1/2/3/6 of some mercs):
# such a record counts as empty (it gets the AIM_TEXT / DAY_TEXT / PST_TEXT line of its slot).
PLACEHOLDER = re.compile(rb"^Member \d+ Bug ")
DG_EYES = [9, 0, 11, 9, 10, 9, 10, 9, 8, 10]    # EYE RULE on the GOG DG sheet (2026-11-25; second best <= 28 of 112); 68 empty


# dg_voices combat voices: the members the port's tactical bank (ATT..DIE) and cry sample (BAD..HMM) read, in the
# order of dgvoice.rs SNDS (the pick key).
SNDS_ALT = ("ATT.8", "OK.8", "HIT.8", "DIE.8", "BAD.VOC", "GOOD.VOC", "EMPTY.VOC", "NOTHING.VOC", "HMM.VOC")
LINES = (40, 28, 18)                            # mod dg_lines (#137): DG DAY kill, bleeding, near miss (dgconvert.rs LINES)
PERK_LARRY, PERK_DG_Q, PERK_JA_Q = 12, 31, 29   # #76 merc_perks Lab Rat bonus line (dgconvert.rs PERK_LARRY)


def alt_norm(raw):
    """The letters of an EDT record (+1 encoded), lower case: two lines with the same words compare equal."""
    return re.sub(rb"[^a-z]", b"", bytes(c if c == 0x20 else (c - 1) & 0xFF for c in raw).lower())


def edt_encode(text):
    """EDT text record bytes (speech.py decode): each byte + 1 but the space."""
    return bytes(c if c == 0x20 else c + 1 for c in text.encode("latin-1"))


def rd(*p):
    with open(os.path.join(*p), "rb") as f:
        return f.read()


class Source:
    """A game as the port reads it: files of a folder first, then the files of its CD image (ISO 9660, tools/isofs.py),
    so a player's GOG install works without an unpacked CD. cased() returns a path: a CD file is copied once into a
    temporary folder."""
    def __init__(self, folder=None, iso=None):
        self.folder, self.iso_path, self.iso, self.tmp = folder, iso, None, None

    def path(self, rel):
        if self.folder:
            try:
                return cased(self.folder, rel)
            except FileNotFoundError:
                pass
        if self.iso_path is None:
            raise FileNotFoundError(rel)
        if self.iso is None:
            import atexit
            import tempfile
            from isofs import Iso
            self.iso, self.tmp = Iso(self.iso_path), tempfile.mkdtemp(prefix="dgconvert-")
            atexit.register(shutil.rmtree, self.tmp, True)
        dst = os.path.join(self.tmp, *rel.upper().split("/"))
        if not os.path.exists(dst):
            data = self.iso.read(rel)               # FileNotFoundError when the CD has no such file
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            with open(dst, "wb") as f:
                f.write(data)
        return dst


def cased(base, rel):
    """rel under base, any letter case per part (the CD unpack and the GOG folder differ)."""
    if isinstance(base, Source):
        return base.path(rel)
    p = base
    for part in rel.split("/"):
        hit = [e for e in os.listdir(p) if e.upper() == part.upper()] if os.path.isdir(p) else []
        if not hit:
            raise FileNotFoundError(os.path.join(base, rel))
        p = os.path.join(p, hit[0])
    return p


def bank_entry(b, n):
    """Entry n of an offset bank (INV.DAT, SINV.DAT): count, offsets from the end of the table, data."""
    count = struct.unpack_from("<I", b)[0]
    off = list(struct.unpack_from(f"<{count}I", b, 4)) + [len(b) - 4 - 4 * count]
    return b[4 + 4 * count:][off[n]:off[n + 1]]


def names(path, at, size, n):
    img = le.LEImage(path)
    return [img.read(at + size * i, size).split(b"\0")[0].decode("latin-1").strip() for i in range(n)]


def guns_file(dg_cd):
    """DAT/DGGUNS.DAT from the files of the Deadly Games CD: the Uzi's picture, ground sprite and shot sound,
    the picture of the long revolver (item 9; port/ja1front/src/gunart.rs makes the Python from it)."""
    shot = {n.upper(): b for n, b in arc_read(cased(dg_cd, "FX/OVER"))[0]}["UZI.8"]
    return arc_write(b"dgguns", [
        ("UZI.PIC", bank_entry(rd(cased(dg_cd, "DAT/INV.DAT")), UZI_PIC)),
        ("UZI.SPR", bank_entry(rd(cased(dg_cd, "DAT/SINV.DAT")), UZI_PIC)), ("UZI.8", shot),
        ("SNAKE.PIC", bank_entry(rd(cased(dg_cd, "DAT/INV.DAT")), SNAKE_PIC)),
        ("UZIMOD.PIC", bank_entry(rd(cased(dg_cd, "DAT/INV.DAT")), UZIMOD_PIC))], cap=5)


def mick_file(dg_cd):
    """DAT/DGMICK.DAT from the files of the Deadly Games CD: Micky's pictures, all his text, the voices of MICK_LINES."""
    main = dict(arc_read(cased(dg_cd, "DAT/MAIN.DAT"))[0])
    voice = {n.upper(): b for a in MICK_VOICES for n, b in arc_read(cased(dg_cd, a))[0]}
    items = [(m, main[m]) for m, _, _ in MICK_PICS] + [("MICKY.EDT", rd(cased(dg_cd, "EDT/MICKY.EDT")))]
    items += [(f"MIC{n}.8", voice[f"MIC{n}.8"]) for n in sorted(sum(MICK_LINES.values(), ()))]
    return arc_write(b"dgmick", items, cap=len(items) + 2)   # one empty entry: the readers take members + 1 entries


def eye_row(px, w, n):
    """EYE RULE for face cell n of a sheet: (row, score of the best row, score of the second best row)."""
    cx, cy = 28 * (n % 11), 29 * (n // 11)
    g = lambda r: px[(cy + r) * w + cx:(cy + r) * w + cx + 28]  # noqa: E731
    sc = sorted(((sum(a == b for st in (25, 27) for k in (0, 1) for a, b in zip(g(y + k), g(st + k))), -y)
                 for y in range(24)), reverse=True)
    return -sc[0][1], sc[0][0], sc[1][0]


class Conv:
    def __init__(self, game=GAME, dg=DG):
        if os.path.isdir(os.path.join(dg, "rom")) and os.path.isdir(os.path.join(dg, "cd")):
            self.dg_hd, self.dg_cd = os.path.join(dg, "rom"), os.path.join(dg, "cd")   # third_party/deadly_games
        else:                                       # a GOG install: DG.EXE + EDT/ in the folder, the rest on jadg.gog
            self.dg_hd, self.dg_cd = dg, Source(None, find_file(dg, "jadg.gog"))
        self.game = game
        self.prof = rd(cased(self.dg_hd, "EDT/PROF.EDT"))
        self.ja_prof = rd(cased(game, "EDT/NEWPROF.EDT"))
        dn = names(cased(self.dg_hd, "DG.EXE"), 0x10BD27, 17, 126)
        jn = names(cased(game, "JA.EXE"), 0x96AEF, 15, 80)
        self.ja_items = jn
        self.ja_greed = le.LEImage(cased(game, "JA.EXE")).read(0x955ED, 64)
        self.item = {i: jn.index(SWAPS.get(n, n)) for i, n in enumerate(dn) if SWAPS.get(n, n) in jn}
        self.item[0] = 0
        self.dg_item_names = dn

    def alternates(self):
        """#43 `dg_voices` (c13866 row 1): the DG lines of the 60 JA1 mercs for slots JA1 also plays (the slot maps of
        dgswap), where DG has other text and a voice. DGALT/<JA1 quote file> = the JA1 layout (60 mercs), the DG record
        where an alternate exists, zero bytes elsewhere; DGALT/<CAT>/<n> = its voices under the JA1 member names
        (`<n><CAT><q>.8`, or the A / B halves). The port picks the JA1 or the DG line (text and voice together)."""
        files, self.alt_count = {}, {}
        for cat, jf, js, df, ds, mp, dname in CATS:
            t = rd(cased(self.game, f"EDT/{jf}"))
            dt = rd(cased(self.dg_hd, f"EDT/{df}"))
            out = bytearray(200 * js * 60)
            n_alt = 0
            for n in range(60):
                try:
                    items = dict((m.upper(), b) for m, b in arc_read(cased(self.dg_cd, f"{cat}/{dname.format(n)}"))[0])
                except (FileNotFoundError, OSError):
                    continue
                new = []
                for jq, dq in sorted(mp.items()):
                    dgr = dt[200 * (ds * n + dq):200 * (ds * n + dq + 1)]
                    raw = dgr.split(b"\0")[0]
                    if not raw or PLACEHOLDER.match(bytes(c if c == 0x20 else (c - 1) & 0xFF for c in raw)):
                        continue
                    ja = t[200 * (js * n + jq):200 * (js * n + jq + 1)].split(b"\0")[0]
                    if not ja or PLACEHOLDER.match(bytes(c if c == 0x20 else (c - 1) & 0xFF for c in ja)):
                        continue                    # JA1 has no line here: not an alternate
                    if alt_norm(raw) == alt_norm(ja):
                        continue                    # the same words (DG only fixed a dash or a quote mark)
                    parts = [(suf, items[f"{n}{cat}{dq}{suf}.8"]) for suf in ("", "A", "B") if f"{n}{cat}{dq}{suf}.8" in items]
                    if not parts:
                        continue
                    if parts[0][0] == "":
                        parts = parts[:1]
                    out[200 * (js * n + jq):200 * (js * n + jq) + len(raw)] = raw
                    new += [(f"{n}{cat}{jq}{suf}.8", b) for suf, b in parts]
                    n_alt += 1
                if new:
                    files[f"DGALT/{cat}/{n}"] = arc_write(str(n).encode(), new)
            files[f"DGALT/{jf}"] = bytes(out)
            self.alt_count[cat] = n_alt
        # Combat voices (c13866 row 3): DGALT/SNDS/<n> = the DG barks (ATT/OK/HIT/DIE .8, BAD/GOOD/EMPTY/NOTHING/HMM .VOC)
        # whose bytes differ from the JA1 member of the same name. DG-only members (HUH, NOROOM) stay out.
        n_alt = 0
        for n in range(60):
            try:
                dg = arc_read(cased(self.dg_cd, f"SNDS/{n}"))[0]
                ja = dict((m.upper(), b) for m, b in arc_read(cased(self.game, f"SNDS/{n}"))[0])
            except (FileNotFoundError, OSError):
                continue
            new = [(m, b) for m, b in dg if m.upper() in SNDS_ALT and m.upper() in ja and ja[m.upper()] != b]
            if new:
                files[f"DGALT/SNDS/{n}"] = arc_write(str(n).encode(), new)
                n_alt += len(new)
        self.alt_count["SNDS"] = n_alt
        # #76 merc_perks Lab Rat (c14288): Larry's bonus-dose line = DG DAY 31 "Everything's A - O.K., man!". DGALT slot 29
        # is the dg_voices map (JA1 29 <- DG 20), so the line has its own files: DGALT/PERKS.EDT = the one 200-byte record,
        # DGALT/PERKS/12 = its voice as member 12DAY29.8 (the port serves both for Larry's DAY 29 with merc_perks on).
        dt = rd(cased(self.dg_hd, "EDT/DAY.EDT"))
        raw = dt[200 * (44 * PERK_LARRY + PERK_DG_Q):200 * (44 * PERK_LARRY + PERK_DG_Q + 1)].split(b"\0")[0]
        try:
            items = dict((m.upper(), b) for m, b in arc_read(cased(self.dg_cd, f"DAY/{PERK_LARRY}_B"))[0])
        except (FileNotFoundError, OSError):
            items = {}
        voice = items.get(f"{PERK_LARRY}DAY{PERK_DG_Q}.8")
        if raw and voice:
            files["DGALT/PERKS.EDT"] = raw + bytes(200 - len(raw))
            files[f"DGALT/PERKS/{PERK_LARRY}"] = arc_write(str(PERK_LARRY).encode(), [(f"{PERK_LARRY}DAY{PERK_JA_Q}.8", voice)])
        # mod dg_lines (#137): three lines with no JA1 slot, of the 60 and of the 9 mercs. DGALT/LINES.EDT = 77 x 3 records
        # in the order of LINES, DGALT/LINES/<n> = the voices as members <n>DAY<DG line>.8.
        out = bytearray(200 * len(LINES) * (DG_IDS[-1] + 1 + SHIFT))
        for d in [*range(60), *DG_IN]:
            n = d if d < 60 else d + SHIFT
            try:
                items = dict((m.upper(), b) for m, b in arc_read(cased(self.dg_cd, f"DAY/{d}_B"))[0])
            except (FileNotFoundError, OSError):
                continue
            new = []
            for k, q in enumerate(LINES):
                raw = dt[200 * (44 * d + q):200 * (44 * d + q + 1)].split(b"\0")[0]
                v = items.get(f"{d}DAY{q}.8")
                if not raw or v is None or PLACEHOLDER.match(bytes(c if c == 0x20 else (c - 1) & 0xFF for c in raw)):
                    continue
                at = 200 * (len(LINES) * n + k)
                out[at:at + len(raw)] = raw
                new.append((f"{n}DAY{q}.8", v))
            if new:
                files[f"DGALT/LINES/{n}"] = arc_write(str(n).encode(), new)
        files["DGALT/LINES.EDT"] = bytes(out)
        return files

    def dgrec(self, d):
        return self.prof[12 + 144 * d:12 + 144 * (d + 1)]

    def profile(self, d):
        src, ja = self.dgrec(d), self.ja_prof
        r = bytearray(90)
        r[0x00:0x0A] = src[0x18:0x22]
        r[0x0A:0x28] = src[0x22:0x40]
        sal = min(struct.unpack_from("<I", src, 0x14)[0], 0xFFFF)
        struct.pack_into("<H", r, 0x28, sal)
        for jo, do in PROF_MAP.items():
            r[jo] = src[do]
        for jo in (0x3A, 0x3C):
            v = r[jo]
            r[jo] = v + SHIFT if v in DG_IN else (v if v < 60 else 99)
        if r[0x2F] > 8 or r[0x2F] == 7:
            r[0x2F] = 0
        sals = [struct.unpack_from("<H", ja, 90 * i + 0x28)[0] for i in range(60)]
        tmpl = min(range(60), key=lambda i: (abs(sals[i] - sal), i))
        filled = set(range(0x2A)) | set(PROF_MAP) | set(range(0x50, 0x5A))
        for o in range(0x2A, 0x50):
            if o in filled:
                continue
            vals = {ja[90 * i + o] for i in range(60)}
            if len(vals) == 1:
                r[o] = vals.pop()
            else:
                assert o in NO_SOURCE, hex(o)
                r[o] = ja[90 * tmpl + o]
        kit = list(src[0x60:0x6C])
        if kit[10] or kit[11]:
            raise ValueError(f"DG merc {d}: gear set 1 places 10/11 not empty")
        kit = kit[:10]
        kit[0], kit[1] = kit[1], kit[0]
        for k, v in enumerate(kit):
            if v not in self.item:
                raise ValueError(f"DG merc {d}: item {self.dg_item_names[v]!r} has no JA1 item")
            r[0x50 + k] = self.item[v]
        return bytes(r), tmpl

    def build(self, out):
        files = {}
        # 1. profiles
        ja = self.ja_prof
        assert len(ja) % 90 == 0 and len(ja) // 90 <= 67
        prof = bytearray(ja) + bytes(90 * 67 - len(ja))
        self.templates = {}
        for d in DG_IDS:
            if d == DG_SKIP:
                prof += bytes(90)
                continue
            r, self.templates[d + SHIFT] = self.profile(d)
            prof += r
        files["EDT/NEWPROF.EDT"] = bytes(prof)
        files["DAT/DGGREED.DAT"] = bytes(self.ja_greed[self.templates[n]] if n in self.templates else 0 for n in NEW)
        # 2. text + voices
        for cat, jf, js, df, ds, mp, dname in CATS:
            t = bytearray(rd(cased(self.game, f"EDT/{jf}")))
            rec = 200 * js
            assert len(t) % rec == 0 and len(t) // rec <= 67, jf
            t += bytes(rec * 67 - len(t))
            dt = rd(cased(self.dg_hd, f"EDT/{df}"))
            for d in DG_IDS:
                blk = bytearray(rec)
                if d == DG_SKIP:
                    t += blk
                    continue
                for jq, dq in mp.items():
                    blk[200 * jq:200 * (jq + 1)] = dt[200 * (ds * d + dq):200 * (ds * d + dq + 1)]
                for jq in range(js):
                    raw = blk[200 * jq:200 * (jq + 1)].split(b"\0")[0]
                    if PLACEHOLDER.match(bytes(c if c == 0x20 else (c - 1) & 0xFF for c in raw)):
                        blk[200 * jq:200 * (jq + 1)] = bytes(200)
                for jq, text in {"AIM": AIM_TEXT, "DAY": DAY_TEXT, "PST": PST_TEXT}[cat].items():
                    if not any(blk[200 * jq:200 * (jq + 1)]):
                        blk[200 * jq:200 * jq + len(text) + 3] = edt_encode(f'"{text}" ')
                t += blk
                items = dict((n.upper(), b) for n, b in arc_read(cased(self.dg_cd, f"{cat}/{dname.format(d)}"))[0])
                new = []
                for jq, dq in sorted(mp.items()):
                    for suf in ("", "A", "B"):
                        k = f"{d}{cat}{dq}{suf}.8"
                        if k in items:
                            new.append((f"{d + SHIFT}{cat}{jq}{suf}.8", items[k]))
                files[f"{cat}/{d + SHIFT}"] = arc_write(str(d + SHIFT).encode(), new)
            files[f"EDT/{jf}"] = bytes(t)
        files.update(self.alternates())
        b = bytearray(rd(cased(self.game, "EDT/BIOQUOTE.EDT")))
        assert len(b) % 320 == 0 and len(b) // 320 <= 67
        b += bytes(320 * 67 - len(b))
        bio = rd(cased(self.dg_hd, "EDT/BIO.EDT"))
        for d in DG_IDS:
            b += bytes(320) if d == DG_SKIP else bio[320 * d:320 * (d + 1)]
        files["EDT/BIOQUOTE.EDT"] = bytes(b)
        # 3. barks
        for d in DG_IN:
            items = arc_read(cased(self.dg_cd, f"SNDS/{d}"))[0]
            files[f"SNDS/{d + SHIFT}"] = arc_write(str(d + SHIFT).encode(), items)
        # 4. faces, death morphs, eye rows
        main_p = cased(self.game, "DAT/MAIN.DAT")
        items, name16 = arc_read(main_p)
        cap = struct.unpack_from("<I", rd(main_p), 16)[0]
        dmain = dict(arc_read(cased(self.dg_cd, "DAT/MAIN.DAT"))[0])
        dw, dh, dpx, _ = pcx_decode(dmain["FACES.PCX"])
        new = []
        for n, data in items:
            if n == "FACES.PCX":
                w, h, px, pal = pcx_decode(data)
                assert w == 320 and h <= FACE_ROWS
                px = bytearray(px) + bytes(w * (FACE_ROWS - h))
                for d in DG_IN:
                    sx, sy = 28 * (d % 11), 29 * (d // 11)
                    tx, ty = 28 * ((d + SHIFT) % 11), 29 * ((d + SHIFT) // 11)
                    for rr in range(29):
                        px[(ty + rr) * w + tx:(ty + rr) * w + tx + 28] = dpx[(sy + rr) * dw + sx:(sy + rr) * dw + sx + 28]
                data = pcx_encode(w, FACE_ROWS, bytes(px), pal, data)
                assert pcx_decode(data)[2] == px
                self.sheet = bytes(px)
            new.append((n, data))
        new += [(str(d + SHIFT), dmain[str(d)]) for d in DG_IN]
        files["DAT/MAIN.DAT"] = arc_write(name16.split(b"\0")[0], new, cap=cap)
        # dg_faces: DAT/DGFACES.DAT = this MAIN.DAT with the 8 DG faces (the port reads it instead of MAIN.DAT only with
        # the mod on, config::faces_main; off keeps DAT/MAIN.DAT)
        faces = []
        for n, data in new:
            if n == "FACES.PCX":
                w, h, px, pal = pcx_decode(data)
                px = bytearray(px)
                for d in FACE_SMALL:
                    sx, sy = 28 * (d % 11), 29 * (d // 11)
                    for rr in range(29):
                        px[(sy + rr) * w + sx:(sy + rr) * w + sx + 28] = dpx[(sy + rr) * dw + sx:(sy + rr) * dw + sx + 28]
                data = pcx_encode(w, h, bytes(px), pal, data)
                self.face_sheet = bytes(px)
            elif n in {str(d) for d in FACE_BIG}:
                data = dmain[n]
            faces.append((n, data))
        files["DAT/DGFACES.DAT"] = arc_write(name16.split(b"\0")[0], faces, cap=cap)
        mf_p = cased(self.game, "DAT/MF2.DAT")
        items, name16 = arc_read(mf_p)
        dmf = dict((n.upper(), b) for n, b in arc_read(cased(self.dg_cd, "DAT/MF2.DAT"))[0])
        items += [(f"MORF{d + SHIFT}.PCC", dmf[f"MORF{d}.PCC"]) for d in DG_IN]
        files["DAT/MF2.DAT"] = arc_write(name16.split(b"\0")[0], items, cap=struct.unpack_from("<I", rd(mf_p), 16)[0])
        self.eyes = [eye_row(self.sheet, 320, n) if n != EMPTY else (0,) for n in NEW]
        files["DAT/DGEYES.DAT"] = bytes(e[0] for e in self.eyes)
        files["DAT/DGGUNS.DAT"] = guns_file(self.dg_cd)
        files["DAT/DGMICK.DAT"] = mick_file(self.dg_cd)
        if out is None:                             # --install: the caller writes the files into the game folder
            self.files = files
            return files
        # 5. the folder
        os.makedirs(out, exist_ok=True)
        subs = {f.split("/")[0] for f in files}
        for e in os.listdir(self.game):
            if e.upper() not in subs and not os.path.lexists(os.path.join(out, e)):
                os.symlink(os.path.join(self.game, e), os.path.join(out, e))
        for sub in subs:
            src = [e for e in os.listdir(self.game) if e.upper() == sub]
            dst = os.path.join(out, src[0] if src else sub)
            if os.path.islink(dst):
                os.remove(dst)
            os.makedirs(dst, exist_ok=True)
            if src:
                for e in os.listdir(os.path.join(self.game, src[0])):
                    if not os.path.lexists(os.path.join(dst, e)):
                        os.symlink(os.path.join(self.game, src[0], e), os.path.join(dst, e))
        for rel, data in files.items():
            sub, name = rel.split("/", 1)
            dsub = [e for e in os.listdir(out) if e.upper() == sub][0]
            if "/" in name:                         # DGALT/<CAT>/<n>: a folder of the converter's own
                mid, name = name.rsplit("/", 1)
                dsub = os.path.join(dsub, mid)
                os.makedirs(os.path.join(out, dsub), exist_ok=True)
            for e in os.listdir(os.path.join(out, dsub)):
                if e.upper() == name.upper():
                    os.remove(os.path.join(out, dsub, e))
            with open(os.path.join(out, dsub, name), "wb") as f:
                f.write(data)
        self.files = files
        return files


# ---- player install (Insert #13992): python3 dgconvert.py --install / --remove, no RE tool needed -------------------
VERSION = 6                                 # port/ja1front/src/dgconvert.rs VERSION (FILES.TXT `version` row)
UZI, UZI_PIC = 11, 25                       # DG item id of the 9mm Uzi SMG, its picture in INV.DAT and SINV.DAT
UZIMOD_PIC = 26                             # DG picture of the Uzi with a piece at the muzzle (our Modified Uzi)
SNAKE_PIC = 23                              # DG picture of item 9, the long revolver (INV.DAT)
MICK_PICS = (("MICK.PCC", 216, 120), ("MICKBOX.PCC", 140, 81), ("96", 148, 69))   # his panel, box and face strip
MICK_VOICES = ("MIC/96A", "MIC/96B", "MIC/96C")   # whole lines (96M1, 96M2 = the numbers of his offers: not used)
MICK_LINES = {                              # line numbers of MICKY.EDT by moment (dgconvert.rs MICK_LINES)
    "first": (0, 1, 2, 3, 4),           # the first visit
    "again": (8, 9, 19, 20, 25),        # a later visit, the player bought before
    "looker": (5, 6, 21, 22),           # a later visit, the player did not buy
    "sell": (105, 106, 107, 108),       # the SELL side opens
    "bought": (152, 153, 155, 156),     # the player buys a thing
    "sold": (157, 158, 159, 160),       # the player sells a thing
    "refuse": (116, 173, 175),          # a thing that he does not take
    "leave": (74, 76, 77),              # the player leaves without a deal
    "bye": (162, 163, 164),             # the player leaves after a deal
}
LOCK = "DGMOD.LCK"                          # in the JA1 game folder: see locked()
BACKUP = "DGMOD-BACKUP"                     # in the JA1 game folder: the replaced originals + FILES.TXT
GOG_JA, GOG_DG = "Jagged Alliance", "Jagged Alliance - Deadly Games"   # GOG folder names (goggame-1207658689 / -90)


def find_file(folder, name):
    """Path of file `name` in folder, any letter case; None when absent."""
    try:
        return next((os.path.join(folder, e) for e in sorted(os.listdir(folder))
                     if e.lower() == name.lower() and os.path.isfile(os.path.join(folder, e))), None)
    except OSError:
        return None


def search_roots(base, gog_name):
    """(folder, depth) in search order: base/game and base (2 levels down, as the port's find_game), then the GOG
    install folders (Windows GOG installer and GOG Galaxy, ~/GOG Games, Heroic)."""
    roots = [(os.path.join(base, "game"), 2), (base, 2)]
    drive = os.environ.get("SystemDrive", "C:")
    roots.append((os.path.join(drive + os.sep, "GOG Games", gog_name), 0))
    for v in ("ProgramFiles(x86)", "ProgramFiles"):
        if os.environ.get(v):
            roots.append((os.path.join(os.environ[v], "GOG Galaxy", "Games", gog_name), 0))
    home = os.environ.get("HOME") or os.environ.get("USERPROFILE")
    if home:
        roots += [(os.path.join(home, "GOG Games", gog_name), 0), (os.path.join(home, "Games", "Heroic", gog_name), 0)]
    return roots


def scan(folder, depth, need):
    """folder or a subfolder down to depth levels (sorted by name) that holds every file of need."""
    if all(find_file(folder, n) for n in need):
        return folder
    if depth == 0 or not os.path.isdir(folder):
        return None
    for e in sorted(os.listdir(folder)):
        sub = os.path.join(folder, e)
        if os.path.isdir(sub) and e != BACKUP:
            hit = scan(sub, depth - 1, need)
            if hit:
                return hit
    return None


def find_install(base, gog_name, need, given):
    if given:
        hit = scan(given, 1, need)
        if not hit:
            sys.exit(f"dgconvert: no {' + '.join(need)} in {given}")
        return hit
    for folder, depth in search_roots(base, gog_name):
        hit = scan(folder, depth, need)
        if hit:
            return hit
    sys.exit(f"dgconvert: {gog_name} not found (looked for {' + '.join(need)}). Give the folder with "
             f"--{'dg' if 'DG.EXE' in need else 'ja'} DIR.\nSearched:\n  "
             + "\n  ".join(f for f, _ in search_roots(base, gog_name)))


@contextlib.contextmanager
def locked(ja, wait=60):
    """#147: one conversion or removal at a time per game folder: the same lock as dgconvert.rs `lock`. The empty file
    DGMOD.LCK stays; the lock ends with the process, so a stopped run blocks nobody."""
    with open(os.path.join(ja, LOCK), "ab") as f:
        end = time.monotonic() + wait
        while True:
            try:
                if os.name == "nt":
                    import msvcrt
                    f.seek(0)
                    msvcrt.locking(f.fileno(), msvcrt.LK_NBLCK, 1)
                else:
                    import fcntl
                    fcntl.flock(f, fcntl.LOCK_EX | fcntl.LOCK_NB)
                break
            except (BlockingIOError, PermissionError):
                if time.monotonic() >= end:
                    sys.exit("dgconvert: another setup converts the files now; close it and start again")
                time.sleep(0.05)
            except OSError:                     # a file system with no locks: go on without one
                break
        yield


def remove(ja):
    """Undo --install: delete the files it wrote, put the originals back, delete the folders it made."""
    bk = os.path.join(ja, BACKUP)
    lst = os.path.join(bk, "FILES.TXT")
    if not os.path.isfile(lst):
        print(f"dgconvert: nothing to remove in {ja} (no {BACKUP}/FILES.TXT)")
        return 0
    with open(lst, encoding="utf-8") as f:
        rows = [ln.rstrip("\n").split("\t") for ln in f if ln.strip()]
    # Insert #14698 C (as dgconvert.rs remove): every backup first; a missing or unreadable one changes nothing
    for kind, rel in rows:
        b = os.path.join(bk, *rel.split("/"))
        if kind == "old" and not (os.path.isfile(b) and os.access(b, os.R_OK)):
            print(f"dgconvert: the backup {BACKUP}/{rel} is missing or unreadable: nothing was removed, {BACKUP} is kept")
            return 1
    for kind, rel in rows:
        p = os.path.join(ja, *rel.split("/"))
        if kind == "new" and os.path.isfile(p):
            os.remove(p)
        if kind == "old":                       # copy to a temp name, then rename over the installed file
            t = p + ".dgtmp"
            shutil.copy2(os.path.join(bk, *rel.split("/")), t)
            os.replace(t, p)
    for kind, rel in sorted(rows, key=lambda r: -r[1].count("/")):
        p = os.path.join(ja, *rel.split("/"))
        if kind == "dir" and os.path.isdir(p) and not os.listdir(p):
            os.rmdir(p)
    shutil.rmtree(bk)
    print(f"dgconvert: removed the Deadly Games files from {ja}")
    return 0


def install(ja, dg):
    """Convert the player's DG install into the JA1 game folder ja. A replaced original goes to ja/DGMOD-BACKUP first;
    FILES.TXT there lists every file and folder written, for --remove."""
    if remove(ja):                              # a second run starts from the originals
        return 1
    try:
        return install_files(ja, dg)
    except Exception as e:                      # put the folder back as it was (dgconvert.rs install)
        try:
            bad = remove(ja)
        except Exception as e2:
            bad = repr(e2)
        print(f"dgconvert: install failed: {e!r}" + (f"; putting the folder back failed too: {bad}" if bad else ""))
        return 1


def install_files(ja, dg):
    print(f"dgconvert: Jagged Alliance  = {ja}")
    print(f"dgconvert: Deadly Games     = {dg}")
    c = Conv(Source(ja, find_file(ja, "ja1.gog")), dg)
    files = c.build(None)
    bk = os.path.join(ja, BACKUP)
    rows, logged = [("version", str(VERSION))], 0  # Insert #14014: dgconvert.rs VERSION; a `done` row ends a whole run
    os.makedirs(bk, exist_ok=True)
    for rel in sorted(files):
        p, parts = ja, rel.split("/")
        for part in parts[:-1]:                 # each folder in the letter case the game folder already uses
            hit = [e for e in os.listdir(p) if e.upper() == part.upper() and os.path.isdir(os.path.join(p, e))]
            if not hit:
                os.mkdir(os.path.join(p, part))
                rows.append(("dir", os.path.relpath(os.path.join(p, part), ja).replace(os.sep, "/")))
                hit = [part]
            p = os.path.join(p, hit[0])
        old = find_file(p, parts[-1])
        dst = old or os.path.join(p, parts[-1])
        r = os.path.relpath(dst, ja).replace(os.sep, "/")
        if old:
            b = os.path.join(bk, *r.split("/"))
            os.makedirs(os.path.dirname(b), exist_ok=True)
            shutil.copy2(old, b)
        rows.append(("old" if old else "new", r))
        with open(os.path.join(bk, "FILES.TXT"), "a", encoding="utf-8") as f:   # before the write: --remove
            f.write("".join(f"{k}\t{x}\n" for k, x in rows[logged:]))          # can undo a stopped run
        logged = len(rows)
        with open(dst, "wb") as f:
            f.write(files[rel])
    with open(os.path.join(bk, "FILES.TXT"), "a", encoding="utf-8") as f:
        f.write(f"done\t{len(files)}\n")
    print(f"dgconvert: wrote {len(files)} files ({sum(k == 'old' for k, _ in rows)} originals saved in {BACKUP}/)")
    print("dgconvert: mercs", ", ".join(f"{n} {files['EDT/NEWPROF.EDT'][90 * n:90 * n + 10].split(b'\0')[0].decode('latin-1')}"
                                         for n in MERCS))
    print("dgconvert: now open the port setup (setup.sh / setup.bat), page 2, and switch on dg_mercs, dg_voices, dg_faces")
    return 0


def check():
    out = os.path.join(RE, "build", "dgconvert_check")
    shutil.rmtree(out, ignore_errors=True)
    c = Conv()
    files = c.build(out)
    errs = []

    def need(cond, what):
        if not cond:
            errs.append(what)

    g = lambda rel: rd(cased(GAME, rel))  # noqa: E731
    # ids 0..66 keep their bytes
    for rel in ("EDT/NEWPROF.EDT", "EDT/AIMQUOTE.EDT", "EDT/DAYQUOTE.EDT", "EDT/PSTQUOTE.EDT", "EDT/BIOQUOTE.EDT"):
        base = g(rel)
        need(files[rel][:len(base)] == base, f"{rel}: JA1 bytes changed")
        need(not any(files[rel][len(base):len(files[rel]) * 67 // 77]), f"{rel}: padding up to 66 not zero")
    need(len(files["EDT/NEWPROF.EDT"]) == 77 * 90, "NEWPROF.EDT not 77 records")
    # every A.I.M. answer of 67..76 has text (c13865 trap 6: AIM_TEXT where DG has no line)
    aq = files["EDT/AIMQUOTE.EDT"]
    empty = [(n, q) for n in MERCS for q in range(14) if not any(aq[200 * (14 * n + q):200 * (14 * n + q + 1)])]
    need(not empty, f"AIMQUOTE.EDT: {len(empty)} empty answers of the mod mercs, first {empty[:3]}")
    need(aq[200 * (14 * 70 + 9):].split(b"\0")[0] == edt_encode('"' + AIM_TEXT[9] + '" '), "AIMQUOTE.EDT 70/9 not the fire text")
    # Insert #13986: no DG Hamous. Id 68 is a zero record in every table and has no file of its own.
    for rel, size in (("EDT/NEWPROF.EDT", 90), ("EDT/AIMQUOTE.EDT", 2800), ("EDT/DAYQUOTE.EDT", 6600),
                      ("EDT/PSTQUOTE.EDT", 3000), ("EDT/BIOQUOTE.EDT", 320)):
        need(not any(files[rel][size * EMPTY:size * (EMPTY + 1)]), f"{rel}: record {EMPTY} not zero")
    for rel in ("AIM", "DAY", "PST", "SNDS"):
        need(f"{rel}/{EMPTY}" not in files, f"{rel}/{EMPTY} written")
    need(files["DAT/DGGREED.DAT"][EMPTY - 67] == 0 and files["DAT/DGEYES.DAT"][EMPTY - 67] == 0, f"greed/eye byte of {EMPTY}")
    need(str(EMPTY) not in dict(arc_read_bytes(files["DAT/MAIN.DAT"])), f"MAIN.DAT member {EMPTY}")
    need(f"MORF{EMPTY}.PCC" not in dict(arc_read_bytes(files["DAT/MF2.DAT"])), f"MF2.DAT MORF{EMPTY}.PCC")
    for rel, js, tx in (("EDT/DAYQUOTE.EDT", 33, DAY_TEXT), ("EDT/PSTQUOTE.EDT", 15, PST_TEXT)):
        q = files[rel]
        empty = [(n, k) for n in MERCS for k in range(js) if not any(q[200 * (js * n + k):200 * (js * n + k + 1)])]
        need(not empty, f"{rel}: {len(empty)} empty lines of the mod mercs, first {empty[:3]}")
        k = min(tx)
        need(q[200 * (js * 70 + k):].split(b"\0")[0] == edt_encode(f'"{tx[k]}" '), f"{rel} 70/{k} not the neutral text")
    for rel, js in (("EDT/AIMQUOTE.EDT", 14), ("EDT/DAYQUOTE.EDT", 33), ("EDT/PSTQUOTE.EDT", 15)):
        ph = [(n, q) for n in MERCS for q in range(js)
              if PLACEHOLDER.match(bytes(c if c == 0x20 else (c - 1) & 0xFF
                                         for c in files[rel][200 * (js * n + q):200 * (js * n + q + 1)].split(b"\0")[0]))]
        need(not ph, f"{rel}: {len(ph)} DG placeholder lines left, first {ph[:3]}")
    # dg_voices alternates (c13866 row 1: about 744): every DGALT record has its voice under the JA1 member name, a
    # different line than JA1's, and only for 0..59
    for cat, jf, js, *_ in CATS:
        a, recs = files[f"DGALT/{jf}"], 0
        need(len(a) == 200 * js * 60, f"DGALT/{jf}: {len(a)} bytes, want 60 mercs")
        for n in range(60):
            members = set(m.upper() for m, _ in arc_read_bytes(files[f"DGALT/{cat}/{n}"])) if f"DGALT/{cat}/{n}" in files else set()
            for q in range(js):
                r = a[200 * (js * n + q):200 * (js * n + q + 1)]
                if not any(r):
                    continue
                recs += 1
                ja = files[f"EDT/{jf}"][200 * (js * n + q):200 * (js * n + q + 1)].split(b"\0")[0]
                need(alt_norm(r.split(b"\0")[0]) != alt_norm(ja), f"DGALT/{jf} {n}/{q}: the JA1 words")
                need(f"{n}{cat}{q}.8" in members or f"{n}{cat}{q}A.8" in members or f"{n}{cat}{q}B.8" in members,
                     f"DGALT/{cat}/{n}: no voice for quote {q}")
        need(recs == c.alt_count[cat] and recs >= {"AIM": 100, "DAY": 400, "PST": 50}[cat],
             f"DGALT/{jf}: {recs} alternates (counted {c.alt_count[cat]})")
    # combat voice alternates (c13866 row 3: 95 differ): every DGALT/SNDS member is one of SNDS_ALT, has a JA1 member
    # of that name, and other bytes
    recs = 0
    for n in range(60):
        if f"DGALT/SNDS/{n}" not in files:
            continue
        ja = dict((m.upper(), b) for m, b in arc_read(cased(GAME, f"SNDS/{n}"))[0])
        for m, b in arc_read_bytes(files[f"DGALT/SNDS/{n}"]):
            recs += 1
            need(m.upper() in SNDS_ALT and ja.get(m.upper()) not in (None, b), f"DGALT/SNDS/{n}: member {m}")
    need(recs == c.alt_count["SNDS"] and recs >= 80, f"DGALT/SNDS: {recs} alternates (counted {c.alt_count['SNDS']})")
    # #76 merc_perks Lab Rat: Larry's bonus line (DG DAY 31) as one record + member 12DAY29.8 with the DG DAY 31 voice
    pk = files.get("DGALT/PERKS.EDT", b"")
    need(len(pk) == 200 and bytes(c if c == 0x20 else c - 1 for c in pk.split(b"\0")[0]) == b'"Everything\'s A - O.K., man!" ',
         f"DGALT/PERKS.EDT: {pk[:40]!r}")
    need(f"DGALT/PERKS/{PERK_LARRY}" in files, f"DGALT/PERKS/{PERK_LARRY} missing")
    pv = dict((m.upper(), b) for m, b in arc_read_bytes(files.get(f"DGALT/PERKS/{PERK_LARRY}") or arc_write(b"12", [])))
    dgv = dict((m.upper(), b) for m, b in arc_read(cased(c.dg_cd, f"DAY/{PERK_LARRY}_B"))[0])
    need(list(pv) == ["12DAY29.8"] and pv["12DAY29.8"] == dgv["12DAY31.8"], f"DGALT/PERKS/12: members {list(pv)}")
    # mod dg_lines: each of the 69 mercs has the three lines, text and voice, as Deadly Games has them
    lt, dday = files["DGALT/LINES.EDT"], rd(cased(c.dg_hd, "EDT/DAY.EDT"))
    need(len(lt) == 200 * 3 * 77 and not any(lt[600 * 60:600 * 67]) and not any(lt[600 * EMPTY:600 * (EMPTY + 1)]),
         "DGALT/LINES.EDT: size or a record of nobody")
    for d in [*range(60), *DG_IN]:
        n = d if d < 60 else d + SHIFT
        got = dict(arc_read_bytes(files.get(f"DGALT/LINES/{n}") or arc_write(b"x", [])))
        src = dict((m.upper(), b) for m, b in arc_read(cased(c.dg_cd, f"DAY/{d}_B"))[0])
        need(got == {f"{n}DAY{q}.8": src[f"{d}DAY{q}.8"] for q in (40, 28, 18)}, f"DGALT/LINES/{n}: voices {list(got)}")
        for k, q in enumerate((40, 28, 18)):
            t = lt[200 * (3 * n + k):200 * (3 * n + k + 1)].split(b"\0")[0]
            need(t and t == dday[200 * (44 * d + q):200 * (44 * d + q + 1)].split(b"\0")[0], f"DGALT/LINES.EDT {n}/{q}: text")
    for rel, src in (("DAT/MAIN.DAT", "DAT/MAIN.DAT"), ("DAT/MF2.DAT", "DAT/MF2.DAT")):
        old = dict(arc_read(cased(GAME, src))[0])
        new = dict((n, b) for n, b in arc_read_bytes(files[rel]))
        for n, b in old.items():
            if n != "FACES.PCX":
                need(new.get(n) == b, f"{rel} member {n} changed")
    _, h0, px0, _ = pcx_decode(dict(arc_read(cased(GAME, "DAT/MAIN.DAT"))[0])["FACES.PCX"])
    cells = {(29 * (n // 11) + r, 28 * (n % 11) + k) for n in MERCS for r in range(29) for k in range(28)}
    moved = [(y, x) for y in range(h0) for x in range(320) if px0[y * 320 + x] != c.sheet[y * 320 + x]]
    need(all(p in cells for p in moved), f"FACES.PCX: {sum(p not in cells for p in moved)} pixels outside cells 67..76")
    # dg_faces: DGFACES.DAT = the converted MAIN.DAT but the 7 big strips (DG bytes) and the 8 small cells (DG pixels)
    dmain = dict(arc_read(cased(c.dg_cd, "DAT/MAIN.DAT"))[0])
    m0 = dict(arc_read_bytes(files["DAT/MAIN.DAT"]))
    m1 = dict(arc_read_bytes(files["DAT/DGFACES.DAT"]))
    need(list(m0) == list(m1), "DGFACES.DAT: other member list than MAIN.DAT")
    big = sorted((n for n in m0 if n != "FACES.PCX" and m0[n] != m1.get(n)), key=lambda n: (len(n), n))
    need(big == [str(d) for d in FACE_BIG], f"DGFACES.DAT: changed members {big} (want {list(FACE_BIG)})")
    need(all(m1[str(d)] == dmain[str(d)] for d in FACE_BIG), "DGFACES.DAT: a big strip is not the DG member")
    _, _, s0, _ = pcx_decode(m0["FACES.PCX"])
    _, _, s1, _ = pcx_decode(m1["FACES.PCX"])
    _, _, sdg, _ = pcx_decode(dmain["FACES.PCX"])
    cells = sorted({(y // 29) * 11 + x // 28 for y in range(len(s0) // 320) for x in range(308) if s0[y * 320 + x] != s1[y * 320 + x]})
    need(cells == list(FACE_SMALL), f"DGFACES.DAT FACES.PCX: changed cells {cells} (want {list(FACE_SMALL)})")
    need(all(s1[(29 * (d // 11) + r) * 320 + 28 * (d % 11):][:28] == sdg[(29 * (d // 11) + r) * 320 + 28 * (d % 11):][:28]
             for d in FACE_SMALL for r in range(29)), "DGFACES.DAT: a small cell is not the DG cell")
    # profiles: names, kits, hates, template bytes
    P = files["EDT/NEWPROF.EDT"]
    for k, d in enumerate(DG_IDS):
        if d == DG_SKIP:
            continue
        r = P[90 * (67 + k):90 * (68 + k)]
        nick = r[:10].split(b"\0")[0].decode("latin-1")
        kit = [c.ja_items[v] for v in r[0x50:0x5A] if v]
        need(KITS.get(nick) == kit, f"{67 + k} {nick}: kit {kit}")
        need(r[0x2F] <= 8 and r[0x2F] != 7, f"{nick}: trait {r[0x2F]}")
        for o in (0x3A, 0x3C):
            need(r[o] == 99 or r[o] < 60 or r[o] in MERCS, f"{nick}: hate {r[o]}")
        need(struct.unpack_from("<H", r, 0x28)[0] > 0, f"{nick}: salary 0")
    need(P[90 * 67 + 0x3A] == 74 or P[90 * 67 + 0x3C] == 74, "Malice does not hate Dyno (74): remap lost")
    # voices: every member named for the new id, each text slot with a voice member
    for cat, *_ in CATS:
        for n in MERCS:
            m = [x for x, _ in arc_read_bytes(files[f"{cat}/{n}"])]
            need(all(x.startswith(f"{n}{cat}") for x in m), f"{cat}/{n}: members {m[:3]}")
            need(m, f"{cat}/{n}: no voice member")
    for n in MERCS:
        m = {x for x, _ in arc_read_bytes(files[f"SNDS/{n}"])}
        need({"ATT.8", "OK.8", "HIT.8", "DIE.8"} <= m, f"SNDS/{n}: {sorted(m)}")
    # eye rows: the rule on the JA1 sheet, then the DG faces
    ja = g("DAT/JAGGED.DAT") if os.path.exists(os.path.join(GAME, "DAT", "JAGGED.DAT")) else cd_jagged()
    off = [n for n in range(60) if eye_row(px0, 320, n)[0] != ja[n]]
    need(off == [6], f"EYE RULE vs JAGGED.DAT: faces {off} differ (want [6])")
    need(all(eye_row(c.face_sheet, 320, d)[0] == ja[d] for d in FACE_SMALL), "dg_faces: an eye row differs from JAGGED.DAT")
    need([e[0] for e in c.eyes] == DG_EYES, f"DG eye rows {[e[0] for e in c.eyes]}")
    need(all(e[1] >= 3 * e[2] for e in c.eyes if len(e) == 3), f"DG eye rows not clear: {c.eyes}")
    # the Uzi: DG item 11 by name, picture 25 and shot sound 0x35 by the tables of DG.EXE (item types 16 B from
    # 0x108F18, picture at +4; shot sounds (id, volume) from 0x108EF0)
    guns = dict(arc_read_bytes(files["DAT/DGGUNS.DAT"]))
    img = le.LEImage(cased(c.dg_hd, "DG.EXE"))
    need(names(cased(c.dg_hd, "DG.EXE"), 0x10BD27, 17, 126)[UZI] == "9mm Uzi SMG" and img.read(0x108F18 + 16 * UZI + 4, 1)[0] == UZI_PIC, "DG item 11 is not the Uzi")
    need(img.read(0x108EF0 + 2 * UZI, 1)[0] == 0x35, "DG shot sound of the Uzi")
    need(img.read(0x108F18 + 16 * 9 + 4, 1)[0] == SNAKE_PIC, "DG picture of item 9")
    need(list(guns) == ["UZI.PIC", "UZI.SPR", "UZI.8", "SNAKE.PIC", "UZIMOD.PIC"]
         and len(guns["UZI.PIC"]) == len(guns["SNAKE.PIC"]) == len(guns["UZIMOD.PIC"]) == 42 * 16
         and guns["UZI.SPR"][-6:-4] == b"\xc3\x90" and len(guns["UZI.8"]) == 5880, "DGGUNS.DAT members")
    # Micky: pictures of the right size, each line number once, with text, a voice of 1 to 14 s and no amount in the text
    mick = dict(arc_read_bytes(files["DAT/DGMICK.DAT"]))
    ln = sorted(sum(MICK_LINES.values(), ()))
    need(list(mick) == [m for m, _, _ in MICK_PICS] + ["MICKY.EDT"] + [f"MIC{n}.8" for n in ln], "DGMICK.DAT members")
    need(len(set(ln)) == len(ln) == 35, f"MICK_LINES: {len(ln)} lines")
    need(all(pcx_decode(mick[m])[:2] == (w, h) for m, w, h in MICK_PICS), "DGMICK.DAT picture sizes")
    mt = mick["MICKY.EDT"]
    need(len(mt) == 211 * 200, f"MICKY.EDT {len(mt)} bytes")
    for k in ln:
        t = mt[200 * k:200 * k + 200].split(b"\0")[0]
        need(len(t) > 20 and edt_encode("$") not in t, f"Micky line {k}: no text, or an amount in it")
        need(22050 <= len(mick[f"MIC{k}.8"]) <= 14 * 22050, f"Micky line {k}: voice of {len(mick[f'MIC{k}.8'])} bytes")
    # the port reads them: face 67 = the DG cell, eye row from DGEYES.DAT (mod on); mod off refuses face 67
    errs += port_faces(out, c)
    errs += port_dgfaces(out, c)
    errs += port_saves(out, P)
    errs += port_hire(out)
    errs += port_hire_free(out)
    errs += port_grid(out, c)
    errs += player_route(files)
    errs += port_quick(out)
    errs += port_fire(out)
    errs += port_pay(out)
    errs += port_fight(out, P, c)
    for e in errs:
        print("FAIL", e)
    print(f"dgconvert check: {len(files)} files, {len(errs)} errors")
    return 1 if errs else 0


def player_route(files):
    """Insert #13992: --install on a copy of the GOG JA1 folder (rom/, JA1.gog linked) from the GOG DG install folder
    (third_party/deadly_games/rom with jadg.gog, no unpacked CD) writes the same bytes as the dev build, and --remove
    gives back the folder it found. Child processes with the plain system python (no capstone in its path)."""
    import subprocess
    import tempfile
    errs = []
    rom = os.path.join(RE, "rom")
    with tempfile.TemporaryDirectory() as d:
        ja = os.path.join(d, "Jagged Alliance")
        os.mkdir(ja)
        for e in os.listdir(rom):
            src = os.path.join(rom, e)
            if e.upper() == "JA1.GOG":
                os.symlink(src, os.path.join(ja, e))
            elif os.path.isdir(src):
                shutil.copytree(src, os.path.join(ja, e))
            else:
                shutil.copy2(src, os.path.join(ja, e))
        before = {os.path.relpath(os.path.join(r, f), ja): rd(os.path.join(r, f)) for r, _, fs in os.walk(ja) for f in fs
                  if not f.upper().endswith(".GOG")}
        py = shutil.which("python3") or sys.executable
        pkg = os.path.join(d, "pkg", "dgconvert")      # the package layout: only PKG_FILES, no tools/ beside it
        os.makedirs(pkg)
        for f in PKG_FILES:
            shutil.copy2(os.path.join(os.path.dirname(os.path.abspath(__file__)), f), pkg)
        me = os.path.join(pkg, "dgconvert.py")
        r = subprocess.run([py, "-I", me, "--install", "--ja", ja, "--dg", os.path.join(DG, "rom")],
                           capture_output=True, text=True, cwd=d)
        if r.returncode:
            return [f"player --install rc {r.returncode}: {r.stderr[-300:]}"]
        for rel, data in files.items():
            try:
                got = rd(cased(ja, rel))
            except FileNotFoundError:
                got = None
            if got != data:
                errs.append(f"player --install: {rel} differs from the dev build")
        r = subprocess.run([py, "-I", me, "--remove", "--ja", ja], capture_output=True, text=True, cwd=d)
        after = {os.path.relpath(os.path.join(r_, f), ja): rd(os.path.join(r_, f)) for r_, _, fs in os.walk(ja) for f in fs
                 if not f.upper().endswith(".GOG")}
        before[LOCK] = b""                      # #147: the empty lock file stays
        if r.returncode or after != before:
            errs.append(f"player --remove rc {r.returncode}: {len(set(after) ^ set(before))} files differ in name, "
                        f"{sum(after.get(k) != v for k, v in before.items())} in bytes")
        # Insert #14014: the port's own converter (dgconvert.rs, the setup runs it) writes the same bytes (FILES.TXT
        # too) and its remove gives back the folder it found.
        port = os.path.join(RE, "port", "ja1front", "target", "release", "ja1-port")
        r = subprocess.run([py, "-I", __file__, "--install", "--ja", ja, "--dg", os.path.join(DG, "rom")],
                           capture_output=True, text=True)
        want = {os.path.relpath(os.path.join(r_, f), ja): rd(os.path.join(r_, f)) for r_, _, fs in os.walk(ja) for f in fs
                if not f.upper().endswith(".GOG")}
        r2 = subprocess.run([py, "-I", __file__, "--remove", "--ja", ja], capture_output=True, text=True)
        r3 = subprocess.run([port, "--dgconvert", "install", ja, os.path.join(DG, "rom")], capture_output=True, text=True)
        got = {os.path.relpath(os.path.join(r_, f), ja): rd(os.path.join(r_, f)) for r_, _, fs in os.walk(ja) for f in fs
               if not f.upper().endswith(".GOG")}
        if r.returncode or r2.returncode or r3.returncode or got != want or len(want) <= len(before):
            errs.append(f"port install rc {r.returncode}/{r2.returncode}/{r3.returncode}: "
                        f"{len(set(got) ^ set(want))} files differ in name, "
                        f"{sum(got.get(k) != v for k, v in want.items())} in bytes {r3.stderr[-200:]}")
        # Insert #14698 C: one backup missing: both removes stop, name it and change nothing; then it comes back
        walk = lambda: {os.path.relpath(os.path.join(r_, f), ja): rd(os.path.join(r_, f))  # noqa: E731
                        for r_, _, fs in os.walk(ja) for f in fs if not f.upper().endswith(".GOG")}
        with open(os.path.join(ja, BACKUP, "FILES.TXT"), encoding="utf-8") as f:
            old = [x for k, x in (ln.split("\t") for ln in f.read().splitlines()) if k == "old"][-1]
        b = os.path.join(ja, BACKUP, *old.split("/"))
        keep = rd(b)
        os.remove(b)
        snap = walk()
        r4 = subprocess.run([py, "-I", __file__, "--remove", "--ja", ja], capture_output=True, text=True)
        r5 = subprocess.run([port, "--dgconvert", "remove", ja], capture_output=True, text=True)
        if r4.returncode != 1 or r5.returncode != 1 or old not in r4.stdout or old not in r5.stderr or walk() != snap:
            errs.append(f"remove with the backup {old} missing: rc {r4.returncode}/{r5.returncode}, folder "
                        f"{'kept' if walk() == snap else 'CHANGED'} {r4.stdout[-120:]!r} {r5.stderr[-120:]!r}")
        with open(b, "wb") as f:
            f.write(keep)
        r = subprocess.run([port, "--dgconvert", "remove", ja], capture_output=True, text=True)
        after = {os.path.relpath(os.path.join(r_, f), ja): rd(os.path.join(r_, f)) for r_, _, fs in os.walk(ja) for f in fs
                 if not f.upper().endswith(".GOG")}
        if r.returncode or after != before:
            errs.append(f"port remove rc {r.returncode}: {len(set(after) ^ set(before))} files differ in name, "
                        f"{sum(after.get(k) != v for k, v in before.items())} in bytes")
        # #147: port and Python converters at once: each run waits for the other; the files and the originals stay whole
        for lag in (0, 0.02, 0.05):
            ps = []
            for cmd in ([port, "--dgconvert", "install", ja, os.path.join(DG, "rom")],
                        [py, "-I", __file__, "--install", "--ja", ja, "--dg", os.path.join(DG, "rom")],
                        [port, "--dgconvert", "install", ja, os.path.join(DG, "rom")]):
                ps.append(subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL))
                time.sleep(lag)
            rc = [p.wait() for p in ps]
            got = walk()
            if any(rc) or got != want:
                errs.append(f"three installs at once ({lag} s apart): rc {rc}, "
                            f"{sum(got.get(k) != want.get(k) for k in set(got) | set(want))} files differ")
            r = subprocess.run([port, "--dgconvert", "remove", ja], capture_output=True, text=True)
            if r.returncode or walk() != before:
                errs.append(f"remove after three installs at once ({lag} s apart): rc {r.returncode}, not the originals")
    return errs


def arc_read_bytes(data):
    from datarc import members
    return [(n, data[o:o + s]) for n, o, s in members(data)]


def cd_jagged():
    from common import cd_read
    return cd_read("DAT/JAGGED.DAT")


def port_faces(out, c):
    """ja1f_face from the port library in a child process (JA1_DG_MERCS is read once per process)."""
    import subprocess
    errs = []
    for on in ("1", "0"):
        env = dict(os.environ, JA1_DG_MERCS=on)
        r = subprocess.run([sys.executable, __file__, "--face", out], env=env, capture_output=True, text=True)
        lines = r.stdout.split()
        if on == "1":
            want = []
            for k, n in enumerate(NEW):
                if n == EMPTY:
                    continue
                cx, cy = 28 * (n % 11), 29 * (n // 11)
                row0 = c.sheet[cy * 320 + cx:cy * 320 + cx + 28].hex()
                want.append(f"{n}:0:{DG_EYES[k]}:{row0}")
            if lines != want:
                errs.append(f"port face mod on: {lines[:2]} want {want[:2]}")
        elif len(lines) != len(MERCS) or any(x.split(":")[1] == "0" for x in lines):
            errs.append(f"port face mod off: {lines[:2]} (want refused: the 200-row cut)")
        if r.returncode:
            errs.append(f"port face run rc {r.returncode}: {r.stderr[-300:]}")
    return errs


def port_dgfaces(out, c):
    """dg_faces in the port (ja1f_face = LoadMercFace on the panel sheet, child processes): on, faces 1, 33, 37, 39,
    45, 47, 57, 58 are the DG cells (2 and 67 stay); off, every face is the MAIN.DAT cell."""
    import subprocess
    errs = []
    ids = list(FACE_SMALL) + [2, 67]
    cell = lambda sh, n: b"".join(sh[(29 * (n // 11) + r) * 320 + 28 * (n % 11):][:28] for r in range(25)).hex()  # noqa: E731
    for on in ("1", "0"):
        env = dict(os.environ, JA1_DG_FACES=on, JA1_DG_MERCS="1")
        r = subprocess.run([sys.executable, __file__, "--face", out, ",".join(map(str, ids))], env=env,
                           capture_output=True, text=True)
        got = {int(x.split(":")[0]): x.split(":")[3] for x in r.stdout.split() if x.count(":") == 3}
        for n in ids:
            want = cell(c.face_sheet if on == "1" else c.sheet, n)
            if got.get(n) != want:
                errs.append(f"port dg_faces mod {on}: face {n} is not the {'DG' if on == '1' else 'MAIN.DAT'} cell")
        if r.returncode:
            errs.append(f"port dg_faces run rc {r.returncode}: {r.stderr[-300:]}")
    return errs


def port_saves(out, P):
    """ja1f_dg_trip in child processes: mod on, the records 67..76 of a new game equal NEWPROF.EDT and a changed record
    comes back from the day save's side file; mod off, the table stays 64 records and that save is refused."""
    import subprocess
    import tempfile
    errs = []
    with tempfile.TemporaryDirectory() as d:
        runs = {}
        for on, mode in (("1", 0), ("0", 1), ("1", 1), ("1", 2), ("0", 2), ("1", 3), ("0", 3), ("1", 4), ("0", 4), ("1", 5), ("0", 5), ("1", 6), ("1", 7), ("0", 7), ("v", 8), ("w", 8), ("0", 8), ("v", 9), ("w", 9), ("0", 9), ("v", 10), ("w", 10), ("0", 10)):
            # mode 8 = dg_voices: "v" / "w" on with seeds 7 / 8, "0" off (dg_mercs off in all three)
            env = dict(os.environ, JA1_DG_MERCS=on if mode < 8 else "0", JA1_DG_VOICES="0" if on == "0" else "1",
                       JA1_DG_VOICES_SEED={"v": "7", "w": "8"}.get(on, "7"))
            r = subprocess.run([sys.executable, __file__, "--trip", out, d, str(mode)], env=env, capture_output=True, text=True)
            if r.returncode:
                errs.append(f"port save run {on}/{mode} rc {r.returncode}: {r.stderr[-300:]}")
            runs[on, mode] = r.stdout.split()
        rc, a, b = (runs["1", 0] + ["", "", ""])[:3]
        recs = P[90 * 67:90 * 77]
        changed = bytes(x ^ 0xA5 if i % 90 == i // 90 else x for i, x in enumerate(recs))
        if rc != "77" or bytes.fromhex(a) != recs:
            errs.append(f"port save mod on: rc {rc}, new-game records 67..76 equal NEWPROF.EDT: {bytes.fromhex(a or '') == recs}")
        elif bytes.fromhex(b) != changed:
            errs.append("port save mod on: the changed records 67..76 did not come back from the side file")
        if runs["0", 1][:1] != ["-100"]:
            errs.append(f"port save mod off: load of a save with Malice in slot 0 gave {runs['0', 1][:1]} (want -100)")
        if runs["1", 1][:1] != ["77"]:
            errs.append(f"port save mod on: load gave {runs['1', 1][:1]} (want 77)")
        # Morning stat marks (stats.rs mark): the table holds 10 marks per profile id; with the mod on Postie's
        # strength gain is marked at 70 * 10 + 2 (mod off: the original 640 bytes = 64 x 10).
        for on, want in (("1", "rc 0 mark 01 str 51 len 77"), ("0", "rc 0 mark ff str 51 len 64")):
            got = runs[on, 2][:2]
            h = bytes.fromhex(got[1][:6]) if len(got) == 2 else b""
            seen = f"rc {got[0]} mark {h[:1].hex()} str {h[1]} len {h[2]}" if len(h) == 3 else str(got)
            if seen != want:
                errs.append(f"port stat marks mod {on}: {seen} (want {want})")
        # Death count (death.rs step 9, is_aim_merc): mod on Postie counts as a dead merc, mod off as a dead native.
        for on, want in (("1", "0 0100"), ("0", "0 0001")):
            got = " ".join(x[:4] for x in runs[on, 3][:2])
            if got != want:
                errs.append(f"port death count mod {on}: {got} (want {want} = rc, dead mercs, dead natives)")
        # Insert #13986 (Hamous stays the JA1 guide 61; no A.I.M. merc 68): non-zero bytes of record 68, 68 in the
        # A.I.M. grid list, the list's id count (69 mod on = 60 + 9; 60 mod off), the refusal rule of 68 (ff = no
        # profile), has_profile(68), and the guide offer with guides_hired 1 (1 offer of guide 61, as the original).
        for on, want in (("1", "00 00 45 ff 00 01 3d"), ("0", "00 00 3c ff 00 01 3d")):
            got = runs[on, 4][1][:14] if len(runs[on, 4]) > 1 else ""
            seen = " ".join(got[i:i + 2] for i in range(0, 14, 2))
            if runs[on, 4][:1] != ["0"] or seen != want:
                errs.append(f"port no merc 68 mod {on}: rc {runs[on, 4][:1]} {seen} (want {want})")
        # ReviveRoll? (natives get +40 %) and CountLiveMercs with Postie (is_aim_merc swaps of ac5ad5f7): how often
        # he gets up in 200 seeds vs merc 1 with the same bytes, and the live count. Mod on: a merc (equal, 1);
        # mod off: a native (more often, 0). The numbers are those of the fixed seeds 1..200.
        for on, want in (("1", "0 2e2e01"), ("0", "0 312e00")):
            got = " ".join([runs[on, 5][0], runs[on, 5][1][:6]]) if len(runs[on, 5]) > 1 else str(runs[on, 5])
            if got != want:
                errs.append(f"port revive/live count mod {on}: {got} (want {want} = rc, up as 70, up as 1, live count)")
        # The lines the window shows (DAY balloon, payroll PST 0, morning boxes PST 1..14) of 67..76 all have text, so
        # no balloon closes at once (80 ms per byte without a voice); Leon's informer line PST 8 is the neutral text.
        got = runs["1", 6]
        h = bytes.fromhex(got[1]) if len(got) > 1 else b""
        leon8 = len(PST_TEXT[8].replace("MEMBER", "Fox")) + 3
        if got[:1] != ["0"] or len(h) < 480 or h[48 * 6 + 41] != leon8:
            errs.append(f"port quote lines mod on: rc {got[:1]} (empty lines), Leon PST 8 length "
                        f"{h[48 * 6 + 41] if len(h) >= 480 else None} (want 0, {leon8})")
        # dg_voices (c13866 row 1): with the mod on, about half the DAY lines that have a DG alternate show the DG text,
        # and then the voice is the DG voice (the DGALT member's bytes; DG reused the JA1 clip for a few lines: those
        # count either way); the other day's seed picks other lines; no alternate and the mod off keep JA1's.
        dalt = rd(out, "DGALT", "DAYQUOTE.EDT")
        picks, ja_voice = {}, {}
        fnv = lambda b: functools.reduce(lambda h, x: ((h ^ x) * 0x01000193) & 0xFFFFFFFF, b, 0x811C9DC5)  # noqa: E731
        for on in ("0", "v", "w"):
            got = runs[on, 8]
            h = bytes.fromhex(got[1]) if len(got) > 1 else b""
            if len(h) != 60 * 33 * 5:
                errs.append(f"port dg_voices {on}: {got[:1]}")
                continue
            bad, dg, alts = [], set(), 0
            for n in range(60):
                ap = os.path.join(out, "DGALT", "DAY", str(n))
                mem = dict((m.upper(), b) for m, b in arc_read(ap)[0]) if os.path.exists(ap) else {}
                for q in range(33):
                    k = 5 * (33 * n + q)
                    f, vl = h[k], struct.unpack_from("<I", h, k + 1)[0]
                    has = any(dalt[200 * (33 * n + q):200 * (33 * n + q + 1)])
                    alts += has
                    whole = mem.get(f"{n}DAY{q}.8")
                    if on == "0":
                        ja_voice[n, q] = vl
                    if f == 1:
                        dg.add((n, q))
                    same = whole is None or fnv(whole) == ja_voice.get((n, q))
                    if f == 2 or (f == 1 and (not has or on == "0")) or (not same and (vl == fnv(whole)) != (f == 1)):
                        bad.append((n, q, f, vl))
            picks[on] = dg
            if bad:
                errs.append(f"port dg_voices {on}: {len(bad)} lines with the wrong text or voice, first {bad[:3]}")
            if on != "0" and not 0.3 * alts < len(dg) < 0.7 * alts:
                errs.append(f"port dg_voices {on}: {len(dg)} DG lines of {alts} alternates")
        if picks.get("v") == picks.get("w"):
            errs.append("port dg_voices: seeds 7 and 8 pick the same lines")
        # dg_voices AIM + PST (the A.I.M. screen reads AIMQUOTE.EDT once at its opening, the morning boxes PSTQUOTE.EDT;
        # PST 5, 8..11 have A / B halves around a name): a DG text has a DG voice (other than JA1's but where DG reused
        # the clip, at most 1 in 20), a JA1 text the JA1 voice; about half DG; mod off = all JA1.
        picks, ja_voice = {}, {}
        for on in ("0", "v", "w"):
            got = runs[on, 10]
            h = bytes.fromhex(got[1]) if len(got) > 1 else b""
            if len(h) != 60 * 29 * 5:
                errs.append(f"port dg_voices AIM/PST {on}: {got[:1]}")
                continue
            bad, dg, alts, reused = [], set(), 0, 0
            k = 0
            for cat, js in (("AIM", 14), ("PST", 15)):
                dalt = rd(out, "DGALT", f"{cat}QUOTE.EDT")
                for n in range(60):
                    for q in range(js):
                        f, vl = h[k], struct.unpack_from("<I", h, k + 1)[0]
                        k += 5
                        has = any(dalt[200 * (js * n + q):200 * (js * n + q + 1)])
                        alts += has
                        if on == "0":
                            ja_voice[cat, n, q] = vl
                        if f == 1:
                            dg.add((cat, n, q))
                            reused += vl == ja_voice.get((cat, n, q))
                        if f == 2 or (f == 1 and (not has or on == "0")) or (f == 0 and vl != ja_voice.get((cat, n, q))) \
                                or (f == 1 and vl == 0):
                            bad.append((cat, n, q, f, vl))
            picks[on] = dg
            if bad or reused > len(dg) // 20:
                errs.append(f"port dg_voices AIM/PST {on}: {len(bad)} wrong, {reused} DG lines with the JA1 voice, first {bad[:3]}")
            if on != "0" and not 0.3 * alts < len(dg) < 0.7 * alts:
                errs.append(f"port dg_voices AIM/PST {on}: {len(dg)} DG lines of {alts} alternates")
        if picks.get("v") == picks.get("w"):
            errs.append("port dg_voices AIM/PST: seeds 7 and 8 pick the same lines")
        # dg_voices combat voices (c13866 row 3): mod off = every bark and cry is the JA1 member; on = each one with a
        # DGALT/SNDS alternate is the JA1 or the DG member (about half DG), the others JA1; the two seeds pick apart.
        voc = lambda b: b[0x21:max(len(b) - 1, 0x21)]  # noqa: E731  (op 100 keeps VOC bytes 0x21 .. end - 1)
        names = [m for m in SNDS_ALT]
        picks = {}
        for on in ("0", "v", "w"):
            got = runs[on, 9]
            if len(got) != 60 * 9:
                errs.append(f"port dg_voices barks {on}: {got[:2]}")
                continue
            bad, dg, alts = [], set(), 0
            for n in range(60):
                ja = dict((m.upper(), b) for m, b in arc_read(cased(GAME, f"SNDS/{n}"))[0])
                ap = os.path.join(out, "DGALT", "SNDS", str(n))
                alt = dict((m.upper(), b) for m, b in arc_read(ap)[0]) if os.path.exists(ap) else {}
                for k, m in enumerate(names):
                    cut = (lambda b: b) if k < 4 else voc
                    v = int(got[9 * n + k])
                    jv = fnv(cut(ja[m])) if m in ja else -1
                    dv = fnv(cut(alt[m])) if m in alt else None
                    alts += dv is not None
                    if v == dv and on != "0":
                        dg.add((n, m))
                    elif v != jv:
                        bad.append((n, m, v, jv, dv))
            picks[on] = dg
            if bad:
                errs.append(f"port dg_voices barks {on}: {len(bad)} wrong, first {bad[:2]}")
            if on != "0" and not 0.3 * alts < len(dg) < 0.7 * alts:
                errs.append(f"port dg_voices barks {on}: {len(dg)} DG of {alts} alternates")
        if picks.get("v") == picks.get("w"):
            errs.append("port dg_voices barks: seeds 7 and 8 pick the same")
        # A JA1 merc who says a mod merc's name (morning boxes, MEMBER lines): the CD has no such name sample; mod on =
        # silence, mod off = the original's old-size bytes of a missing member (port fix P18 off).
        for on, ok in (("1", lambda v: v[0] > 0 and v[1] == v[2] == 0), ("0", lambda v: v[1] == v[2] > 0)):
            v = [int(x) for x in runs[on, 7][:3]] if len(runs[on, 7]) == 3 else None
            if not v or not ok(v):
                errs.append(f"port name samples mod {on}: Gary says 5 / 70 / 76: {runs[on, 7]} bytes")
    return errs


def port_hire(out):
    """The window's A.I.M. with the mod on (ja1-port --script): a new game, Left x7 from page 0 = Postie (70; the ring
    goes 0, 76, 75 ..), interview + hire, EXIT, pay: he is on the team and OFFICE.DGM is written beside OFFICE.SAV.
    Then Restore Game loads that save from slot 1 with the mod on (Postie is back) and refuses it with the mod off."""
    import subprocess
    import tempfile
    new = ["menu 240 52 0", "menu 240 52 1", "menu 240 52 0", "menu 10 10 0 0,80", "menu 180 122 0 0,72",
           "menu 180 102 0 13", "menu 160 110 0", "menu 160 110 1", "menu 160 110 0"]
    press = lambda m, x, y: [f"{m} {x} {y} 0", f"{m} {x} {y} 1", f"{m} {x} {y} 0"]  # noqa: E731
    lines = (new + press("office", 170, 118) + ["aim 100 150 0 0,75"] * 7 + press("aim", 30, 40) * 2
             + ["aim 20 185 1", "aim 20 185 0", "aim 220 100 1", "aim 220 100 0", "aim 220 100 1", "aim 220 100 0", "day"])
    errs = []
    with tempfile.TemporaryDirectory() as d:
        script = os.path.join(d, "hire.txt")
        with open(script, "w") as f:
            f.write("\n".join(lines) + "\n")
        sav = os.path.join(d, "save")
        os.mkdir(sav)
        exe = os.path.join(RE, "port", "ja1front", "target", "release", "ja1-port")
        r = subprocess.run([exe, os.path.join(RE, "rom", "JA1.gog"), os.path.join(out, "JA.EXE"), "--script", "menu", "1",
                            script, os.path.join(d, "w.bin")], capture_output=True, text=True, timeout=300,
                           env=dict(os.environ, JA1_DG_MERCS="1", JA1_SAVE_DIR=sav, JA1_SEED="1"))
        got = [x for x in r.stdout.splitlines() if x.startswith(("aim page", "aim hire", "aim pay"))]
        want = ["aim page 0 mode 0"] + [f"aim page {p} mode 0" for p in range(76, 69, -1)] + ["aim hire 70 slot 0",
                                                                                            "aim pay 1 funds 19200"]
        if r.returncode or got != want:
            errs.append(f"port hire mod on: rc {r.returncode} {got[-3:]} want {want[-3:]} {r.stderr[-200:]}")
        if sorted(os.listdir(sav)) != ["OFFICE.DGM", "OFFICE.SAV"]:
            errs.append(f"port hire mod on: save folder {sorted(os.listdir(sav))}")
            return errs
        # The same save as slot GAME0 (+ GAME0.DGM), restored in the window (Continue Game, calendar Restore Game,
        # row 1): mod on, Postie is merc 0 (health 58 = his record); mod off, the slot refuses the save.
        load = ["menu 240 74 0", "menu 240 74 1", "menu 240 74 0", "office 190 72 0", "office 190 72 1", "slots 190 72 0",
                "slots 100 40 1", "slots 100 40 0", "office 300 100 0", "day"]
        with open(script, "w") as f:
            f.write("\n".join(load) + "\n")
        for dg, want in (("1", ["slots restored 0 day 0", "slot 0 tile 0 hp 58 ap 0"]), ("0", ["slots error 0"])):
            sd = os.path.join(d, "slots" + dg)
            os.mkdir(sd)
            shutil.copyfile(os.path.join(sav, "OFFICE.SAV"), os.path.join(sd, "GAME0.SAV"))
            shutil.copyfile(os.path.join(sav, "OFFICE.DGM"), os.path.join(sd, "GAME0.DGM"))
            r = subprocess.run([exe, os.path.join(RE, "rom", "JA1.gog"), os.path.join(out, "JA.EXE"), "--script", "menu",
                                "1", script, os.path.join(d, "w.bin")], capture_output=True, text=True, timeout=300,
                               env=dict(os.environ, JA1_DG_MERCS=dg, JA1_SAVE_DIR=sd, JA1_SEED="1"))
            got = [x for x in r.stdout.splitlines() if x.startswith(("slots restored", "slots error", "slot 0 tile"))]
            if r.returncode or got != want:
                errs.append(f"port restore mod {dg}: rc {r.returncode} {got} want {want} {r.stderr[-200:]}")
    return errs


def port_hire_free(out):
    """#43 slice 5: the other mod mercs free on day 1 (availDay 1: 74, 75; DG Hamous 68 is not converted, Insert
    #13986) sign on a new game in the window's A.I.M. (Left from page 0: 76, 75, 74), as Postie in port_hire: interview,
    hire, EXIT, pay."""
    import subprocess
    import tempfile
    new = ["menu 240 52 0", "menu 240 52 1", "menu 240 52 0", "menu 10 10 0 0,80", "menu 180 122 0 0,72",
           "menu 180 102 0 13", "menu 160 110 0", "menu 160 110 1", "menu 160 110 0"]
    press = lambda m, x, y: [f"{m} {x} {y} 0", f"{m} {x} {y} 1", f"{m} {x} {y} 0"]  # noqa: E731
    errs = []
    exe = os.path.join(RE, "port", "ja1front", "target", "release", "ja1-port")
    for left, pid in ((2, 75), (3, 74)):
        lines = (new + press("office", 170, 118) + ["aim 100 150 0 0,75"] * left + press("aim", 30, 40) * 2
                 + ["aim 20 185 1", "aim 20 185 0", "aim 220 100 1", "aim 220 100 0", "aim 220 100 1", "aim 220 100 0",
                    "day"])
        with tempfile.TemporaryDirectory() as d:
            script = os.path.join(d, "hire.txt")
            with open(script, "w") as f:
                f.write("\n".join(lines) + "\n")
            sav = os.path.join(d, "save")
            os.mkdir(sav)
            r = subprocess.run([exe, os.path.join(RE, "rom", "JA1.gog"), os.path.join(out, "JA.EXE"), "--script", "menu",
                                "1", script, os.path.join(d, "w.bin")], capture_output=True, text=True, timeout=300,
                               env=dict(os.environ, JA1_DG_MERCS="1", JA1_SAVE_DIR=sav, JA1_SEED="1"))
            got = [x for x in r.stdout.splitlines() if x.startswith(("aim hire", "aim pay"))]
            ok = got[:1] == [f"aim hire {pid} slot 0"] and len(got) == 2 and got[1].startswith("aim pay 1 funds ")
            if r.returncode or not ok or sorted(os.listdir(sav)) != ["OFFICE.DGM", "OFFICE.SAV"]:
                errs.append(f"port hire {pid} mod on: rc {r.returncode} {got} {sorted(os.listdir(sav))} {r.stderr[-200:]}")
            if pid != 75:
                continue
            # The switch on with the plain game folder (no DAT/DGEYES.DAT): main.rs turns the mod off, so Left x2
            # browses the original ring (0, 59, 58) and the hire is merc 58, with no side file. dg_voices (no DGALT/)
            # goes off the same way.
            sav2 = os.path.join(d, "plain")
            os.mkdir(sav2)
            r = subprocess.run([exe, os.path.join(RE, "rom", "JA1.gog"), os.path.join(GAME, "JA.EXE"), "--script", "menu",
                                "1", script, os.path.join(d, "w2.bin")], capture_output=True, text=True, timeout=300,
                               env=dict(os.environ, JA1_DG_MERCS="1", JA1_DG_VOICES="1", JA1_SAVE_DIR=sav2, JA1_SEED="1"))
            got = [x for x in r.stdout.splitlines() if x.startswith("aim hire")]
            if (r.returncode or "dg_mercs off: no DAT/DGEYES.DAT" not in r.stderr or got != ["aim hire 58 slot 0"]
                    or "dg_voices off: no DGALT/" not in r.stderr
                    or sorted(os.listdir(sav2)) != ["OFFICE.SAV"]):
                errs.append(f"port mod on, plain folder: rc {r.returncode} {got} {sorted(os.listdir(sav2))} {r.stderr[-200:]}")
    return errs


def port_quick(out):
    """#43 slice 3 part: Postie (70) hired on a new game, Sleep, the home sector 60 on day 1: Quick Save (JA1_ALLOWSAVE)
    writes QUICK.SAV + QUICK.DGM; he walks 975 -> 979; Quick Restore puts him back on 975 with his 58 hp and 13 AP."""
    import subprocess
    import tempfile
    new = ["menu 240 52 0", "menu 240 52 1", "menu 240 52 0", "menu 10 10 0 0,80", "menu 180 122 0 0,72",
           "menu 180 102 0 13", "menu 160 110 0", "menu 160 110 1", "menu 160 110 0"]
    press = lambda m, x, y: [f"{m} {x} {y} 0", f"{m} {x} {y} 1", f"{m} {x} {y} 0"]  # noqa: E731
    hire = (new + press("office", 170, 118) + ["aim 100 150 0 0,75"] * 7 + press("aim", 30, 40) * 2
            + ["aim 20 185 1", "aim 20 185 0", "aim 220 100 1", "aim 220 100 0", "aim 220 100 1", "aim 220 100 0"]
            + press("office", 50, 142) + ["day", "map 59 0 1", "start 1 1", "start 1 1", "wait 1", "wait 40", "wait 1",
                                          "opt 60 165 L", "quick Y", "key Alt+1", "click 980", "click 980", "wait 300"])
    errs = []
    exe = os.path.join(RE, "port", "ja1front", "target", "release", "ja1-port")
    for restore, tile in ((False, 979), (True, 975)):
        with tempfile.TemporaryDirectory() as d:
            script = os.path.join(d, "quick.txt")
            with open(script, "w") as f:
                f.write("\n".join(hire + (["opt 175 165 L", "quick Y"] if restore else []) + ["wait 2"]) + "\n")
            r = subprocess.run([exe, os.path.join(RE, "rom", "JA1.gog"), os.path.join(out, "JA.EXE"), "--script", "menu",
                                "1", script, os.path.join(d, "w.bin")], capture_output=True, text=True, timeout=300,
                               env=dict(os.environ, JA1_DG_MERCS="1", JA1_SAVE_DIR=d, JA1_SEED="1", JA1_ALLOWSAVE="1"))
            got = [x for x in r.stdout.splitlines() if x.startswith(("quick save", "quick restore", "slot 0 "))]
            want = 3 if restore else 2
            ok = (r.returncode == 0 and len(got) == want and got[-1] == f"slot 0 tile {tile} hp 58 ap 13"
                  and (not restore or got[1].startswith("quick restore day 1 sector 59")))
            if not ok or not os.path.exists(os.path.join(d, "QUICK.DGM")):
                errs.append(f"port quick restore={restore}: rc {r.returncode} {got} QUICK.DGM "
                            f"{os.path.exists(os.path.join(d, 'QUICK.DGM'))} {r.stderr[-200:]}")
    return errs


def port_pay(out):
    """#43 slice 3 part: Postie (70) hired on a new game (funds 19200), day 1 in sector 60 to its end (key C), the
    morning of day 2: he is still merc 0 (DGGREED.DAT: no run-off) and the morning took his salary 260 and the
    natives' 280 (OFFICE.SAV balance 18660). The morning OFFICE.SAV has its OFFICE.DGM and no stale DAY.DGM."""
    import subprocess
    import tempfile
    from savefile import Save
    from jatypes import Types
    new = ["menu 240 52 0", "menu 240 52 1", "menu 240 52 0", "menu 10 10 0 0,80", "menu 180 122 0 0,72",
           "menu 180 102 0 13", "menu 160 110 0", "menu 160 110 1", "menu 160 110 0"]
    press = lambda m, x, y: [f"{m} {x} {y} 0", f"{m} {x} {y} 1", f"{m} {x} {y} 0"]  # noqa: E731
    lines = (new + press("office", 170, 118) + ["aim 100 150 0 0,75"] * 7 + press("aim", 30, 40) * 2
             + ["aim 20 185 1", "aim 20 185 0", "aim 220 100 1", "aim 220 100 0", "aim 220 100 1", "aim 220 100 0"]
             + press("office", 50, 142) + ["day", "map 59 0 1", "start 1 1", "start 1 1", "wait 1", "wait 40",
                                           "key C", "wait 2880", "key C", "wait 2880", "day"])
    exe = os.path.join(RE, "port", "ja1front", "target", "release", "ja1-port")
    with tempfile.TemporaryDirectory() as d:
        script = os.path.join(d, "pay.txt")
        with open(script, "w") as f:
            f.write("\n".join(lines) + "\n")
        r = subprocess.run([exe, os.path.join(RE, "rom", "JA1.gog"), os.path.join(out, "JA.EXE"), "--script", "menu",
                            "1", script, os.path.join(d, "w.bin")], capture_output=True, text=True, timeout=300,
                           env=dict(os.environ, JA1_DG_MERCS="1", JA1_SAVE_DIR=d, JA1_SEED="1"))
        got = [x for x in r.stdout.splitlines() if x.startswith(("verdict", "day morning 0"))]
        files = sorted(x for x in os.listdir(d) if x.endswith((".SAV", ".DGM")))
        if r.returncode or got != ["verdict 0 rating FAIR", "day morning 0 day 2"] or files != ["OFFICE.DGM", "OFFICE.SAV"]:
            return [f"port pay: rc {r.returncode} {got} {files} {r.stderr[-200:]}"]
        t, rd = Types(), Save(open(os.path.join(d, "OFFICE.SAV"), "rb").read()).reader()
        s0 = t.view(rd, "g_soldiers")[0]
        got = (s0.profileId, s0.inCurSector, t.view(rd, "g_balance"))
        if got != (70, 1, 18660):
            return [f"port pay: merc 0 profile, in sector, balance {got} want (70, 1, 18660)"]
    return []


def port_fight(out, P, c):
    """#43 slice 3 part: a fight with Postie (70). build/DAY_fight48d.SAV (sector 48, combat, 4 enemies) with merc 0's
    record made Postie (profileId, nickname from his NEWPROF record): the sector entry loads his face, he spots enemy 43
    with his own BAD cry (SNDS/70), shoots it 3 times (smoke_play step_shoot) and hits; the end picture shows his FACES.PCX
    cell 70 in the strip (best place in the top left 40 x 40: 600+ of the 812 cell pixels, eye strip and AP number
    cover the rest; Grunty's face matches 19). Mod off refuses that save."""
    import subprocess
    import tempfile
    save = os.path.join(RE, "build", "DAY_fight48d.SAV")
    if not os.path.exists(save):
        return [f"port fight: {save} missing"]
    lines = ["key Alt+1", "rclick 1537", "click 1537", "click 1537", "wait 200", "click 1537", "click 1537", "wait 200",
             "click 1537", "click 1537", "wait 200"]
    exe = os.path.join(RE, "port", "ja1front", "target", "release", "ja1-port")
    errs = []
    with tempfile.TemporaryDirectory() as d:
        b = bytearray(open(save, "rb").read())
        o = 0x1C                                   # day save: soldier records from 0x1C (savefile.py)
        b[o + 0x16E:o + 0x177] = P[90 * 70:90 * 70 + 9]
        b[o + 0x179] = 70
        f = os.path.join(d, "F.SAV")
        open(f, "wb").write(b)
        script = os.path.join(d, "s.txt")
        with open(script, "w") as fh:
            fh.write("\n".join(lines) + "\n")
        for on in ("1", "0"):
            pic = os.path.join(d, "end.png")
            r = subprocess.run([exe, os.path.join(RE, "rom", "JA1.gog"), os.path.join(out, "JA.EXE"), "--script", f, "1",
                                script, os.path.join(d, "w.bin")], capture_output=True, text=True, timeout=300,
                               env=dict(os.environ, JA1_DG_MERCS=on, JA1_SAVE_DIR=d, JA1_SCREEN_PNG=pic))
            if on == "0":
                if r.returncode == 0:
                    errs.append("port fight mod off: the save with Postie in slot 0 loaded")
                continue
            sol = {int(x.split()[1]): [int(v) for v in x.split()[3::2]] for x in r.stdout.splitlines() if x.startswith("slot ")}
            cry = "spotted cry profile 70 BAD" in r.stderr
            heard = any(x.startswith("msgbox Postie hears") for x in r.stdout.splitlines())
            if r.returncode or not cry or not heard or sol.get(0, [0, 0, 99])[2] >= 21 or sol.get(43, [0, 99])[1] >= 67:
                errs.append(f"port fight: rc {r.returncode} cry {cry} message {heard} merc 0 {sol.get(0)} enemy 43 "
                            f"{sol.get(43)} {r.stderr[-200:]}")
            elif face_match(pic, c, 70) < 600:
                errs.append(f"port fight: strip face 0 matches FACES.PCX cell 70 in {face_match(pic, c, 70)} of 812 pixels")
    return errs


def face_match(pic, c, n):
    """Pixels of FACES.PCX cell n (28 x 29, the converted sheet) equal to the paletted PNG at the best place in the top
    left 40 x 40 (the strip face of merc 0)."""
    sys.path.insert(0, os.path.join(RE, "validate"))
    from smoke_play import read_png
    if not os.path.exists(pic):
        return 0
    _, h, rows = read_png(pic)
    cx, cy = 28 * (n % 11), 29 * (n // 11)
    cell = [[c.sheet[(cy + r) * 320 + cx + k] for k in range(28)] for r in range(29)]
    return max(sum(rows[y + r][x + k][0] == cell[r][k] for r in range(29) for k in range(28) if y + r < h)
               for y in range(40) for x in range(40))


def port_fire(out):
    """#43 slice 3 part: Postie (70) hired on a new game, Sleep, the morning island map: the assignment screen, his
    face pressed and moved to FIRE (gate_quests.fire), Y: he leaves as an A.I.M. merc (his AIM quote 9), not as a
    native (no quote)."""
    import subprocess
    import tempfile
    new = ["menu 240 52 0", "menu 240 52 1", "menu 240 52 0", "menu 10 10 0 0,80", "menu 180 122 0 0,72",
           "menu 180 102 0 13", "menu 160 110 0", "menu 160 110 1", "menu 160 110 0"]
    press = lambda m, x, y: [f"{m} {x} {y} 0", f"{m} {x} {y} 1", f"{m} {x} {y} 0"]  # noqa: E731
    lines = (new + press("office", 170, 118) + ["aim 100 150 0 0,75"] * 7 + press("aim", 30, 40) * 2
             + ["aim 20 185 1", "aim 20 185 0", "aim 220 100 1", "aim 220 100 0", "aim 220 100 1", "aim 220 100 0"]
             + press("office", 50, 142) + ["day", "amap 30 184 1", "amap 30 184 0", "wait 5", "amap 20 10 1",
                                           "amap 20 65 1", "amap 20 65 0", "wait 5", "amap key 89", "wait 5",
                                           "amap key 13", "wait 5"])
    exe = os.path.join(RE, "port", "ja1front", "target", "release", "ja1-port")
    with tempfile.TemporaryDirectory() as d:
        script = os.path.join(d, "fire.txt")
        with open(script, "w") as f:
            f.write("\n".join(lines) + "\n")
        r = subprocess.run([exe, os.path.join(RE, "rom", "JA1.gog"), os.path.join(out, "JA.EXE"), "--script", "menu",
                            "1", script, os.path.join(d, "w.bin")], capture_output=True, text=True, timeout=300,
                           env=dict(os.environ, JA1_DG_MERCS="1", JA1_SAVE_DIR=d, JA1_SEED="1"))
        got = [x for x in r.stderr.splitlines() if x.startswith("fired merc")]
        if r.returncode or got != ["fired merc (profile 70) says AIM quote 9"]:
            return [f"port fire mod on: rc {r.returncode} {got} {r.stderr[-200:]}"]
    return []


def port_grid(out, c, png=None):
    """#42 + #43: the A.I.M. grid (JA1_AIM_BROWSER=1) with the mod on lists 70 mercs (0..59 + 67..76); sorted by
    NUMBER, page 3 holds 48..59 in cells 0..11 and the mod mercs 67..76 in cells 12..21, each cell = its FACES.PCX
    cell (a dark face when away, so at least 8 of 10 exact). Mod off the grid lists 60."""
    import subprocess
    import tempfile
    sys.path.insert(0, os.path.join(RE, "validate"))
    from gate_aim import read_png
    new = ["menu 240 52 0", "menu 240 52 1", "menu 240 52 0", "menu 10 10 0 0,80", "menu 180 122 0 0,72",
           "menu 180 102 0 13", "menu 160 110 0", "menu 160 110 1", "menu 160 110 0"]
    press = lambda m, x, y: [f"{m} {x} {y} 0", f"{m} {x} {y} 1", f"{m} {x} {y} 0"]  # noqa: E731
    lines = (new + press("office", 170, 118) + ["aim 100 150 0"] + press("aim", 77, 185) + press("aim", 80, 66)
             + press("aim", 210, 185) * 2 + ["aim 300 150 0", "day"])
    errs = []
    exe = os.path.join(RE, "port", "ja1front", "target", "release", "ja1-port")
    with tempfile.TemporaryDirectory() as d:
        script = os.path.join(d, "grid.txt")
        with open(script, "w") as f:
            f.write("\n".join(lines) + "\n")
        for dg, n in (("1", 69), ("0", 60)):
            pic = (png or os.path.join(d, "grid.png")).replace(".png", f"_{dg}.png")
            r = subprocess.run([exe, os.path.join(RE, "rom", "JA1.gog"), os.path.join(out, "JA.EXE"), "--script", "menu",
                                "1", script, os.path.join(d, "w.bin")], capture_output=True, text=True, timeout=300,
                               env=dict(os.environ, JA1_DG_MERCS=dg, JA1_AIM_BROWSER="1", JA1_SAVE_DIR=d, JA1_SEED="1",
                                        JA1_AIM_PNG=pic))
            g = [x for x in r.stdout.splitlines() if x.startswith(("aim grid sort", "aim grid page"))]
            want = [f"aim grid sort 0 desc 0 filter 0 page 0 count {n}", "aim grid page 1", "aim grid page 2"]
            if r.returncode or g[-3:] != want:
                errs.append(f"port grid mod {dg}: rc {r.returncode} {g[-3:]} want {want} {r.stderr[-200:]}")
                continue
            if dg != "1":
                continue
            _, _, rows = read_png(pic)
            same = 0
            for k, p in enumerate(MERCS):
                j = 12 + k
                fx, fy = 4 + 38 * (j % 6) + 5, 16 + 38 * (j // 6) + 1
                same += all(rows[fy + y][fx + x][0] == c.sheet[(29 * (p // 11) + y) * 320 + 28 * (p % 11) + x]
                            for y in range(25) for x in range(28))
            if same < 7:
                errs.append(f"port grid mod on: {same} of 9 mod faces on page 3 equal FACES.PCX")
    return errs


def trip_probe(out, d, mode):
    import ctypes
    lib = ctypes.CDLL(os.path.join(RE, "port", "ja1front", "target", "release", "libja1front.so"))
    iso = os.path.join(RE, "rom", "JA1.gog").encode()
    exe = os.path.join(out, "JA.EXE").encode()
    if mode == 8:
        buf = ctypes.create_string_buffer(60 * 33 * 5)
        rc = lib.ja1f_dg_trip(iso, exe, d.encode(), 7, buf)
        print(rc, buf.raw.hex())
        return
    if mode == 10:
        buf = ctypes.create_string_buffer(60 * 29 * 5)
        rc = lib.ja1f_dg_trip(iso, exe, d.encode(), 8, buf)
        print(rc, buf.raw.hex())
        return
    if mode == 9:
        # dg_voices combat voices: FNV-1a of each merc's 4 barks (tactical bank, voice_probe kind 3) and 5 cries (op 100,
        # kind 1), as the port loads them; -1 = none
        buf = ctypes.create_string_buffer(1 << 20)
        fnv = lambda b: functools.reduce(lambda h, x: ((h ^ x) * 0x01000193) & 0xFFFFFFFF, b, 0x811C9DC5)  # noqa: E731
        out_ = []
        for n in range(60):
            for kind, b in [(3, k) for k in range(4)] + [(1, k) for k in range(5)]:
                r = lib.ja1f_voice(iso, exe, kind, n, b, buf, 1 << 20)
                out_.append(str(fnv(buf.raw[:r]) if r >= 0 else -1))
        print(" ".join(out_))
        return
    if mode == 7:
        # name samples (sound::name_voice): Gary (1) says Jimmy (5), Postie (70), Spam (76)
        buf = ctypes.create_string_buffer(1 << 20)
        print(" ".join(str(lib.ja1f_voice(iso, exe, 0, 1, m, buf, 1 << 20)) for m in (5, 70, 76)))
        return
    buf = ctypes.create_string_buffer(1800)
    rc = lib.ja1f_dg_trip(iso, exe, d.encode(), mode, buf)
    print(rc, buf.raw[:900].hex(), buf.raw[900:].hex())


def face_probe(out, ids=None):
    """ids None: face row 0 of the mod mercs; else the 25 face rows of each id in `ids` (dg_faces check)."""
    import ctypes
    lib = ctypes.CDLL(os.path.join(RE, "port", "ja1front", "target", "release", "libja1front.so"))
    iso = os.path.join(RE, "rom", "JA1.gog").encode()
    exe = os.path.join(out, "JA.EXE").encode()
    for n in ids or MERCS:
        buf, eye = ctypes.create_string_buffer(1024), ctypes.c_uint8(0)
        rc = lib.ja1f_face(iso, exe, n, 0, buf, ctypes.byref(eye))
        rows = range(1) if ids is None else range(25)
        px = b"".join(buf.raw[(2 + r) * 32 + 2:(2 + r) * 32 + 30] for r in rows)
        print(f"{n}:{rc}:{eye.value}:{px.hex()}" if rc == 0 else f"{n}:{rc}")


def main():
    a = sys.argv[1:]
    if a[:1] == ["--check"]:
        sys.exit(check())
    if a[:1] == ["--trip"]:
        trip_probe(a[1], a[2], int(a[3]))
        return
    if a[:1] == ["--face"]:
        face_probe(a[1], [int(x) for x in a[2].split(",")] if len(a) > 2 else None)
        return
    if a[:1] == ["--find-dg"]:                    # dgconvert.sh: is a DG install there (else unpack the installer)
        base = a[a.index("--base") + 1] if "--base" in a else os.getcwd()
        hit = [scan(f, d, ["jadg.gog", "DG.EXE"]) for f, d in search_roots(base, GOG_DG)]
        print(next((h for h in hit if h), ""))
        sys.exit(0 if any(hit) else 1)
    if "--install" in a or "--remove" in a:
        base = a[a.index("--base") + 1] if "--base" in a else os.getcwd()
        ja = find_install(base, GOG_JA, ["JA1.gog", "JA.EXE"], a[a.index("--ja") + 1] if "--ja" in a else None)
        if "--remove" in a:
            with locked(ja):
                sys.exit(remove(ja))
        dg = find_install(base, GOG_DG, ["jadg.gog", "DG.EXE"], a[a.index("--dg") + 1] if "--dg" in a else None)
        with locked(ja):
            sys.exit(install(ja, dg))
    if not a or a[0].startswith("-"):
        print(__doc__)
        sys.exit(2)
    game = a[a.index("--game") + 1] if "--game" in a else GAME
    dg = a[a.index("--dg") + 1] if "--dg" in a else DG
    if os.path.exists(a[0]) and os.listdir(a[0]):
        print(f"{a[0]} is not empty: give a new folder")
        sys.exit(2)
    c = Conv(game, dg)
    files = c.build(a[0])
    for k, n in enumerate(NEW):
        if n == EMPTY:
            continue
        r = files["EDT/NEWPROF.EDT"][90 * n:90 * (n + 1)]
        print(n, r[:10].split(b"\0")[0].decode("latin-1"), "salary", struct.unpack_from("<H", r, 0x28)[0],
              "raise bytes from", c.templates[n], "eye row", c.eyes[k][0])
    print(len(files), "files ->", a[0])


if __name__ == "__main__":
    main()
