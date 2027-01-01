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
  branch="sync/v$VERSION"
  remote_ref="refs/remotes/origin/$branch"
  # Reuse an earlier synthetic commit when a scheduled run already published
  # this exact upstream tree. commit-tree otherwise creates a new SHA on every
  # run (timestamps differ), making retries non-fast-forward.
  if git fetch --quiet origin "refs/heads/$branch:$remote_ref" 2>/dev/null \
    && [[ $(git rev-parse "$remote_ref^{tree}") == "$tree" ]] \
    && [[ $(git rev-parse "$remote_ref^") == "$(git rev-parse "$base")" ]]; then
    base=$(git rev-parse "$remote_ref")
  else
    base=$(git commit-tree "$tree" -p "$base" -m "upstream: v$VERSION ($source)")
  fi
  if ! git merge --no-ff --no-commit "$base"; then
    git diff --name-only --diff-filter=U
    git merge --abort
    if ! git show-ref --verify --quiet "$remote_ref"; then
      if ! git push origin "$base:refs/heads/$branch"; then
        git fetch --quiet origin "refs/heads/$branch:$remote_ref"
        [[ $(git rev-parse "$remote_ref^{tree}") == "$tree" ]]
        [[ $(git rev-parse "$remote_ref^") == "$(git rev-parse origin/upstream)" ]]
      fi
    fi
    if ! gh pr view "$branch" --repo "$GITHUB_REPOSITORY" >/dev/null 2>&1; then
      gh pr create --base main --head "$branch" --title "Resolve OpenCode v$VERSION conflicts" --body "Resolve locally, set xiao/version to $VERSION, merge without squashing, then advance upstream to $base before dispatching Release."
    fi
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
