---
diataxis_type: how-to
title: Build the documentation site
description: Build and preview the Astro and Starlight site that serves docs/, check its links, and write the two generated reference pages again.
---

# Build the documentation site

The site at <https://modeled-information-format.github.io/mif-retrieval/> is
built from `docs/` by the Astro and Starlight project in `site/`. You need
Node 24 and, for the reference pages, Rust and
[`just`](https://just.systems).

## Build it and check the links

```sh
just docs-site
```

This installs the site's dependencies, builds `site/dist`, and checks every
link and anchor in the built pages. The build ends with `Complete!`, and the
check with a line that starts `OK`.

## Look at it

```sh
cd site
npm run dev        # http://localhost:4321/mif-retrieval/, reloads as you edit
npm run preview    # serves the last build
```

## Write a page

Put the file in the folder of its kind: `docs/tutorials`, `docs/how-to`,
`docs/reference`, or `docs/explanation`. Start it with front matter:

```yaml
---
diataxis_type: how-to
title: A short title
description: One sentence that says what the page is for.
---
```

Link to another page by its file, as GitHub follows it:
`[Architecture](../explanation/architecture.md)`. The build turns such a link
into the page's address, and a link to a file outside `docs/` into its address
on GitHub, so one link works in both places.

## Write the generated pages again

`docs/reference/cli.md` and `docs/reference/mcp-server.md` are written from
the program. After a change to a command, an option, or a tool:

```sh
just docs-reference
```

Commit the two pages with the change.

## How it is published

`.github/workflows/deploy.yml` builds the site on every push to `main` and
publishes it to GitHub Pages. On a pull request that touches `docs/` or
`site/` it builds and checks the links, and publishes nothing.
