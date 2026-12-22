import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "vite";
import { homePage } from "./src/render/home.js";
import { notFoundPage } from "./src/render/not-found.js";
import { sitemap } from "./src/render/sitemap.js";
import { toolPage } from "./src/render/tool.js";

const root = import.meta.dirname;
const readJson = (path) => JSON.parse(readFileSync(resolve(root, path), "utf8"));

const data = readJson("data/tools.json");
const built = data.ours
  .filter((tool) => tool.status === "built")
  .map((tool) => ({ ...tool, bench: readJson(`data/benchmarks/${tool.id}.json`) }));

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
        const tool = built.find(({ id }) => path === `/tools/${id}/`);
        if (!tool) return next();
        const template = readFileSync(resolve(root, "tool.html"), "utf8");
        const html = await server.transformIndexHtml(path, fill(template, toolPage(tool, built)));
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
        for (const tool of built) {
          this.emitFile({
            type: "asset",
            fileName: `tools/${tool.id}/index.html`,
            source: fill(template, toolPage(tool, built)),
          });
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
