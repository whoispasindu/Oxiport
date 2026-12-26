# Oxiport website

A static site built with Vite and Tailwind. Every page is plain HTML at build time.

```sh
npm ci --ignore-scripts
npm run dev
npm test
npm run build
```

## Update a tool

Everything shown comes from `data/`.

- `data/tools.json` lists our tools and the community ports. Set `status` to `planned`, `building` or `built`.
- A `built` tool also needs `data/benchmarks/<id>.json`, with the same numbers as the package README, and gets its own
  page.
- `data/releases/<id>.json` lists the releases of a built tool, newest first, with what changed for users. The first
  release needs no `changes`. Leave out `date`: the Release workflow adds it after the upload, and until then the site
  does not show the entry.
- `downloads` is how often the original is downloaded a month, in millions, from
  [top-pypi-packages](https://hugovk.github.io/top-pypi-packages/). It sets the order of the lists.
- Set `published` to `true` only once the package is on PyPI. Until then the site shows how to build from source.
- Community ports are listed only after a security check of their source, build scripts, dependencies and known
  advisories, and of whether the published package matches its public repository.

## Deploy

Cloudflare Workers Builds, connected to this repository. The Worker name must match `name` in `wrangler.jsonc`.

| Setting | Value |
| --- | --- |
| Production branch | `main` |
| Path | `/site` |
| Build command | `npm run build` |
| Deploy command | `npx wrangler deploy` |

## Address

The site's address is in `SITE` in `src/render/layout.js`, in `public/robots.txt`, and in the READMEs and
`pyproject.toml` files of the packages. Change them all if the site moves. `public/preview.png` is the image shown
when someone shares a link.

`public/google*.html` proves to Google Search Console who owns the site. Keep it, or Google removes the access.

## Fonts

[Inter](https://github.com/rsms/inter) and [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono), both under the
SIL Open Font License 1.1.
