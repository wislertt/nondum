# Docs

This directory is a [Mintlify](https://mintlify.com) site for the users of nondum. It is not published yet. `MintlifySpace` adds `bake docs` (dev server) and `bake docs-check` (broken links, also run by `bake lint --slow`).

Until the site is live, the root `README.md` stays the full guide. A change to how nondum is used goes in both.

## Examples

Each `console` block is the output of the program on the folder of `getting-started/quickstart.mdx`. When the output changes, run the command in that folder and copy what it prints.

## Agent surfaces

Once the site is live, Mintlify serves these for AI agents:

- `llms.txt` and `llms-full.txt`, made from the navigation in `docs.json`.
- `/mcp`, a search MCP server over the docs.
- `skill.md`, which is written by hand and replaces the one Mintlify would make. It is served as it is, so it cannot hold MDX components.

`markdown.instructions` in `docs.json` goes into `llms.txt`, `llms-full.txt` and every Markdown page export.

## Fill in when the site goes live

These need the address of the site, so they are left out:

- `docs.json`, `seo.metatags`: `canonical`, and `og:image` as the full address of `/img/brand/og-card-light.png`.
- `docs.json`, `seo.organization`: `url`.
- `skill.md`: `docs` under `metadata`, and a section with the addresses of `llms.txt`, `llms-full.txt` and `/mcp`.
- The package manifests: `homepage` in `rust/Cargo.toml`, `Documentation` under `[project.urls]` in `python/pyproject.toml`, and `homepage` in `nodejs/package.json`.
- The root `README.md`: a link to the site, and only a short guide.
- This file: the address, and no more rule to write each change twice.
