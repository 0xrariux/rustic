# Rustic artwork

The mark is built from two closed outlines. The open left stem suggests a
terminal prompt. Both variations use the same path data in [build_logo.py](build_logo.py).

| Asset | Use |
| --- | --- |
| [Copper monogram](../../assets/brand/rustic.png) | 1024 × 1024 RGBA, transparent, shown at 132 px in the project README |
| [Flat monogram](../../assets/brand/rustic.svg) | Two filled paths in #ED5B25 for small icons and single-colour use |
| [Social preview](../../assets/brand/rustic-social.png) | 1280 × 640 RGB for the repository social preview |

## Rebuild

Use Blender **5.3.0** (02f0899d78e3) with its bundled Python, Cycles CPU,
Standard view transform and sRGB display. Run from the repository root.
On macOS the binary may be at `/Applications/Blender.app/Contents/MacOS/Blender`.
No other add-on, external font installation or Cargo step is needed.

```sh
blender --background --factory-startup --python-exit-code 1 --python design/brand/build_logo.py -- --preview
blender --background --factory-startup --python-exit-code 1 --python design/brand/build_logo.py
blender --background --factory-startup --disable-autoexec design/brand/rustic.blend --python-exit-code 1 --python design/brand/verify.py
```

Preview renders go to `target/brand-preview/` at half resolution and five
samples. The full command **replaces** the [editable file](rustic.blend) and
the three published assets. Save manual edits separately before rebuilding.
The final render uses 48 samples, denoising and a fixed seed. Renderers and
versions can differ slightly at the pixel level.

The two scenes share the same two editable meshes. Each has a 0.095-unit
five-segment bevel and weighted normals, both unapplied. The sign extends
from −0.82 to +0.82 in Z. The card adds a graphite background, an independent
orthographic camera and three live text objects. To update the card, edit
the Version object or change the corresponding string in the generator.

The verifier checks both scenes after reopening, the original contours,
manifold edges, face areas, outward orientation, modifier stacks, packed
fonts, 64 px safe area, PNG sizes and alpha, and the standalone SVG paths.
Inspect both marks at 16, 32, 64 and 132 px against white and #0D1117.
The flat mark keeps its left cutout most clearly at 16 px.

## Credits

The project artwork and scripts use the repository's [MIT](../../LICENSE-MIT)
or [Apache-2.0](../../LICENSE-APACHE) terms. The two static fonts are
[Space Grotesk](https://github.com/floriankarsten/space-grotesk/tree/03507d024a01282884232081fc6011c09ff4e849/fonts/ttf/static)
Medium and Bold, copyright 2020 The Space Grotesk Project Authors. The TTF
files are unmodified and also packed in the Blender file. Their
[SIL Open Font License 1.1](fonts/OFL.txt) is included alongside them.
