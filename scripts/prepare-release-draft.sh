#!/usr/bin/env bash
set -euo pipefail

: "${RELEASE_TAG:?RELEASE_TAG is required}"
: "${GITHUB_REPOSITORY:?GITHUB_REPOSITORY is required}"
: "${GITHUB_OUTPUT:?GITHUB_OUTPUT is required}"

# Keep release assets private until every platform build and packaged smoke test
# has succeeded. A published tag is immutable from this workflow's perspective.
if is_draft=$(gh release view "$RELEASE_TAG" \
    --repo "$GITHUB_REPOSITORY" --json isDraft --jq .isDraft 2>/dev/null); then
    if [ "$is_draft" = "true" ]; then
        echo "Release $RELEASE_TAG is still a draft; resuming its asset builds."
        echo "release_state=draft" >> "$GITHUB_OUTPUT"
    else
        echo "Release $RELEASE_TAG is already published; leaving it unchanged."
        echo "release_state=published" >> "$GITHUB_OUTPUT"
    fi
else
    gh release create "$RELEASE_TAG" --verify-tag --draft \
        --title "Byle $RELEASE_TAG" \
        --notes "See commit history for changes." \
        --repo "$GITHUB_REPOSITORY"
    echo "release_state=draft" >> "$GITHUB_OUTPUT"
fi
