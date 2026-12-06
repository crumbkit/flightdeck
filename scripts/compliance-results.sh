#!/bin/sh
# Turns the results of CI's `lane`, `skill`, `app` and `page` jobs into
# flightdeck's results file, a trew/results/v1 document on standard output.
# CI's `results` job runs it with each job's result, as GitHub Actions
# reports it in `needs`:
#
#   sh scripts/compliance-results.sh lane=success skill=success app=success page=success
#
# The shared lane's clippy and tests, in the `lane` job, judge the rules of
# crumbkit's standard in `lane_rules`, and the `skill` job's skill check
# judges the rule in `skill_rules`, so each rule takes its job's result.
# KIT-1 and KIT-3 have no lane check in full, so a review in standards.toml
# judges them. Each job in `gates`, which the required check `gate` needs,
# is the case `gates/<job>` of standards.toml's suite `gates`, printed
# last. `success` is `pass`, `failure` is `fail`, and `cancelled` and
# `skipped` are `not_run` with the code `flightdeck::lanes::<result>`. The
# script refuses an unknown job, an unknown result, and a job that is
# missing or given twice: it exits with 2, says why on standard error and
# prints nothing on standard output. Every string it prints is fixed, so it
# needs no JSON escaping.
set -eu

# The jobs whose results the script takes.
jobs="lane skill app page"

# The rules of crumbkit's standard that each job checks, in the order
# printed.
lane_rules="KIT-2 KIT-4 KIT-5 KIT-6 KIT-7 KIT-PROC-1"
skill_rules="KIT-SKILL-1"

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

# Appends the entry of the rule or case $1 that the job $2 judged.
add() {
  eval "result=\$result_$2"
  case "$result" in
    success) entry="{\"id\": \"$1\", \"result\": \"pass\"}" ;;
    failure) entry="{\"id\": \"$1\", \"result\": \"fail\", \"output\": \"the $2 job failed; its log in this workflow run says why\"}" ;;
    *) entry="{\"id\": \"$1\", \"result\": \"not_run\", \"code\": \"flightdeck::lanes::$result\", \"message\": \"The $2 job was $result, so this run did not judge it.\"}" ;;
  esac
  entries="$entries${entries:+,
}    $entry"
}

for rule in $lane_rules; do
  add "crumbkit/$rule" lane
done
for rule in $skill_rules; do
  add "crumbkit/$rule" skill
done
for job in $gates; do
  add "gates/$job" "$job"
done

printf '{\n  "schema": "trew/results/v1",\n  "rules": [\n%s\n  ]\n}\n' "$entries"
