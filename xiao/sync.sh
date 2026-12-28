#!/bin/bash
# Synthetic commits carry only packages/desktop, with a common ancestor for three-way merges.
set -euo pipefail
[[ $VERSION =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
git config user.name 'github-actions[bot]'
git config user.email '41898282+github-actions[bot]@users.noreply.github.com'
base=$(git rev-parse origin/upstream)
git merge-base --is-ancestor "$base" HEAD
source=$(gh api "repos/anomalyco/opencode/commits/v$VERSION" --jq .sha)
[[ $source =~ ^[0-9a-f]{40}$ ]]
if [[ $VERSION != "$(cat xiao/version)" ]]; then
  timeout 300 git -c http.https://github.com/.extraheader= fetch --depth=1 --no-tags https://github.com/anomalyco/opencode.git "refs/tags/v$VERSION"
  [[ $(git rev-parse 'FETCH_HEAD^{commit}') == "$source" ]]
  tree=$(git rev-parse "$source:packages/desktop")
  base=$(git commit-tree "$tree" -p "$base" -m "upstream: v$VERSION ($source)")
  if ! git merge --no-ff --no-commit "$base"; then
    git diff --name-only --diff-filter=U
    git merge --abort
    git push origin "$base:refs/heads/sync/v$VERSION"
    gh pr create --base main --head "sync/v$VERSION" --title "Resolve OpenCode v$VERSION conflicts" --body "Resolve locally, set xiao/version to $VERSION, merge without squashing, then advance upstream to $base before dispatching Release."
    exit 1
  fi
  git diff --cached --quiet -- .github xiao scripts/xiaoxiong-macos.sh || { echo 'Release infrastructure changed; review required'; exit 1; }
  printf '%s\n' "$VERSION" > xiao/version
  git add xiao/version
  git commit -m "sync: OpenCode v$VERSION ($source)"
  git push origin "HEAD:refs/heads/build/$GITHUB_RUN_ID-$GITHUB_RUN_ATTEMPT"
else
  tree=$(gh api "repos/anomalyco/opencode/contents/packages?ref=$source" --jq '.[]|select(.name=="desktop").sha')
  [[ $(git rev-parse "$base^{tree}") == "$tree" ]]
fi
sha=$(git rev-parse HEAD)
printf 'sha=%s\nbase=%s\nsource=%s\n' "$sha" "$base" "$source" >> "$GITHUB_OUTPUT"
