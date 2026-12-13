{ ... }:
{
  perSystem =
    { pkgs, ... }:
    {
      # ci.yaml (master) and pr.yaml (pull requests) declare the same job ids,
      # apart from pr.yaml's pull-request-only jobs listed here.
      checks.ci-workflow-jobs =
        pkgs.runCommand "zwanenzang-ci-workflow-jobs"
          {
            nativeBuildInputs = [ pkgs.yq-go ];
            prOnlyJobs = [ "version-bump" ];
          }
          ''
            jobs() { yq '.jobs | keys | .[]' "$1" | sort; }
            jobs ${../.forgejo/workflows/ci.yaml} > ci
            jobs ${../.forgejo/workflows/pr.yaml} > pr
            printf '%s\n' $prOnlyJobs | sort > pr-only
            missing=$(comm -23 pr-only pr)
            if [ -n "$missing" ]; then
              echo "pr.yaml lacks the pull-request-only jobs:" $missing >&2
              exit 1
            fi
            if ! comm -23 pr pr-only | diff ci -; then
              echo "ci.yaml (<) and pr.yaml (>) declare different job ids" >&2
              exit 1
            fi
            touch $out
          '';
    };
}
