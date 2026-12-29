---
diataxis_type: how-to
title: Build the redirect site
description: Build the pages that lead the old addresses of the documentation to mif-rs, and check them.
---

# Build the redirect site

The documentation of `mif-retrieval` is part of the
[`mif-rs` documentation](https://mif-spec.dev/mif-rs/retrieval/). The site of
this repository holds one page for each address it had before, and each page
leads to its new place. You need Node 24, and
[`just`](https://just.systems) for the short command.

## Build it and check it

```sh
just docs-site
```

This writes `site/dist`. The check then confirms that every page under `docs/`
has a redirect page for its old address, and that every target answers. It
needs the network, and ends with a line that starts `OK`.

## Change where an address leads

Edit `site/redirects.json`. It gives the new page for each old address, below
`https://mif-spec.dev/mif-rs/`. A page without a successor leads to
`retrieval/`, the index of the retrieval documentation.

## How it is published

`.github/workflows/deploy.yml` builds and checks the pages on every push to
`main` and publishes them to GitHub Pages. On a pull request it publishes
nothing.
