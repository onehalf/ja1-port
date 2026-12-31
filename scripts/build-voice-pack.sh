#!/bin/sh
# The optional voice pack of the setup row "More barks": dist/ja1-port-voices-VERSION.zip (+ .sha256).
#   scripts/build-voice-pack.sh [SRC]
# SRC holds one Sir-tech archive per merc profile (file name = profile number), only the approved takes.
# Default SRC = $JA1_VOICES_SRC, else ~/projects/voice-lab/output/casts/ja1-barks/packs/mixed.
# VERSION = $VOICES_VERSION, else "v1".
#
# The zip holds one folder, BARKS/, so the player unzips it into the folder of ja1-port and nothing else lands there.
# The port also finds BARKS/ in the game folder or one folder under the program (an "Extract All" subfolder).
# The pack is not in git (a zip of about 25 MB) and has its own release tag, pack-voices-VERSION (not v*, so
# release.yml does not run). Publish it by hand:
#   ONLY after the maintainer approved the voices and said "publish the voice pack":
#   gh release create pack-voices-v1 dist/ja1-port-voices-v1.zip dist/ja1-port-voices-v1.zip.sha256 \
#     --title "Voice pack v1 (optional)" --notes-file build/ja1-port-voices-v1/BARKS/README.txt --latest=false
# Then set VERSION and SHA256 of the step "Voice pack" in .github/workflows/release.yml: each game release carries the zip.
set -e
cd "$(dirname "$0")/.."
SRC=${1:-${JA1_VOICES_SRC:-$HOME/projects/voice-lab/output/casts/ja1-barks/packs/mixed}}
VERSION=${VOICES_VERSION:-v1}
N=ja1-port-voices-$VERSION
OUT=build/$N
[ -d "$SRC" ] || { echo "build-voice-pack: no folder $SRC" >&2; exit 1; }
rm -rf "$OUT"; mkdir -p "$OUT/BARKS" dist
# Only the archives (file name = profile number 0..255).
for f in "$SRC"/*; do
  b=$(basename "$f")
  case $b in *[!0-9]*|'') continue;; esac
  if [ -f "$f" ] && [ "$b" -le 255 ]; then cp "$f" "$OUT/BARKS/$b"; fi
done
cp scripts/voice-pack-README.txt "$OUT/BARKS/README.txt"
sed -i "s/@VERSION@/$VERSION/g" "$OUT/BARKS/README.txt"

# Check every archive (Sir-tech layout, the same as the port's dgconvert::arc_read) and write a sorted, fixed-time zip.
python3 - "$OUT" "dist/$N.zip" <<'EOF'
import os, struct, sys, zipfile
out, dst = sys.argv[1:3]
total = 0
d = os.path.join(out, "BARKS")
files = sorted((f for f in os.listdir(d) if f.isdigit()), key=int)
if not files:
    sys.exit("build-voice-pack: no archives")
for f in files:
    b = open(os.path.join(d, f), "rb").read()
    cap, count = struct.unpack_from("<II", b, 0x10)
    if count < 2 or count > cap or len(b) < cap * 0x20:
        sys.exit(f"build-voice-pack: {f}: not a Sir-tech archive")
    for i in range(1, count):
        off, size = struct.unpack_from("<II", b, i * 0x20 + 0x10)
        if off + size > len(b):
            sys.exit(f"build-voice-pack: {f}: member {i} past the end")
        name = b[i * 0x20:i * 0x20 + 0x10].split(b"\0")[0].decode("latin1").upper()
        if name.endswith(".W"):         # the weight of a line, not a bark
            if size != 1 or not 1 <= b[off] <= 9:
                sys.exit(f"build-voice-pack: {f}: bad weight {name}")
        else:
            total += 1
print(f"{len(files)} mercs")
names = []
for root, _, fs in os.walk(out):
    names += [os.path.join(root, f) for f in fs]
with zipfile.ZipFile(dst, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
    for path in sorted(names):
        zi = zipfile.ZipInfo(os.path.relpath(path, out).replace(os.sep, "/"), (2026, 1, 1, 0, 0, 0))
        zi.compress_type, zi.external_attr = zipfile.ZIP_DEFLATED, 0o644 << 16
        z.writestr(zi, open(path, "rb").read())
print(f"{total} barks")
EOF
(cd dist && sha256sum "$N.zip" > "$N.zip.sha256")
echo "dist/$N.zip ($(du -h "dist/$N.zip" | cut -f1))"
