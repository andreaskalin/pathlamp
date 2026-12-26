#!/usr/bin/env bash
# Whether an earlier CI run of this commit has passed: exit 0 when one has.
# Any other exit means no, or not known (GitHub gave an error, or an answer
# that makes no sense), and then everything is to run.
#
# The gate of .github/workflows/ci.yml asks this on the daily run. It needs
# `gh` with a GH_TOKEN that may read the runs, `jq`, and in the environment
# GITHUB_REPOSITORY, GITHUB_SHA, GITHUB_RUN_ID (GitHub sets them) and
# REQUIRED, the names of the jobs that must have passed, with one space
# between them.
#
# The jobs are judged, not the run: a run whose jobs were all skipped is a
# success to GitHub, and one that got no arm64 Mac is not. So a run that
# still waits for that Mac counts too, when the required jobs have passed.
set -euo pipefail

if [ -z "${REQUIRED// /}" ]; then
    echo "passed-before: REQUIRED names no job" >&2
    exit 2
fi

api() {
    gh api "repos/$GITHUB_REPOSITORY/actions/$1"
}

# A pull request's run tests the commit merged with `main`, not the commit.
runs=$(api "workflows/ci.yml/runs?head_sha=$GITHUB_SHA&per_page=100")
ids=$(jq -er '
    [.workflow_runs[]
     | select(.head_sha == env.GITHUB_SHA)
     | select(.event == ("schedule", "push", "workflow_dispatch"))
     | .id | tostring | select(. != env.GITHUB_RUN_ID)]
    | join(" ")' <<<"$runs")

for id in $ids; do
    jobs=''
    seen=0
    page=1
    while :; do
        answer=$(api "runs/$id/jobs?filter=latest&per_page=100&page=$page")
        total=$(jq -e '.total_count | numbers' <<<"$answer")
        count=$(jq -e '.jobs | arrays | length' <<<"$answer")
        jobs+=$(jq -c '.jobs[] | {name, conclusion}' <<<"$answer")$'\n'
        seen=$((seen + count))
        if [ "$seen" -ge "$total" ]; then break; fi
        if [ "$count" -eq 0 ]; then
            echo "passed-before: run $id has $total jobs, GitHub listed $seen" >&2
            exit 2
        fi
        page=$((page + 1))
    done
    if jq -es '
        . as $jobs
        | all(env.REQUIRED | split(" ")[];
              . as $name
              | [$jobs[] | select(.name == $name) | .conclusion]
              | length > 0 and all(. == "success"))' <<<"$jobs" >/dev/null; then
        echo "passed-before: $GITHUB_SHA passed in run $id"
        exit 0
    fi
done
echo "passed-before: no run in which $GITHUB_SHA passed"
exit 1
