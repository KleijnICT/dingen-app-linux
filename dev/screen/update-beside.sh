#!/bin/sh
# For dev/headless.sh (DINGEN_BESIDE): installs a new Dingen while the app
# runs, as scripts/install.sh does (`install` puts a new file in the old
# one's place). Set up by dev/update-test.sh; seconds from the start in
# DINGEN_UPDATE_AT.
sleep "${DINGEN_UPDATE_AT:-18}"
install -m755 "$WORK/new/dingen" "$WORK/bin/dingen"
echo "$(date +%T) new program installed"
