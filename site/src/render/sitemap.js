import { SITE } from "./layout.js";

/** Lists the home page, the updates and every built tool's page for search engines. */
export const sitemap = (built) => {
  const paths = ["/", "/updates/", ...built.map(({ id }) => `/tools/${id}/`)];
  return `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
${paths.map((path) => `  <url><loc>${SITE}${path}</loc></url>`).join("\n")}
</urlset>
`;
};
