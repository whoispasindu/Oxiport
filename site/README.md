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
- Set `published` to `true` only once the package is on PyPI. Until then the site shows how to build from source.
- Community ports must pass the security check in [AGENTS.md](../AGENTS.md) first.

## Deploy

Cloudflare Pages, connected to this repository:

| Setting | Value |
| --- | --- |
| Production branch | `main` |
| Root directory | `site` |
| Build command | `npm run build` |
| Output directory | `dist` |

## Fonts

[Inter](https://github.com/rsms/inter) and [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono), both under the
SIL Open Font License 1.1.
