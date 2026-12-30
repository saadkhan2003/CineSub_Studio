#!/usr/bin/env bash
# Regenerate the checked-in icons, README banner, and installer bitmaps from vellum.svg.
set -euo pipefail

asset_dir="$(cd "$(dirname "$0")/../assets" && pwd)"
work_dir="$(mktemp -d)"
trap 'rm -rf "$work_dir"' EXIT

magick -background none "$asset_dir/vellum.svg" -strip "PNG32:$work_dir/master.png"
for size in 16 32 48 64 128 256 512 1024; do
  magick "$work_dir/master.png" -resize "${size}x${size}" -strip "PNG32:$asset_dir/vellum-${size}.png"
done
magick "$asset_dir"/vellum-{16,32,48,64,128,256}.png "$asset_dir/vellum.ico"

magick -size 1280x460 xc:'#0c0f16' \
  \( "$asset_dir/vellum-512.png" -resize 280x280 \) -geometry +200+82 -composite \
  -fill '#f5f7fc' -font DejaVu-Sans-Bold -pointsize 100 -annotate +509+238 'Vellum' \
  -fill '#b6c0d1' -font DejaVu-Sans -pointsize 31 -annotate +516+299 'Subtitle editing and localization' \
  -strip "PNG24:$asset_dir/vellum-hero.png"

magick -size 150x57 xc:white \
  \( "$asset_dir/vellum-64.png" -resize 44x44 \) -geometry +5+6 -composite \
  -fill '#0c0f16' -font DejaVu-Sans-Bold -pointsize 21 -annotate +55+36 'Vellum' \
  -alpha off -type TrueColor -strip "BMP3:$asset_dir/installer-header.bmp"

magick -size 164x314 xc:'#0c0f16' \
  \( "$asset_dir/vellum-128.png" -resize 116x116 \) -geometry +24+80 -composite \
  -font DejaVu-Sans-Bold -fill '#f5f7fc' -pointsize 27 -gravity north -annotate +0+211 'Vellum' \
  -alpha off -type TrueColor -strip "BMP3:$asset_dir/installer-sidebar.bmp"
