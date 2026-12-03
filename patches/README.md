# Dependency patches

Local `[patch.crates-io]` overlays used to shrink the Yap binary.

## `image`

Upstream `gpui-pre` enables the full `image` format kitchen sink (EXR, DDS, TGA, QOI, Farbfeld, HDR).
Yap only needs formats GPUI actually decodes for clipboard/assets on macOS:

`png`, `jpeg`, `gif`, `webp`, `bmp`, `tiff`, `ico`, `pnm` (+ `rayon`).

This overlay keeps the public feature flags (`exr`, `dds`, …) so feature unification with GPUI still works, but makes those flags empty no-ops. Real codecs are behind unused `*-codec` features.

Re-sync from crates.io `image` when bumping the locked version, then re-apply the no-op feature split.
