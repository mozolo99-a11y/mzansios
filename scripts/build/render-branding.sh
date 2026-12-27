#!/usr/bin/env bash
# Render original Mzansi OS branding assets and install them into a theme
# package staging rootfs. Called by dev-repo.sh and image build tooling.
#
# Usage: bash scripts/build/render-branding.sh <rootfs-destination>
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
dest="${1:?usage: render-branding.sh <rootfs-destination>}"

if ! command -v rsvg-convert >/dev/null 2>&1; then
    echo "error: rsvg-convert (librsvg2-bin) is required to render branding assets" >&2
    exit 1
fi
if ! python3 -c 'import PIL' >/dev/null 2>&1; then
    echo "error: python3-pil is required to scale the Mzansi wallpaper and brand artwork" >&2
    exit 1
fi

for asset in \
    "${repo_root}/branding/logos/mzansi-mark.svg" \
    "${repo_root}/branding/logos/mzansi-emblem.png" \
    "${repo_root}/branding/logos/mzansi-emblem-square.png" \
    "${repo_root}/branding/logos/mzansi-logo-source.png" \
    "${repo_root}/branding/logos/mzansi-logo-square.png" \
    "${repo_root}/branding/logos/mzansi-lockup.png" \
    "${repo_root}/branding/wallpapers/mzansi-dev.svg" \
    "${repo_root}/branding/wallpapers/mzansi-proudly-sa.png" \
    "${repo_root}/branding/plymouth/splash.svg" \
    "${repo_root}/branding/grub/background.svg"; do
    if [[ ! -r "${asset}" ]]; then
        echo "error: branding source missing: ${asset}" >&2
        exit 1
    fi
done

install -d -m 0755 \
    "${dest}/usr/share/mzansi/branding" \
    "${dest}/usr/share/backgrounds/mzansi" \
    "${dest}/usr/share/wallpapers/Mzansi/contents/images" \
    "${dest}/usr/share/icons/hicolor/scalable/apps" \
    "${dest}/usr/share/icons/hicolor/256x256/apps" \
    "${dest}/usr/share/pixmaps" \
    "${dest}/usr/share/plymouth/themes/mzansi" \
    "${dest}/usr/share/grub/themes/mzansi"

# Scale a raster image to exactly WxH using a centre crop (cover) or letterbox.
scale_image() {
    local mode="$1" src="$2" out="$3" width="$4" height="$5"
    python3 - "$mode" "$src" "$out" "$width" "$height" <<'PY'
import sys
from PIL import Image, ImageOps
mode, src, out, width, height = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4]), int(sys.argv[5])
if mode == "contain":
    # Preserve transparency so the logo icon has no opaque backing tile.
    image = Image.open(src).convert("RGBA")
    image.thumbnail((width, height), Image.Resampling.LANCZOS)
    result = Image.new("RGBA", (width, height), (0, 0, 0, 0))
    result.alpha_composite(image, ((width - image.width) // 2, (height - image.height) // 2))
else:
    image = Image.open(src).convert("RGB")
    if mode == "cover":
        result = ImageOps.fit(image, (width, height), method=Image.Resampling.LANCZOS, centering=(0.5, 0.5))
    else:
        result = image.resize((width, height), Image.Resampling.LANCZOS)
result.save(out, "PNG", optimize=True)
PY
}

# Source vectors and raster brand artwork
install -m 0644 "${repo_root}/branding/logos/mzansi-mark.svg" \
    "${dest}/usr/share/mzansi/branding/mzansi-mark.svg"
# The legacy scalable mark is kept only as project artwork. The icon theme uses
# the official transparent 256x256 logo rendered below instead of this older SVG.
install -m 0644 "${repo_root}/branding/logos/mzansi-emblem.png" \
    "${dest}/usr/share/mzansi/branding/mzansi-emblem.png"
install -m 0644 "${repo_root}/branding/logos/mzansi-lockup.png" \
    "${dest}/usr/share/mzansi/branding/mzansi-lockup.png"
install -m 0644 "${repo_root}/branding/logos/mzansi-emblem-square.png" \
    "${dest}/usr/share/mzansi/branding/mzansi-emblem-square.png"
install -m 0644 "${repo_root}/branding/logos/mzansi-logo-source.png" \
    "${dest}/usr/share/mzansi/branding/mzansi-logo.png"
install -m 0644 "${repo_root}/branding/logos/mzansi-logo-square.png" \
    "${dest}/usr/share/mzansi/branding/mzansi-logo-square.png"

# Default wallpaper: attached Mzansi OS "Proudly South African" artwork.
install -m 0644 "${repo_root}/branding/wallpapers/mzansi-proudly-sa.png" \
    "${dest}/usr/share/mzansi/branding/mzansi-wallpaper-source.png"
scale_image cover "${repo_root}/branding/wallpapers/mzansi-proudly-sa.png" \
    "${dest}/usr/share/wallpapers/Mzansi/contents/images/1920x1080.png" 1920 1080
install -m 0644 "${dest}/usr/share/wallpapers/Mzansi/contents/images/1920x1080.png" \
    "${dest}/usr/share/backgrounds/mzansi/mzansi-default.png"
install -m 0644 "${repo_root}/branding/wallpapers/mzansi-dev.svg" \
    "${dest}/usr/share/backgrounds/mzansi/mzansi-dev.svg"
install -m 0644 "${repo_root}/branding/wallpapers/mzansi-dev.svg" \
    "${dest}/usr/share/wallpapers/Mzansi/contents/images/1920x1080.svg"

# Application / launcher icon extracted from the wallpaper emblem.
scale_image contain "${repo_root}/branding/logos/mzansi-logo-square.png" \
    "${dest}/usr/share/icons/hicolor/256x256/apps/mzansi-logo.png" 256 256
install -m 0644 "${dest}/usr/share/icons/hicolor/256x256/apps/mzansi-logo.png" \
    "${dest}/usr/share/pixmaps/mzansi-logo.png"

# Plymouth and GRUB backgrounds follow the same default wallpaper artwork.
scale_image cover "${repo_root}/branding/wallpapers/mzansi-proudly-sa.png" \
    "${dest}/usr/share/plymouth/themes/mzansi/background.png" 1920 1080
scale_image cover "${repo_root}/branding/wallpapers/mzansi-proudly-sa.png" \
    "${dest}/usr/share/grub/themes/mzansi/background.png" 1920 1080

echo "branding assets rendered into ${dest}"
