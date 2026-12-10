#!/usr/bin/env bash
# Build, test, commit and push. Required after every change (see AGENTS.md §0).
#
# Usage:
#   bash ship.sh "feat(界面): 新增底部大盘指数条"
#
# Steps: build.sh (tests + wasm + install) -> git add -A -> commit
# -> push main/master to every configured remote (origin = Gitee,
# github = GitHub mirror). Aborts before committing if the build or tests fail;
# never force-pushes.
set -euo pipefail
cd "$(dirname "$0")"

if [ $# -lt 1 ] || [ -z "${1:-}" ]; then
  echo "usage: bash ship.sh \"<type>(<scope>): <summary>\"" >&2
  exit 2
fi
MESSAGE="$1"

echo "[1/4] build + test"
bash build.sh

echo "[2/4] stage + commit"
git add -A
if git diff --cached --quiet; then
  echo "no changes to commit; working tree clean"
  exit 0
fi
git commit -m "$MESSAGE" -m "Co-Authored-By: Claude Code <noreply@anthropic.com>"
COMMIT="$(git rev-parse --short HEAD)"

# HTTP/1.1 is noticeably more reliable for GitHub from mainland China.
push_remote() {
  local remote="$1"
  shift
  if ! git remote get-url "$remote" >/dev/null 2>&1; then
    echo "remote $remote not configured, skipped"
    return 0
  fi
  echo "push $remote $*"
  GIT_TERMINAL_PROMPT=0 git -c http.version=HTTP/1.1 push "$remote" "$@"
}

echo "[3/4] push main"
push_remote origin main
push_remote github main

echo "[4/4] sync master (fast-forward)"
push_remote origin main:master
push_remote github main:master

echo "---"
git log --oneline -1
git status --short
echo "shipped $COMMIT"
