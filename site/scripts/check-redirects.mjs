// Checks site/dist: every page that the site served from docs/ has a redirect
// page, each names the target that redirects.json gives, and every target answers.
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const site = join(dirname(fileURLToPath(import.meta.url)), "..");
const { newSite, home, redirects } = JSON.parse(readFileSync(join(site, "redirects.json"), "utf8"));
const problems = [];

// Starlight's address of a page: its path in docs/, in lower case, without the ending.
const old = readdirSync(join(site, "../docs"), { recursive: true })
  .filter((file) => /\.mdx?$/.test(file))
  .map((file) => file.replaceAll("\\", "/").replace(/\.mdx?$/, "").toLowerCase())
  .map((path) => (path === "index" ? "" : `${path}/`));
for (const path of old) if (!(path in redirects)) problems.push(`docs page without a redirect: ${path}`);

for (const [from, to] of Object.entries(redirects)) {
  if (!old.includes(from)) problems.push(`redirect for an address that never existed: ${from}`);
  const file = join(site, "dist", from, "index.html");
  const url = newSite + to;
  if (!existsSync(file)) {
    problems.push(`not built: ${from}`);
    continue;
  }
  const html = readFileSync(file, "utf8");
  for (const part of [`rel="canonical" href="${url}"`, `location.replace("${url}"`, `content="0; url=${url}"`, `<a href="${url}">`]) {
    if (!html.includes(part)) problems.push(`${from || "(home)"} lacks ${part}`);
  }
}

const answers = async (url) => {
  let last;
  for (let attempt = 1; attempt <= 3; attempt += 1) {
    try {
      const response = await fetch(url, { signal: AbortSignal.timeout(15_000) });
      await response.body?.cancel();
      if (response.status === 200) return;
      last = `status ${response.status}`;
    } catch (error) {
      last = String(error);
    }
    await new Promise((resolve) => setTimeout(resolve, attempt * 1000));
  }
  problems.push(`${url}: ${last}`);
};
const llms = ["llms.txt", "llms-full.txt", "llms-small.txt"];
const targets = [...new Set([home, ...Object.values(redirects), ...llms])].map((to) => newSite + to);
await Promise.all(targets.map(answers));

if (problems.length > 0) {
  console.error(problems.join("\n"));
  process.exit(1);
}
console.log(`OK: ${old.length} old addresses redirect, and all ${targets.length} targets answer 200`);
