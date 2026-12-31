#!/usr/bin/env bash
# Whether what is about to be built holds the latest version of every game. The build scripts ask this
# first, and stop if it does not: everything on the main branch has to be in it.
#   packaging/latest.sh                             # just ask
#   OPNIX_ALLOW_OLD=1 packaging/build-windows.sh    # build an older version all the same, on purpose
set -euo pipefail
cd "$(dirname "$0")/.."
say() { echo "latest: $*" >&2; }
stop() {
  # A tag says itself which version is meant.
  if [ "${GITHUB_REF_TYPE:-}" = tag ] || [ -n "${OPNIX_ALLOW_OLD:-}" ]; then say "$1 (built all the same)"; exit 0; fi
  say "$1"; say "$2"; exit 1
}

git rev-parse --git-dir >/dev/null 2>&1 || stop "this is no git checkout, so nobody can say how old it is" "Build from a clone, or set OPNIX_ALLOW_OLD=1."
git fetch --quiet origin '+refs/heads/*:refs/remotes/origin/*' || stop "could not ask for the latest version" "Try again with a connection, or set OPNIX_ALLOW_OLD=1."
if ! git merge-base --is-ancestor origin/main HEAD; then
  say "main has $(git rev-list --count HEAD..origin/main) changes that are missing here, in:"
  git diff --name-only HEAD...origin/main -- games crates tools | cut -d/ -f1,2 | sort -u | sed 's/^/  /' >&2
  stop "not the latest version of every game" "Run: git merge origin/main   and build again."
fi
say "everything on main is in it ($(git rev-parse --short HEAD))"
[ -z "$(git status --porcelain)" ] || say "with changes that are not committed yet"
# What others have not merged yet is not in it. That may be meant, but whoever builds should know.
git branch -r --no-merged HEAD --format '%(refname:short)' | while read -r branch; do
  games=$(git diff --name-only "HEAD...$branch" -- games tools/sluice 2>/dev/null | cut -d/ -f2 | sort -u | paste -sd ' ')
  [ -z "$games" ] || say "NOT in it, for it is not merged: $branch ($games)"
done
