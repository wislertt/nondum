# Branding generators

These scripts build every brand asset in `docs/site/img/brand/`. [`BRAND.md`](./BRAND.md) holds the design decisions.

## Files

| File           | What it holds                                                                         |
| -------------- | ------------------------------------------------------------------------------------- |
| `brand.py`     | Colours, the geometry of the mark, the outlined text and the SVG of mark and wordmark |
| `build.py`     | Writes every asset and prints the contrast ratios that `BRAND.md` quotes              |
| `preview.html` | Shows the committed assets on a light and a dark surface                              |
| `fonts/`       | Outfit for the wordmark and Inter for the OG card tagline, each with its license      |

## Assets

| Asset                                                     | Source                                                 |
| --------------------------------------------------------- | ------------------------------------------------------ |
| `nondum-mark.svg`, `nondum-mark-256.png`, `-512.png`      | Full drawing                                           |
| `nondum-mark-small.svg`                                   | Small drawing, for sizes under 32 px                   |
| `nondum-mark-mono-dark.svg`, `nondum-mark-mono-white.svg` | Full drawing in one colour                             |
| `nondum-wordmark.svg`, `nondum-wordmark-dark.svg`         | Outfit SemiBold outlines with the mark as the `o`      |
| `favicon-16.png`, `favicon-32.png`, `favicon-48.png`      | Small drawing at 16 px, full drawing at 32 and 48 px   |
| `favicon.ico`                                             | 16 and 24 px from the small drawing, 32 and 48 px full |
| `apple-touch-icon.png`                                    | 180 px, opaque white                                   |
| `og-card-light.png`, `og-card-dark.png`                   | 1200 by 630, wordmark and tagline                      |

The README, and with it the crates.io, PyPI and npm pages, loads the two wordmark files by URL from the `main` branch. Keep those file names.

## Rebuild

Run from the repo root. `build.py` declares its dependencies inline, so [uv](https://docs.astral.sh/uv/) installs them:

```bash
uv run --no-project scripts/branding/build.py
```

It writes straight into `docs/site/img/brand/`, so `git status` shows what changed.

## Preview

Open `scripts/branding/preview.html` in a browser. It loads the assets by relative path.

## Font licenses

`fonts/Outfit.ttf` is [Outfit](https://fonts.google.com/specimen/Outfit) by the Outfit Project Authors, under the [SIL Open Font License 1.1](./fonts/Outfit-OFL.txt). `fonts/Inter.ttf` is [Inter](https://fonts.google.com/specimen/Inter) by the Inter Project Authors, also under the OFL 1.1, in [`fonts/Inter-OFL.txt`](./fonts/Inter-OFL.txt). The files in `docs/site/img/brand/` contain outlines only.
