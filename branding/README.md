# Mzansi OS Branding Assets

All artwork in this directory is original work created for Mzansi OS. It uses geometric
shapes and open colours; it does not copy Microsoft, Windows, Ubuntu or KDE trademarks,
icons, wallpapers, fonts or other proprietary assets.

| Asset | Source | Purpose | License |
| --- | --- | --- | --- |
| `logos/mzansi-mark.svg` | Original vector artwork authored for this project | Legacy vector symbol (retained as scalable fallback) | Project asset license to be confirmed (D10); original work |
| `logos/mzansi-logo-source.png` | Official Mzansi OS emblem supplied by the project owner (transparent PNG, 518x297) | Primary OS logo; copied to `/usr/share/mzansi/branding/mzansi-logo.png` | Supplied for Mzansi OS use |
| `logos/mzansi-logo.png` | Copy of the official logo source | Canonical logo asset | Same as source artwork |
| `logos/mzansi-emblem-square.png` | Official/emblem logo centred on a transparent 512x512 canvas | Launcher icon and embedded header icon source | Same as source artwork |
| `wallpapers/mzansi-proudly-sa.png` | Artwork supplied by the Mzansi OS project owner (Cape Town skyline, flag ribbons, Mzansi OS emblem and wordmark) | Source for the default wallpaper; build tooling renders `1920x1080.png` for Plasma, SDDM, GRUB, Plymouth and Calamares | Project asset license to be confirmed (D10); supplied for Mzansi OS use |
| `wallpapers/mzansi-proudly-sa-1920x1080.png` | Generated from the source wallpaper (centre crop, 1920x1080) | Committed preview of the default wallpaper | Same as source artwork |
| `logos/mzansi-emblem.png` | Extracted from the centre emblem of the Proudly South African wallpaper (520x196 crop) | Emblem used in brand lockups | Same as source artwork |
| `logos/mzansi-lockup.png` | Extracted from the wallpaper (emblem + "Mzansi OS" + "Our OS. Our Way.") | SDDM login card and Calamares slideshow lockup | Same as source artwork |
| `wallpapers/mzansi-dev.svg` | Original vector artwork authored for this project | Development wallpaper (Plasma, SDDM) | Project asset license to be confirmed (D10); original work |
| `plymouth/splash.svg` | Original vector artwork authored for this project | Rendered to PNG for the Plymouth boot theme | Project asset license to be confirmed (D10); original work |
| `grub/background.svg` | Original vector artwork authored for this project | Rendered to PNG for the GRUB menu theme | Project asset license to be confirmed (D10); original work |

`wallpapers/mzansi-dev.svg` uses the DejaVu Sans font family for its wordmark text.
DejaVu fonts are distributed under the permissive DejaVu Fonts license; the font files
themselves are not embedded in the SVG.

Build tooling (`scripts/build/render-branding.sh`, requires `rsvg-convert` and Python
Pillow / `python3-pil`) renders the source wallpaper to 1920x1080 PNGs for Plasma,
SDDM, GRUB, Plymouth and Calamares and generates the 256x256 launcher icon in the
build workspace. The old `wallpapers/mzansi-dev.svg` remains as a compatible fallback.

## Default wallpaper

The default wallpaper is the Mzansi OS "Proudly South African" artwork: Table Mountain
and the Cape Town skyline at sunset, South African flag ribbons, the flag-coloured
Mzansi OS emblem and wordmark, and the tagline "Our OS. Our Way.".

## Official logo

The project owner supplied the current Mzansi OS logo as a transparent-background PNG
(`logos/mzansi-logo-source.png`, 518x297). It is the canonical OS logo and is used for:

- the 256x256 launcher icon and `/usr/share/pixmaps/mzansi-logo.png` (rendered from
  `logos/mzansi-logo-square.png`, the emblem centred on a transparent 512x512 canvas);
- `/usr/share/mzansi/branding/mzansi-logo.png` and `mzansi-logo-square.png`;
- the SDDM login card and the Calamares installer slideshow;
- the Start menu, Settings, Explorer and App Installer window icons.

Earlier emblem and lockup crops extracted from the wallpaper (`mzansi-emblem.png`,
`mzansi-lockup.png`) are retained as historical assets for older manifests and are not
used by current themes.
