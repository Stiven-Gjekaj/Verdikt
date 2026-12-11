#!/usr/bin/env bash
# Write the Homebrew formula of one release, from the SHA256SUMS of that
# release.
#
# The formula installs the binary of the release, for macOS on each chip and
# for Linux on each architecture. A person commits the formula in the tap: no
# bot pushes to the tap.
#
# Usage: scripts/homebrew-formula.sh <version> <SHA256SUMS> [base-url] > verdikt.rb

set -euo pipefail

USAGE="usage: homebrew-formula.sh <version> <SHA256SUMS> [base-url]"
VERSION="${1:?$USAGE}"
SUMS="${2:?$USAGE}"
BASE="${3:-https://github.com/Stiven-Gjekaj/Verdikt/releases/download/v${VERSION}}"
SCRIPT="homebrew-formula.sh"
# shellcheck source=scripts/lib-digest.sh
source "$(dirname "$0")/lib-digest.sh"

MAC_ARM="$(digest verdikt-macos-arm64.tar.gz)"
MAC_INTEL="$(digest verdikt-macos-x64.tar.gz)"
LINUX_ARM="$(digest verdikt-linux-arm64.tar.gz)"
LINUX_INTEL="$(digest verdikt-linux-x64.tar.gz)"

cat <<FORMULA
# scripts/homebrew-formula.sh in the Verdikt repository writes this file from
# the SHA256SUMS of the release. Change the script, and not this file.
class Verdikt < Formula
  desc "${DESCRIPTION}"
  homepage "https://github.com/Stiven-Gjekaj/Verdikt"
  version "${VERSION}"
  license "GPL-3.0-or-later"

  on_macos do
    on_arm do
      url "${BASE}/verdikt-macos-arm64.tar.gz"
      sha256 "${MAC_ARM}"
    end
    on_intel do
      url "${BASE}/verdikt-macos-x64.tar.gz"
      sha256 "${MAC_INTEL}"
    end
  end

  on_linux do
    on_arm do
      url "${BASE}/verdikt-linux-arm64.tar.gz"
      sha256 "${LINUX_ARM}"
    end
    on_intel do
      url "${BASE}/verdikt-linux-x64.tar.gz"
      sha256 "${LINUX_INTEL}"
    end
  end

  def install
    bin.install "verdikt"
  end

  test do
    assert_match "verdikt #{version}", shell_output("#{bin}/verdikt --version")
  end
end
FORMULA
