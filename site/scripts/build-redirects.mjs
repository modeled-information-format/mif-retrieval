// Writes site/dist: one page for each address the documentation had here, which
// leads to the page that replaced it in the mif-rs site. GitHub Pages has no
// server redirects, so each page redirects itself and shows a link as well.
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const site = join(dirname(fileURLToPath(import.meta.url)), "..");
const dist = join(site, "dist");
const base = "/mif-retrieval/";
const { newSite, home, redirects } = JSON.parse(readFileSync(join(site, "redirects.json"), "utf8"));
const homeUrl = newSite + home;

const page = ({ title, head, body }) => `<!doctype html>
<html lang="en" data-theme="dark">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${title}</title>
${head}<link rel="icon" href="${base}favicon.svg" type="image/svg+xml">
<link rel="stylesheet" href="${base}mif-brand.css">
<style>
body { margin: 0; background: var(--sl-color-bg); color: var(--mif-text); font: 1rem/1.6 var(--sl-font); }
main { max-width: 40rem; margin: 0 auto; padding: 4rem 1.5rem; }
h1 { font-size: 1.75rem; line-height: 1.2; letter-spacing: -0.02em; }
a { color: var(--mif-machine); overflow-wrap: anywhere; }
</style>
</head>
<body>
<main>
<h1>${title}</h1>
${body}
</main>
</body>
</html>
`;

// The script keeps the part of the address after "#". The refresh serves
// readers without scripts, and is inside noscript so that it cannot overtake it.
const redirect = (url, sentence) =>
  page({
    title: "This page has moved",
    head: `<link rel="canonical" href="${url}">
<script>location.replace(${JSON.stringify(url)} + location.search + location.hash);</script>
<noscript><meta http-equiv="refresh" content="0; url=${url}"></noscript>
`,
    body: `<p>The code and documentation of <code>mif-retrieval</code> are now part of <code>mif-rs</code>.</p>
<p>${sentence} <a href="${url}">${url}</a>.</p>`,
  });

const write = (path, text) => {
  const file = join(dist, path);
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, text);
};

rmSync(dist, { recursive: true, force: true });
for (const [from, to] of Object.entries(redirects)) {
  const kept = from === "" || to !== home;
  write(join(from, "index.html"), redirect(newSite + to, kept ? "Read this page at" : "This page was not kept. Start at"));
}
write(
  "404.html",
  page({
    title: "Page not found",
    head: "",
    body: `<p>The documentation of <code>mif-retrieval</code> is now part of <code>mif-rs</code>. Start at <a href="${homeUrl}">${homeUrl}</a>.</p>`,
  }),
);
for (const name of ["llms.txt", "llms-full.txt", "llms-small.txt"]) {
  write(name, `# mif-retrieval\n\n> The documentation of mif-retrieval is now part of mif-rs.\n\n- [Retrieval documentation](${homeUrl})\n- [This file for mif-rs](${newSite}${name})\n`);
}
cpSync(join(site, "public/favicon.svg"), join(dist, "favicon.svg"));
cpSync(join(site, "src/styles/mif-brand.css"), join(dist, "mif-brand.css"));
console.log(`OK: wrote ${Object.keys(redirects).length} redirect pages to site/dist`);
