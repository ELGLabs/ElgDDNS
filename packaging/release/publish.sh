#!/usr/bin/env bash
# Only the final job receives a write token. Never create a ref or replace
# published files, even on a rerun of a previous tag event.
set -euo pipefail
tag=${GITHUB_REF_NAME:?}
repo=${GITHUB_REPOSITORY:?}
if [[ ${GITHUB_EVENT_NAME:-} != push || ${GITHUB_REF:-} != "refs/tags/$tag" ]]; then
    echo 'Expected a tag push.' >&2
    exit 1
fi
python3 - "$GITHUB_EVENT_PATH" <<'PY'
import json, sys
with open(sys.argv[1], encoding="utf-8") as f:
    event = json.load(f)
if event.get("created") is not True or event.get("deleted") is not False:
    sys.exit("Expected a newly created tag.")
PY
encoded=$(python3 -c 'import sys,urllib.parse; print(urllib.parse.quote(sys.argv[1],safe="/"))' "$tag")

check_tag() {
    local object kind sha
    object=$(gh api "repos/$repo/git/ref/tags/$encoded" --jq '[.object.type, .object.sha] | @tsv')
    read -r kind sha <<<"$object"
    # Annotated and signed tags point to a tag object rather than a commit.
    while [[ $kind == tag ]]; do
        object=$(gh api "repos/$repo/git/tags/$sha" --jq '[.object.type, .object.sha] | @tsv')
        read -r kind sha <<<"$object"
    done
    if [[ $kind != commit || $sha != "${RELEASE_COMMIT:?}" ]]; then
        echo 'The tag no longer refers to the tested commit.' >&2
        exit 1
    fi
}

check_tag
releases=$(gh api --paginate "repos/$repo/releases?per_page=100" --jq '.[].tag_name')
if grep -Fxq -- "$tag" <<<"$releases"; then
    echo 'A release or draft already exists for this tag. Leaving it untouched.'
    exit 0
fi
(cd dist && sha256sum -c SHA256SUMS)
gh release create --repo "$repo" --verify-tag --draft --generate-notes \
    --title "ElgDDNS $tag" -- "$tag" dist/*
check_tag
gh release edit --repo "$repo" --verify-tag --draft=false -- "$tag"
