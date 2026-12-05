#!/usr/bin/env python3
"""Fix relative Markdown links when a page moves.

  md_links.py rebase FILE FROM_DIR
      FILE now lives in its own folder but its links were written for FROM_DIR (both repo-relative).
      Rewrites each relative link so it points at the same repo path from FILE's folder.
      Use it after the ja1-re README is copied to docs/README-dev.md (links written for the repo root):
        scripts/md_links.py rebase docs/README-dev.md .

  md_links.py package SRC OUT REF PACKED...
      SRC = repo page, OUT = its copy in a release folder. PACKED = "repo/path=name" pairs for the files
      that sit next to OUT in the package. A link to a packed file becomes the packed name; any other
      relative link becomes a GitHub URL at REF (tag or branch), so it works outside the repo.
"""
import os
import posixpath
import re
import sys

REPO_URL = "https://github.com/onehalf/ja1-port"
LINK = re.compile(r"(!?)\[([^\]]*)\]\(([^)\s]+)\)")
IMAGE_EXT = (".png", ".jpg", ".jpeg", ".gif", ".webp")


def is_relative(target):
    return not (target.startswith("#") or "://" in target or target.startswith("mailto:"))


def split_anchor(target):
    path, _, anchor = target.partition("#")
    return path, ("#" + anchor if anchor else "")


def repo_path(page_dir, target_path):
    return posixpath.normpath(posixpath.join(page_dir, target_path))


def rebase(file, from_dir):
    page_dir = posixpath.dirname(posixpath.normpath(file)) or "."
    text = open(file, encoding="utf-8").read()

    def fix(m):
        bang, label, target = m.groups()
        if not is_relative(target):
            return m.group(0)
        path, anchor = split_anchor(target)
        if not path:
            return m.group(0)
        new = posixpath.relpath(repo_path(from_dir, path), page_dir)
        return f"{bang}[{label}]({new}{anchor})"

    open(file, "w", encoding="utf-8").write(LINK.sub(fix, text))


def package(src, out, ref, packed_pairs):
    packed = dict(p.split("=", 1) for p in packed_pairs)
    page_dir = posixpath.dirname(posixpath.normpath(src)) or "."
    text = open(src, encoding="utf-8").read()

    def fix(m):
        bang, label, target = m.groups()
        if not is_relative(target):
            return m.group(0)
        path, anchor = split_anchor(target)
        if not path:
            return m.group(0)
        rp = repo_path(page_dir, path)
        if rp in packed:
            return f"{bang}[{label}]({packed[rp]}{anchor})"
        if bang and rp.lower().endswith(IMAGE_EXT):
            url = f"https://raw.githubusercontent.com/onehalf/ja1-port/{ref}/{rp}"
        else:
            kind = "tree" if os.path.isdir(rp) else "blob"
            url = f"{REPO_URL}/{kind}/{ref}/{rp}" if rp != "." else f"{REPO_URL}/tree/{ref}"
        return f"{bang}[{label}]({url}{anchor})"

    open(out, "w", encoding="utf-8").write(LINK.sub(fix, text))


def main(argv):
    if len(argv) >= 3 and argv[0] == "rebase":
        rebase(argv[1], argv[2])
    elif len(argv) >= 4 and argv[0] == "package":
        package(argv[1], argv[2], argv[3], argv[4:])
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
