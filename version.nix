# zwanenzang's version, which `zz --version` prints. The package's wrapper
# (nix/_packages/zwanenzang.nix) passes it to the program at run time.
#
# Bump it by hand in every change that alters the CLI's user-visible
# behaviour or the package's source fileset: changeNumber one higher,
# changeTimestamp the current time in UTC (`date -u +%Y-%m-%dT%H:%M:%SZ`).
# CI fails a pull request that changes the fileset without raising
# changeNumber above the target branch's (scripts/check-version-bump.py).
# Where git has swl's `swl-version` merge driver (.gitattributes), a merge
# or rebase with a bump on both sides resolves itself: the larger
# changeNumber plus one and the later changeTimestamp. Otherwise resolve it
# by hand the same way. Keep both settings one per line; the driver and the
# check parse them.
{
  changeNumber = 1;
  changeTimestamp = "2026-12-25T14:00:36Z";
}
