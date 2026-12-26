import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "vite";
import { homePage } from "./src/render/home.js";
import { notFoundPage } from "./src/render/not-found.js";
import { sitemap } from "./src/render/sitemap.js";
import { toolPage } from "./src/render/tool.js";
import { updatesPage } from "./src/render/updates.js";

const root = import.meta.dirname;
const readJson = (path) => JSON.parse(readFileSync(resolve(root, path), "utf8"));

const data = readJson("data/tools.json");
const built = data.ours
  .filter((tool) => tool.status === "built")
  .map((tool) => ({
    ...tool,
    bench: readJson(`data/benchmarks/${tool.id}.json`),
    releases: readJson(`data/releases/${tool.id}.json`),
  }));

const generated = new Map([
  ["updates/", () => updatesPage(built)],
  ...built.map((tool) => [`tools/${tool.id}/`, () => toolPage(tool, built)]),
]);

const fill = (template, page) =>
  template
    .replace("<!--head-->", () => page.head)
    .replace("<!--body-->", () => page.body);

function pages() {
  return {
    name: "oxiport-pages",
    enforce: "post",
    configureServer(server) {
      server.middlewares.use(async (request, response, next) => {
        const path = new URL(request.url, "http://localhost").pathname;
        const render = generated.get(path.slice(1));
        if (!render) return next();
        const template = readFileSync(resolve(root, "tool.html"), "utf8");
        const html = await server.transformIndexHtml(path, fill(template, render()));
        response.setHeader("Content-Type", "text/html");
        response.end(html);
      });
    },
    transformIndexHtml: {
      order: "pre",
      handler(html, { path }) {
        if (path === "/index.html") return fill(html, homePage(data, built));
        if (path === "/404.html") return fill(html, notFoundPage());
        return html;
      },
    },
    generateBundle: {
      order: "post",
      handler(_, bundle) {
        const template = bundle["tool.html"].source.toString();
        for (const [path, render] of generated) {
          this.emitFile({ type: "asset", fileName: `${path}index.html`, source: fill(template, render()) });
        }
        this.emitFile({ type: "asset", fileName: "sitemap.xml", source: sitemap(built) });
        delete bundle["tool.html"];
      },
    },
  };
}

export default defineConfig({
  plugins: [tailwindcss(), pages()],
  build: {
    assetsInlineLimit: 0,
    rollupOptions: {
      input: ["index.html", "tool.html", "404.html"].map((file) => resolve(root, file)),
    },
  },
});
