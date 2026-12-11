#!/usr/bin/env bash
# Write the Scoop manifest of one release, from the SHA256SUMS of that
# release.
#
# The manifest installs the Windows binary of the release, for x86_64 and for
# arm64. A person commits the manifest in the bucket: no bot pushes to the
# bucket.
#
# Usage: scripts/scoop-manifest.sh <version> <SHA256SUMS> [base-url] > verdikt.json

set -euo pipefail

USAGE="usage: scoop-manifest.sh <version> <SHA256SUMS> [base-url]"
VERSION="${1:?$USAGE}"
SUMS="${2:?$USAGE}"
BASE="${3:-https://github.com/Stiven-Gjekaj/Verdikt/releases/download/v${VERSION}}"
SCRIPT="scoop-manifest.sh"
# shellcheck source=scripts/lib-digest.sh
source "$(dirname "$0")/lib-digest.sh"

X64="$(digest verdikt-windows-x64.zip)"
ARM64="$(digest verdikt-windows-arm64.zip)"
RELEASES="https://github.com/Stiven-Gjekaj/Verdikt/releases/download"

cat <<MANIFEST
{
    "version": "${VERSION}",
    "description": "${DESCRIPTION}",
    "homepage": "https://github.com/Stiven-Gjekaj/Verdikt",
    "license": "GPL-3.0-or-later",
    "architecture": {
        "64bit": {
            "url": "${BASE}/verdikt-windows-x64.zip",
            "hash": "${X64}",
            "extract_dir": "verdikt-windows-x64"
        },
        "arm64": {
            "url": "${BASE}/verdikt-windows-arm64.zip",
            "hash": "${ARM64}",
            "extract_dir": "verdikt-windows-arm64"
        }
    },
    "bin": "verdikt.exe",
    "checkver": "github",
    "autoupdate": {
        "architecture": {
            "64bit": {
                "url": "${RELEASES}/v\$version/verdikt-windows-x64.zip",
                "extract_dir": "verdikt-windows-x64"
            },
            "arm64": {
                "url": "${RELEASES}/v\$version/verdikt-windows-arm64.zip",
                "extract_dir": "verdikt-windows-arm64"
            }
        }
    }
}
MANIFEST
