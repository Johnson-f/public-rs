#!/usr/bin/env bash
# Prints one version's notes from CHANGELOG.md. Fails if they are missing or undated.
set -euo pipefail

version=$1
changelog="$(dirname "$0")/../CHANGELOG.md"

heading=$(awk -v version="$version" '$1 == "##" && $2 == version { print; exit }' "$changelog")
if [[ ! $heading =~ [0-9]{4}-[0-9]{2}-[0-9]{2}$ ]]; then
  echo "::error::CHANGELOG.md needs a heading like '## $version — 2027-01-31'." >&2
  exit 1
fi

notes=$(awk -v version="$version" '$1 == "##" { found = ($2 == version); next } found' "$changelog")
if [[ -z ${notes//[[:space:]]/} ]]; then
  echo "::error::CHANGELOG.md has no notes for $version." >&2
  exit 1
fi
printf '%s\n' "$notes"
