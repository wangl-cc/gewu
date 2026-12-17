#!/usr/bin/env bash
# Select the last published updater-enabled release. Drafts, nightlies and
# legacy releases without update metadata are not upgrade sources.
set -euo pipefail

tag=${1:?Expected the new stable tag}
: "${GH_REPO:?}" "${GITHUB_RUN_NUMBER:?}"
previous=$(gh api --paginate --slurp "repos/$GH_REPO/releases?per_page=100" |
  jq -er '[.[][] | select(.draft == false and .prerelease == false)
    | select(any(.assets[]; .name == "update.json"))]
    | max_by(.published_at) | .tag_name // ""')
build=$GITHUB_RUN_NUMBER
if [[ -n "$previous" ]]; then
  [[ "$previous" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "Invalid previous release tag" >&2; exit 1; }
  build=$(gh release download "$previous" --pattern update.json --output - |
    jq -er --arg previous "$previous" --arg tag "$tag" --argjson run "$build" '
      def parts: ltrimstr("v") | split(".") | map(tonumber);
      if ("v" + .version) != $previous or (.build | type) != "number" or
         .build <= 0 or (.build | floor) != .build then error("Invalid previous update metadata")
      elif ($tag | parts) <= ($previous | parts) then error("Stable version must increase")
      else [$run, .build + 1] | max end')
fi
printf 'previous=%s\nbuild=%s\n' "$previous" "$build"
