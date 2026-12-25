#!/bin/sh
# Turns the results of CI's `lane`, `skill`, `app` and `page` jobs into
# flightdeck's results file, a trew/results/v1 document on standard output.
# CI's `results` job runs it with each job's result, as GitHub Actions
# reports it in `needs`:
#
#   sh scripts/compliance-results.sh lane=success skill=success app=success page=success
#
# The shared lane's clippy and tests, in the `lane` job, judge the rules in
# `lane_rules`, with BASE-21 judged by the line-limit test and SVC-12 by the
# owners test in tests/standards.rs, and BASE-59 and BASE-60 by the lane's
# `debug profile` and `rebuild` steps, the `skill` job's skill check judges the rule in
# `skill_rules`, the `app` job's tests judge the rules in `app_rules`, and
# the `page` job's Biome lint, vitest tests and check of the generated
# schemas judge the rules in `page_rules`, so each rule takes its job's result. Both `lane` and `app`
# check the rules in `lane_and_app_rules`, so each of those passes only when
# both jobs did. SVC-3 is one of them: the lane's tests run the released
# shape check of tests/conventions.rs, and the `app` job runs the recorded
# replies of tests/replies.rs.
# KIT-1, KIT-3 and KIT-USE-1 have no lane check in full, so a review in
# standards.toml judges them. Each job in `gates`, which the required check
# `gate` needs, is the case `gates/<job>` of standards.toml's suite `gates`,
# printed last. `success` is `pass`, `failure` is `fail`, and `cancelled` and
# `skipped` are `not_run` with the code `flightdeck::lanes::<result>`. The
# script refuses an unknown job, an unknown result, and a job that is
# missing or given twice: it exits with 2, says why on standard error and
# prints nothing on standard output. Every string it prints is fixed, so it
# needs no JSON escaping.
set -eu

# The jobs whose results the script takes.
jobs="lane skill app page"

# The rules that each job checks, in the order printed. `lane` runs clippy,
# and `app` runs every test, with the ones that `lane` leaves out. A rule
# whose checks are clippy and those tests takes both jobs' results.
lane_rules="crumbkit/KIT-2 crumbkit/KIT-4 crumbkit/KIT-5 crumbkit/KIT-6
  crumbkit/KIT-7 crumbkit/KIT-8 crumbkit/KIT-9 crumbkit/KIT-PROC-1 crumbkit/KIT-USE-2
  rust-standards/BASE-21 rust-standards/BASE-59 rust-standards/BASE-60
  rust-standards/SVC-12"
skill_rules="crumbkit/KIT-SKILL-1"
lane_and_app_rules="rust-standards/BASE-5 rust-standards/BASE-24 rust-standards/BASE-50
  rust-standards/PROC-1 rust-standards/SVC-1 rust-standards/SVC-3"
app_rules="rust-standards/SVC-2 rust-standards/SVC-4 rust-standards/SVC-5
  typescript-standards/EMB-5"
page_rules="typescript-standards/BASE-7 typescript-standards/BASE-21"

# The cases of the suite `gates`, in the order printed.
gates="lane app page"

refuse() {
  echo "compliance-results: $1" >&2
  exit 2
}

# A result inherited from the environment would stand in for a missing
# argument, so only the arguments set them.
for job in $jobs; do
  unset "result_$job"
done

# Stores each job's result in the variable result_<job>.
for argument in "$@"; do
  job="${argument%%=*}"
  result="${argument#*=}"
  known=no
  for name in $jobs; do
    if [ "$job" = "$name" ]; then
      known=yes
    fi
  done
  if [ "$known" = no ]; then
    refuse "the job '$job' judges no rule or case; the jobs are: $jobs"
  fi
  if eval "[ -n \"\${result_$job+set}\" ]"; then
    refuse "the job '$job' is given twice"
  fi
  case "$result" in
    success | failure | cancelled | skipped) ;;
    *) refuse "the job '$job' has the result '$result'; a result is success, failure, cancelled or skipped" ;;
  esac
  eval "result_$job=\$result"
done

for job in $jobs; do
  if eval "[ -z \"\${result_$job+set}\" ]"; then
    refuse "the job '$job' has no result; give $job=<result>"
  fi
done

entries=""

# Appends the entry of the rule or case $1 that the jobs in $2 judge. It
# passes only when every one of them succeeded. A job that failed decides
# the entry, and then the first one that did not finish.
add() {
  judge=""
  result=success
  for job in $2; do
    eval "given=\$result_$job"
    case "$given:$result" in
      success:* | *:failure) ;;
      failure:* | *:success)
        judge="$job"
        result="$given"
        ;;
    esac
  done
  case "$result" in
    success) entry="{\"id\": \"$1\", \"result\": \"pass\"}" ;;
    failure) entry="{\"id\": \"$1\", \"result\": \"fail\", \"output\": \"the $judge job failed; its log in this workflow run says why\"}" ;;
    *) entry="{\"id\": \"$1\", \"result\": \"not_run\", \"code\": \"flightdeck::lanes::$result\", \"message\": \"The $judge job was $result, so this run did not judge it.\"}" ;;
  esac
  entries="$entries${entries:+,
}    $entry"
}

for rule in $lane_rules; do
  add "$rule" lane
done
for rule in $skill_rules; do
  add "$rule" skill
done
for rule in $lane_and_app_rules; do
  add "$rule" "lane app"
done
for rule in $app_rules; do
  add "$rule" app
done
for rule in $page_rules; do
  add "$rule" page
done
for job in $gates; do
  add "gates/$job" "$job"
done

printf '{\n  "schema": "trew/results/v1",\n  "rules": [\n%s\n  ]\n}\n' "$entries"
