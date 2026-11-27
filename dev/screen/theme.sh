#!/bin/sh
# theme.sh <name> <source colors.toml>: a COPY of an Omarchy theme's colours
# as theme state of its own ($DIR/theme-<name>), for DINGEN_STATE_HOME.
# The real theme state is only read, never written.
. "$(dirname "$0")/lib.sh"
NAME=$1; SRC=$2
T="$DIR/theme-$NAME/omarchy/current/theme"
mkdir -p "$T"
cp "$SRC" "$T/colors.toml"
echo "$DIR/theme-$NAME"
