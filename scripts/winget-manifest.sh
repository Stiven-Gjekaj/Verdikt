#!/usr/bin/env bash
# Write the winget manifest of one release, from the SHA256SUMS of that
# release.
#
# The manifest installs the Windows binary of the release as a portable
# command, for x86_64 and for arm64. The release holds a zip with a folder,
# so winget opens the zip and links the binary inside it. A person opens the
# pull request to winget-pkgs: no bot does.
#
# Usage: scripts/winget-manifest.sh <version> <SHA256SUMS> <directory> [base-url]
#
# The three files go into <directory>/manifests/s/Stiven-Gjekaj/Verdikt/
# <version>/, which is where winget-pkgs keeps them.

set -euo pipefail

USAGE="usage: winget-manifest.sh <version> <SHA256SUMS> <directory> [base-url]"
VERSION="${1:?$USAGE}"
SUMS="${2:?$USAGE}"
OUT="${3:?$USAGE}"
BASE="${4:-https://github.com/Stiven-Gjekaj/Verdikt/releases/download/v${VERSION}}"
SCRIPT="winget-manifest.sh"
# shellcheck source=scripts/lib-digest.sh
source "$(dirname "$0")/lib-digest.sh"

ID="Stiven-Gjekaj.Verdikt"
SCHEMA="1.28.0"

# winget-pkgs writes a digest in capitals.
X64="$(digest verdikt-windows-x64.zip | tr 'a-f' 'A-F')"
ARM64="$(digest verdikt-windows-arm64.zip | tr 'a-f' 'A-F')"

DIR="${OUT}/manifests/s/Stiven-Gjekaj/Verdikt/${VERSION}"
mkdir -p "$DIR"

cat > "${DIR}/${ID}.yaml" <<YAML
# yaml-language-server: \$schema=https://aka.ms/winget-manifest.version.${SCHEMA}.schema.json
PackageIdentifier: ${ID}
PackageVersion: ${VERSION}
DefaultLocale: en-US
ManifestType: version
ManifestVersion: ${SCHEMA}
YAML

cat > "${DIR}/${ID}.installer.yaml" <<YAML
# yaml-language-server: \$schema=https://aka.ms/winget-manifest.installer.${SCHEMA}.schema.json
PackageIdentifier: ${ID}
PackageVersion: ${VERSION}
InstallerType: zip
NestedInstallerType: portable
Commands:
- verdikt
Installers:
- Architecture: x64
  NestedInstallerFiles:
  - RelativeFilePath: verdikt-windows-x64\\verdikt.exe
    PortableCommandAlias: verdikt
  InstallerUrl: ${BASE}/verdikt-windows-x64.zip
  InstallerSha256: ${X64}
- Architecture: arm64
  NestedInstallerFiles:
  - RelativeFilePath: verdikt-windows-arm64\\verdikt.exe
    PortableCommandAlias: verdikt
  InstallerUrl: ${BASE}/verdikt-windows-arm64.zip
  InstallerSha256: ${ARM64}
ManifestType: installer
ManifestVersion: ${SCHEMA}
YAML

cat > "${DIR}/${ID}.locale.en-US.yaml" <<YAML
# yaml-language-server: \$schema=https://aka.ms/winget-manifest.defaultLocale.${SCHEMA}.schema.json
PackageIdentifier: ${ID}
PackageVersion: ${VERSION}
PackageLocale: en-US
Publisher: Stiven Gjekaj
PublisherUrl: https://github.com/Stiven-Gjekaj
PackageName: Verdikt
PackageUrl: https://github.com/Stiven-Gjekaj/Verdikt
License: GPL-3.0-or-later
LicenseUrl: https://github.com/Stiven-Gjekaj/Verdikt/blob/main/LICENSE
ShortDescription: ${DESCRIPTION}
Description: Verdikt reads game mod archives (zip, 7z, BSA, BA2) and mod folders, compares every file, and reports the files that two or more mods overwrite. It gives each conflict a severity, tells which mod wins by load order, shows the difference between INI and JSON copies, merges INI files, and suggests a load order. It needs no database of mods.
Tags:
- mods
- modding
- skyrim
- fallout
- bethesda
- cli
ReleaseNotesUrl: https://github.com/Stiven-Gjekaj/Verdikt/releases/tag/v${VERSION}
ManifestType: defaultLocale
ManifestVersion: ${SCHEMA}
YAML

echo "$DIR"
