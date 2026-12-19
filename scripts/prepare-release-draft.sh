#!/usr/bin/env bash
set -euo pipefail

: "${RELEASE_TAG:?RELEASE_TAG is required}"
: "${GITHUB_REPOSITORY:?GITHUB_REPOSITORY is required}"
: "${GITHUB_OUTPUT:?GITHUB_OUTPUT is required}"

# The 0.x preview is intentionally distributed only for the validated
# macOS ARM64 target. Keep the multi-platform release path for a later stable
# line, after those targets have their own validation.
case "$RELEASE_TAG" in
    v0.*) echo "preview_only=true" >> "$GITHUB_OUTPUT" ;;
    *)    echo "preview_only=false" >> "$GITHUB_OUTPUT" ;;
esac

# Keep release assets private until every required platform build and packaged
# smoke test for this release line has succeeded. A published tag is immutable.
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
