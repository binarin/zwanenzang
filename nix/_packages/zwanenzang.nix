# The CLI, in callPackage form so the flake's packages and its overlay
# build it the same way: a wrapper around the compiled program
# (`passthru.unwrapped`) that sets the change number and time of
# version.nix, which `--version` prints. Nothing comes from the commit, so
# a commit outside the source fileset leaves both store paths as they are,
# and a bump rebuilds only the wrapper. `passthru.versionLine` is the line
# `--version` should print, for the installed-command check.
{
  lib,
  rustPlatform,
  runCommand,
  git,
  makeWrapper,
}:
let
  cargoToml = builtins.fromTOML (builtins.readFile ../../Cargo.toml);
  inherit (cargoToml.package) version;
  change =
    let
      v = import ../../version.nix;
    in
    assert lib.assertMsg (
      lib.isInt v.changeNumber && v.changeNumber > 0
    ) "version.nix: changeNumber must be a positive integer";
    assert lib.assertMsg (
      builtins.match "[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z" v.changeTimestamp != null
    ) "version.nix: changeTimestamp must be YYYY-MM-DDTHH:MM:SSZ (UTC)";
    {
      number = toString v.changeNumber;
      timestamp = v.changeTimestamp;
    };
  unwrapped = rustPlatform.buildRustPackage {
    pname = "zwanenzang-unwrapped";
    inherit version;
    src = lib.fileset.toSource {
      root = ../..;
      # scripts/check-version-bump.py lists the same paths: a change to any
      # of them needs a version bump.
      fileset = lib.fileset.unions [
        ../../Cargo.toml
        ../../Cargo.lock
        ../../build.rs
        # Bundled into the executable for `agent-hooks show-document`.
        ../../docs/agent-hooks
        # The page `render` writes, embedded with include_str!.
        ../../site
        ../../src
        ../../tests
      ];
    };
    cargoLock.lockFile = ../../Cargo.lock;
    # The build runs the unit tests (the library's and the binary's);
    # checks.zwanenzang runs the integration tests in tests/.
    cargoTestFlags = [
      "--lib"
      "--bins"
    ];
    # Every write commits and syncs through the git binary, and the
    # tests drive real repositories.
    nativeCheckInputs = [ git ];
    # The unit tests run the library's gits in this environment; give them
    # the configuration the integration tests pass explicitly, without
    # automatic maintenance (see the file).
    preCheck = ''
      export GIT_CONFIG_GLOBAL=$PWD/tests/fixtures/gitconfig
      test -f "$GIT_CONFIG_GLOBAL"
    '';
    meta.mainProgram = "zwanenzang";
  };
in
runCommand "zwanenzang-${version}"
  {
    nativeBuildInputs = [ makeWrapper ];
    inherit version;
    passthru = {
      inherit unwrapped;
      versionLine = "zwanenzang change ${change.number} (${change.timestamp})";
    };
    meta.mainProgram = "zwanenzang";
  }
  # A git on the caller's PATH is used first; this one is the fallback.
  ''
    makeWrapper ${lib.getExe unwrapped} $out/bin/zwanenzang \
      --suffix PATH : ${lib.makeBinPath [ git ]} \
      --set ZWANENZANG_CHANGE_NUMBER ${lib.escapeShellArg change.number} \
      --set ZWANENZANG_CHANGE_TIMESTAMP ${lib.escapeShellArg change.timestamp}
    ln -s zwanenzang $out/bin/zz
  ''
