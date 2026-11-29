#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Regenerates the raster icons and the outlined wordmarks from the SVG sources.
# Needs rsvg-convert (librsvg) and the Inter typeface. Run from any directory.
set -euo pipefail
cd "$(dirname "$0")"

for size in 16 24 32 48 64 128 256 512; do
    rsvg-convert --width "$size" --height "$size" icon.svg --output "icon-${size}.png"
done

# Wordmarks: text is converted to outlines so the result needs no font.
wordmark() { # output text-colour accent-colour
    sed -n '/^<svg/,/^<\/svg>/p' icon.svg | sed '1d;$d' > .icon.body.svg
    sed -e "s/TEXT_COLOR/$2/" -e "s/ACCENT_COLOR/$3/" \
        -e '/<!--ICON-->/{r .icon.body.svg' -e 'd}' logo.src.svg > .logo.tmp.svg
    rsvg-convert --format svg .logo.tmp.svg --output "$1.svg"
    rsvg-convert --width 1400 .logo.tmp.svg --output "$1.png"
    rm -f .logo.tmp.svg .icon.body.svg
}
wordmark logo '#141a30' '#f08c00'
wordmark logo-dark '#f4f6ff' '#ffc233'
