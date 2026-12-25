#!/usr/bin/env python3
"""Fail when HEAD changes the package's sources without a version bump.

Usage: check-version-bump.py BASE

BASE is the branch a pull request targets, e.g. `origin/master`. If any
path in PACKAGE_SOURCES differs between HEAD and its merge base with
BASE, the `changeNumber` in HEAD's version.nix must be greater than the
one in BASE's version.nix as it is now, not at the merge base. A BASE
without version.nix counts as change number 0.

The result is only as current as the BASE tip it ran against. Two
branches that bump to the same number make identical edits, which git
merges cleanly (swl's merge driver, too, takes two identical bumps as
one), and the forge does not re-run a pull request's check when its
target moves; so a green result goes stale once BASE moves. A pull
request whose target moved must be rebased, or have this check re-run,
before it is merged.

Runs git in the current directory and changes nothing.
"""

import re
import subprocess
import sys

# The package's source fileset in nix/_packages/zwanenzang.nix; keep the
# two lists the same.
PACKAGE_SOURCES = [
    "Cargo.toml",
    "Cargo.lock",
    "build.rs",
    "docs/agent-hooks",
    "site",
    "src",
    "tests",
]

VERSION_FILE = "version.nix"

# One `changeNumber = N;` on a line of its own, as swl's merge driver
# parses it.
CHANGE_NUMBER = re.compile(r"^\s*changeNumber\s*=\s*([0-9]+)\s*;\s*$", re.MULTILINE)


def git(*args):
    return subprocess.run(
        ["git", *args], check=True, capture_output=True, text=True
    ).stdout


def change_number(rev):
    """The changeNumber of version.nix at `rev`, 0 when it has none."""
    shown = subprocess.run(
        ["git", "show", f"{rev}:{VERSION_FILE}"], capture_output=True, text=True
    )
    if shown.returncode != 0:
        if git("ls-tree", "--name-only", rev, "--", VERSION_FILE).strip():
            raise SystemExit(f"cannot read {rev}:{VERSION_FILE}: {shown.stderr.strip()}")
        return 0
    found = CHANGE_NUMBER.findall(shown.stdout)
    if len(found) != 1:
        raise SystemExit(
            f"{rev}:{VERSION_FILE} must set changeNumber once, on a line of its own"
        )
    return int(found[0])


def main(argv):
    if len(argv) != 2:
        raise SystemExit(__doc__.split("\n\n")[1])
    base = argv[1]
    merge_base = git("merge-base", base, "HEAD").strip()
    changed = git("diff", "--name-only", merge_base, "HEAD", "--", *PACKAGE_SOURCES).splitlines()
    if not changed:
        print(f"no package sources changed since {base}; no bump needed")
        return 0
    head, target = change_number("HEAD"), change_number(base)
    if head > target:
        print(f"package sources changed; changeNumber {head} is above {base}'s {target}")
        return 0
    print(
        f"package sources changed but changeNumber {head} is not above {base}'s {target};"
        f" bump changeNumber and changeTimestamp in {VERSION_FILE}. Changed:",
        *changed,
        sep="\n  ",
        file=sys.stderr,
    )
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
