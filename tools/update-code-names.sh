#!/usr/bin/env bash
# SPDX-FileCopyrightText: Maik-0000FF
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Rewrites the English names of the codes (src/lib/i18n/codes/en.json) from
# the list of the codes EN 16931 allows, as the European Commission
# publishes it for the version pinned in sources.env. The list is refused
# unless it has the pinned checksum. tools/code-names.ts reads it, applies the
# corrections of tools/code-name-corrections.json and fails where the list
# and the codes of the core differ.
#
# For a new version: pin its address and checksum in sources.env, run this
# script, and check every stale correction it reports against the new list.
#
# Requires: curl, unzip, node, sha256sum, and a network connection.
# Usage: tools/update-code-names.sh

set -euo pipefail

# shellcheck source=tools/common.sh
source "$(dirname "${BASH_SOURCE[0]}")/common.sh"
# shellcheck source=sources.env
source "$repository/sources.env"

fetch "$EN16931_CODE_LISTS_URL" "$EN16931_CODE_LISTS_SHA256" "$work/code-lists.xlsx"
mkdir -p "$work/code-lists"
unzip -q "$work/code-lists.xlsx" -d "$work/code-lists"
node "$repository/tools/code-names.ts" "$work/code-lists"
