#!/usr/bin/env bash
# Create a fresh WINEPREFIX for a WoW client run.
#
# Usage: tools/make_wow_prefix.sh <prefix-dir>
#
# Creates the prefix from scratch (never copy an existing prefix). The
# Gecko and Mono MSI files are installed from the wine download cache at
# $HOME/.cache/wine (override with WINE_CACHE).
set -euo pipefail

prefix="${1:?usage: $0 <prefix-dir>}"

GECKO_VERSION="${GECKO_VERSION:-2.47.4}"
MONO_VERSION="${MONO_VERSION:-11.3.0}"
WINE_CACHE="${WINE_CACHE:-$HOME/.cache/wine}"

export WINEPREFIX="$prefix"
export WINEARCH=win64

mkdir -p "$WINEPREFIX"
wineboot --init

# Interactive settings dialog from the reference recipe. Only shown on a
# terminal; scripted runs rely on wineboot --init + winetricks win10.
if [ -t 0 ]; then
  winecfg
fi

wine "$WINE_CACHE/wine-gecko-${GECKO_VERSION}-x86.msi"
wine "$WINE_CACHE/wine-gecko-${GECKO_VERSION}-x86_64.msi"
wine "$WINE_CACHE/wine-mono-${MONO_VERSION}-x86.msi"
winetricks -q corefonts dxvk vkd3d vcrun2015 cjkfonts
winetricks -q renderer=vulkan win10
wineserver -w
