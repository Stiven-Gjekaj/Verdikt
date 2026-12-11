# shellcheck shell=bash
# Read the SHA-256 of one file from a SHA256SUMS file.
#
# The caller sets SUMS (the path of SHA256SUMS) and SCRIPT (its own name, for
# the error message) before it sources this file.

digest() {
  local name="$1" value
  value="$(awk -v n="$name" '$2 == n || $2 == "*" n { print $1 }' "$SUMS")"
  if ! [[ "$value" =~ ^[0-9a-f]{64}$ ]]; then
    echo "$SCRIPT: no SHA-256 for $name in $SUMS" >&2
    exit 1
  fi
  echo "$value"
}

# The scripts that source this file use DESCRIPTION.
# shellcheck disable=SC2034
DESCRIPTION="Find file conflicts between game mods before you load them"
