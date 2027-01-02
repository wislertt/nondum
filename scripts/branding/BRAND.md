# nondum brand

This file holds the design decisions. [`README.md`](./README.md) describes the generators. The shapes and colours of the logo are final.

## Idea

"Not o'clock": a clock whose two hands form `¬`, the logic sign for "not". nondum is Latin for "not yet". In the wordmark the clock stands as the `o`.

## Colours

Contrast ratios are WCAG 2 ratios that `build.py` prints.

| Name    | Value     | Role                                              | On white | On ink  |
| ------- | --------- | ------------------------------------------------- | -------- | ------- |
| `rose`  | `#E03A7E` | The clock, on both surfaces. Graphics only.       | 4.14:1   | 4.11:1  |
| `ink`   | `#1F1B1E` | Letters on light. The dark surface of the assets. | 17.02:1  |         |
| `paper` | `#F4F0F2` | Letters on dark.                                  |          | 15.07:1 |

The hands are cut out of the clock, so they show the colour of the page.

## Geometry

### Mark

All lengths are units of the 256 by 256 box of `nondum-mark.svg`.

- The clock is a circle of radius 120 at the centre of the box.
- The hands are 32 wide and meet at a square corner. The corner is 8 right and 4 up from the centre, placed by eye so that it looks centred.
- The hour hand ends 96 left of the centre line of the box, at x = 40. The minute hand ends at y = 188.

### Small drawing

- `nondum-mark-small.svg` is drawn on a 16 by 16 box for sizes under 32 px. Its hands are 2 wide and sit on whole pixels at 16 px.

### Wordmark

- Outfit SemiBold, weight 600, as outlines. The x-height is 118 units.
- The clock is 122 wide and centred on the middle of the x-height.
- The `u` is the `n` turned half a circle.
- The gaps between the letters, in order, are 13, 13, 13, 23 and 23.
- The file is cropped to 8 units around the letters. It is 866 by 196.

### No lockup

There is no file with the mark beside the wordmark. The clock already stands as the `o`, so a lockup would show it twice.

## Which file for which size

| Use                              | File                                                       |
| -------------------------------- | ---------------------------------------------------------- |
| README, site header, slides      | `nondum-wordmark.svg`, or `-dark.svg` on a dark surface    |
| Icon or avatar of 32 px and more | `nondum-mark.svg`, `nondum-mark-256.png` or `-512.png`     |
| Icon under 32 px                 | `nondum-mark-small.svg`, never under 16 px                 |
| Browser tab                      | `favicon.ico`, or `favicon-16.png`, `-32.png`, `-48.png`   |
| iOS home screen                  | `apple-touch-icon.png`                                     |
| Link preview                     | `og-card-light.png` or `og-card-dark.png`                  |
| One ink only                     | `nondum-mark-mono-dark.svg` on light, `-white.svg` on dark |

`nondum-mark-mono-white.svg` is in `paper`, the light letter colour.

## Tagline

Two versions, one voice. Locked 2027-01-02. Never paraphrase, never add a third.

**Card** (OG card, alt text of the docs hero images, anywhere the logo appears):

```
A TODO tracker. Get things done at the right time.
```

**Metadata** (crate, PyPI and npm descriptions, the first line of `--help`, the opening of `README.md`, the docs description, GitHub About):

```
A TODO tracker. Get things done at the right time. Nothing gets forgotten.
```

Neither version says "your code": nondum is not only about code. `brand.py` holds the card version as `TAGLINE`.

## Don't

- Don't put the mark beside the wordmark.
- Don't change the colours, or the colour of the clock between light and dark.
- Don't fill the hands. They are holes.
- Don't move the hands back to the centre, or turn them to another time: they would stop reading as `¬`.
- Don't rotate, stretch, outline or shadow the mark.
- Don't type the wordmark in a font. Use the files.
- Don't use the light wordmark on a dark surface, or the dark one on light: the letters disappear.
