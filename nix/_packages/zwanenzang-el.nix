# The Emacs client, for any Emacs package set (it needs Emacs 31).
# `zwanenzang` is the CLI whose store path becomes the default of
# `zwanenzang-program`.
{
  lib,
  trivialBuild,
  org-ql,
  zwanenzang,
  # Not `git`: in an Emacs package set that is the elisp package of that
  # name.
  gitMinimal,
}:
let
  # The ERT files that stay in-process: stand-in programs or an intercepted
  # process-file instead of the CLI, and at most a scratch git repository.
  # The others, which drive the real CLI and git, are checks.zwanenzang-el.
  inProcessTests = [
    "zwanenzang-test"
    "zwanenzang-pull-test"
    "zwanenzang-push-test"
    "zwanenzang-dependency-test"
    "zwanenzang-tramp-test"
    "zwanenzang-branches-test"
    "zwanenzang-queue-test"
    "zwanenzang-archive-test"
  ];
in
trivialBuild {
  pname = "zwanenzang";
  inherit (zwanenzang) version;
  src = lib.fileset.toSource {
    root = ../../emacs;
    fileset = lib.fileset.unions (
      [
        ../../emacs/zwanenzang.el
        ../../emacs/zwanenzang-queue.el
        ../../emacs/test/zwanenzang-test-helpers.el
        ../../emacs/test/gitconfig
      ]
      ++ map (name: ../../emacs/test + "/${name}.el") inProcessTests
    );
  };
  postPatch = ''
    substituteInPlace zwanenzang.el --replace-fail \
      '(defcustom zwanenzang-program "zwanenzang"' \
      '(defcustom zwanenzang-program "${lib.getExe zwanenzang}"'
  '';
  packageRequires = [ org-ql ];
  turnCompilationWarningToError = true;

  doCheck = true;
  nativeCheckInputs = [ gitMinimal ];
  checkPhase = ''
    runHook preCheck
    HOME="$TMPDIR" emacs --batch -Q -l package -f package-initialize -L . -L test -l ert \
      ${lib.concatMapStringsSep " " (name: "-l ${name}") inProcessTests} \
      -f ert-run-tests-batch-and-exit
    runHook postCheck
  '';

  passthru.cli = zwanenzang;
}
