import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { test } from "node:test";
import { homePage } from "../src/render/home.js";
import { html } from "../src/render/html.js";
import { SITE } from "../src/render/layout.js";
import { notFoundPage } from "../src/render/not-found.js";
import { sitemap } from "../src/render/sitemap.js";
import { toolPage } from "../src/render/tool.js";

const root = resolve(import.meta.dirname, "..");
const read = (path) => readFileSync(resolve(root, path), "utf8");
const data = JSON.parse(read("data/tools.json"));
const built = data.ours
  .filter((tool) => tool.status === "built")
  .map((tool) => ({ ...tool, bench: JSON.parse(read(`data/benchmarks/${tool.id}.json`)) }));

test("ids and names are unique", () => {
  for (const names of [data.ours.map(({ id }) => id), data.community.map(({ name }) => name)]) {
    assert.equal(new Set(names).size, names.length);
  }
});

test("every entry has the fields its card shows", () => {
  for (const tool of data.ours) {
    assert.match(tool.id, /^[a-z0-9]+$/);
    assert.ok(["built", "building", "planned"].includes(tool.status), tool.id);
    assert.ok(tool.replaces && tool.does && tool.original.startsWith("https://"), tool.id);
  }
  for (const port of data.community) {
    assert.match(port.name, /^[a-z0-9-]+$/);
    assert.match(port.version, /^\d+(\.\d+)+$/);
    assert.ok(port.replaces.length && port.source.startsWith("https://github.com/"), port.name);
  }
});

test("benchmarks match the package README", () => {
  for (const { id, bench } of built) {
    const readme = read(`../packages/${id}/README.md`);
    for (const { original_ms, port_ms, speedup } of bench.results) {
      const row = `| ${original_ms} ms | ${port_ms} ms | ${speedup}x |`;
      assert.ok(readme.includes(row), `${id} README has no "${row}"`);
    }
  }
});

test("built tools have a package folder", () => {
  for (const { id } of built) assert.ok(existsSync(resolve(root, `../packages/${id}/COMPAT.md`)), id);
});

test("an unpublished tool is never offered by its PyPI name", () => {
  const tool = { ...built[0], published: false };
  for (const { body } of [homePage(data, [tool]), toolPage(tool)]) {
    assert.ok(!body.includes(`pip install ${tool.package}`));
  }
  assert.ok(toolPage({ ...tool, published: true }).body.includes(`pip install ${tool.package}`));
});

test("request form fields exist in the issue form", () => {
  const form = read("../.github/ISSUE_TEMPLATE/request-tool.yml");
  const { body } = homePage(data, built);
  for (const field of ["library", "reason"]) {
    assert.ok(form.includes(`id: ${field}`));
    assert.ok(body.includes(`name="${field}"`));
  }
});

test("search engines and link previews get one address per page", () => {
  const pages = [["/", homePage(data, built)], ...built.map((tool) => [`/tools/${tool.id}/`, toolPage(tool)])];
  const listed = [...sitemap(built).matchAll(/<loc>(.*?)<\/loc>/g)].map(([, address]) => address);
  assert.deepEqual(listed, pages.map(([path]) => SITE + path));
  for (const [path, { head }] of pages) {
    assert.ok(head.includes(`<link rel="canonical" href="${SITE}${path}" />`), path);
    assert.ok(head.includes(`content="${SITE}/preview.png"`), path);
    assert.ok(!head.includes("noindex"), path);
  }
  assert.ok(notFoundPage().head.includes("noindex"));
  assert.ok(read("public/robots.txt").includes(`Sitemap: ${SITE}/sitemap.xml`));
});

test("the preview image has the size its tags give", () => {
  const image = readFileSync(resolve(root, "public/preview.png"));
  assert.deepEqual([image.readUInt32BE(16), image.readUInt32BE(20)], [1200, 630]);
});

test("every package links to its page", () => {
  for (const { id } of built) {
    const address = `${SITE}/tools/${id}/`;
    assert.ok(read(`../packages/${id}/README.md`).includes(address), id);
    assert.ok(read(`../packages/${id}/pyproject.toml`).includes(`Homepage = "${address}"`), id);
  }
});

test("values are escaped", () => {
  assert.equal(String(html`<p>${"<script>"}${[html`<b>${"&"}</b>`]}</p>`), "<p>&lt;script&gt;<b>&amp;</b></p>");
});
