#!/usr/bin/env bash
# Runs the evals of the skill, with and without it, then checks the results.
#
#   evals/run.sh [OUTPUT_DIR]        RUNS=3 CASES="write-spec-random" evals/run.sh out
#
# HIDE lists other directories to hide, if this machine holds more copies of the skill.
#
# Linux, as root (mount namespaces). Needs claude, bubblewrap, socat, python3 with
# PyYAML, rustc and cargo. Each session costs money: 2 per case and per run.
#
# Why not `claude plugin eval .` alone? Its graders cannot run a command, and an agent
# without the skill finds it by searching the disk. Here, each session runs in its own
# mount namespace, which hides this repository and the other sessions, and check.py
# runs the real commands on what the agent produced.
set -euo pipefail

repo=$(cd "$(dirname "$0")/.." && pwd)
out=$(mkdir -p "${1:-$repo/evals/results}" && cd "${1:-$repo/evals/results}" && pwd)
cases=${CASES:-$(cd "$repo/evals" && ls -d */ | tr -d / | grep -v results)}
base=/opt/clispec-eval
[ "$(id -u)" = 0 ] || { echo "run.sh needs root, to hide the repository from the agents" >&2; exit 2; }

# Tools seen by the agents: outside the home directory, which the sandbox hides.
cargo build --release --locked --quiet --manifest-path "$repo/Cargo.toml"
mkdir -p $base/bin $base/runs
cp "${CARGO_TARGET_DIR:-$repo/target}/release/clispec" $base/clispec
if [ ! -x $base/rust/bin/cargo ]; then
  mkdir -p $base/rust && cp -a "$(rustc --print sysroot)"/{bin,lib} $base/rust/
fi
cat > $base/bin/clispec <<'EOF'
#!/bin/sh
[ -w "${TMPDIR:-/tmp}" ] || export TMPDIR=/tmp/claude
exec /opt/clispec-eval/clispec "$@"
EOF
cat > $base/bin/cargo <<'EOF'
#!/bin/sh
export TMPDIR=/tmp/claude CARGO_HOME=/tmp/claude/cargo CARGO_TARGET_DIR=/tmp/claude/target
exec /opt/clispec-eval/rust/bin/cargo "$@"
EOF
chmod +x $base/bin/*

session() { # case arm run
  local dir=$base/runs/$1.$2.$3
  rm -rf "$dir" && mkdir -p "$dir"/{plugin/.claude-plugin,plugin/evals,tmp,scratch}
  cp -R "$repo/evals/$1" "$dir/plugin/evals/"
  if [ "$2" = with ]; then
    cp "$repo/.claude-plugin/plugin.json" "$dir/plugin/.claude-plugin/"
    cp -R "$repo/skills" "$dir/plugin/"
  else
    echo '{"name":"baseline","description":"No skill: the baseline."}' > "$dir/plugin/.claude-plugin/plugin.json"
  fi
  # shellcheck disable=SC2016
  unshare -m bash -c '
    set -e
    mkdir -p /mnt/eval /tmp/claude
    mount --bind "$1" /mnt/eval
    mount --bind "$1/scratch" /tmp/claude
    export HIDE=${HIDE:-}
    hide() { mount -t tmpfs none "$1"; }
    cd /mnt/eval/plugin
    hide /opt/clispec-eval/runs; hide "$2"; case "$3" in "$2"/*) ;; *) hide "$3";; esac
    for dir in $HIDE; do hide "$dir"; done
    export TMPDIR=/mnt/eval/tmp PATH=/opt/clispec-eval/bin:/opt/clispec-eval/rust/bin:$PATH
    claude plugin eval . --runs 1 --ablation none --judge-model sonnet --scaffold \
      --trust-plugin --no-publish --keep-temp --output-dir /mnt/eval/out \
      --report /mnt/eval/report.html --json /mnt/eval/result.json \
      --allow-tools Bash Write Edit > /mnt/eval/log.txt 2>&1 || true
  ' _ "$dir" "$repo" "$out"
  echo "done: $1, $2 the skill, run $3"
}

for run in $(seq "${RUNS:-1}"); do
  for case in $cases; do
    for arm in with without; do
      while [ "$(jobs -rp | wc -l)" -ge "${JOBS:-4}" ]; do wait -n; done
      session "$case" $arm "$run" &
    done
  done
done
wait
python3 -I "$repo/evals/check.py" $base "$repo/evals" "$out"
