{ ... }:
{
  perSystem =
    { pkgs, ... }:
    {
      # ci.yaml (master) and pr.yaml (pull requests) declare the same job ids.
      checks.ci-workflow-jobs =
        pkgs.runCommand "zwanenzang-ci-workflow-jobs"
          {
            nativeBuildInputs = [ pkgs.yq-go ];
          }
          ''
            jobs() { yq '.jobs | keys | .[]' "$1" | sort; }
            jobs ${../.forgejo/workflows/ci.yaml} > ci
            jobs ${../.forgejo/workflows/pr.yaml} > pr
            if ! diff ci pr; then
              echo "ci.yaml (<) and pr.yaml (>) declare different job ids" >&2
              exit 1
            fi
            touch $out
          '';
    };
}
