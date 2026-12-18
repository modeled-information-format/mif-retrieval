// Makes the Markdown under docs/ read the same on GitHub and on the site.
//
// The documents link to each other the way GitHub follows: by file
// (`../reference/gates.md`, `/docs/specs/graph-rag/design.md`). Astro writes
// an href as it is, and no route ends in `.md`, so each such link is turned
// into the page's route here, at build time. A link to a file outside docs/
// (`../SECURITY.md`, `../../eval/acceptance/run.sh`) goes to that file on
// GitHub. A link to nothing is left as written, for the link check to report.
//
// It also drops a document's first `# Heading`: Starlight writes the title
// from the front matter, and the page would have two.
import { existsSync, statSync } from "node:fs";
import { dirname, join, relative, resolve, sep } from "node:path";

const SCHEME = /^[a-z][a-z0-9+.-]*:/i;

function walk(node, visit) {
  visit(node);
  for (const child of node.children ?? []) walk(child, visit);
}

/** The route of a file under docs/, as Starlight names it. */
export function routeOf(pathInDocs) {
  const parts = pathInDocs
    .replace(/\.mdx?$/, "")
    .split("/")
    .map((part) => part.toLowerCase());
  if (parts.at(-1) === "index") parts.pop();
  return parts.length ? `${parts.join("/")}/` : "";
}

export default function remarkRepoLinks({ repoRoot, base, repoUrl, branch = "main" }) {
  const docsRoot = join(repoRoot, "docs");
  const linkedRoot = join(repoRoot, "site", "src", "content", "docs");
  const prefix = base.endsWith("/") ? base : `${base}/`;

  return (tree, file) => {
    const first = tree.children.findIndex((node) => node.type === "heading");
    if (first >= 0 && tree.children[first].depth === 1) tree.children.splice(first, 1);

    if (!file.path) return;
    // The file is read through the src/content/docs link; find where it really is.
    const source = file.path.startsWith(linkedRoot + sep)
      ? join(docsRoot, relative(linkedRoot, file.path))
      : file.path;

    walk(tree, (node) => {
      if (node.type !== "link" && node.type !== "definition") return;
      const url = node.url ?? "";
      if (!url || url.startsWith("#") || url.startsWith("//") || SCHEME.test(url)) return;
      const cut = url.indexOf("#");
      const path = cut < 0 ? url : url.slice(0, cut);
      const hash = cut < 0 ? "" : url.slice(cut);
      if (!path) return;
      const target = path.startsWith("/")
        ? join(repoRoot, path)
        : resolve(dirname(source), path);
      if (!existsSync(target)) return;
      const inRepo = relative(repoRoot, target).split(sep).join("/");
      if (inRepo.startsWith("..")) return;
      if (target.startsWith(docsRoot + sep) && /\.mdx?$/.test(target)) {
        const inDocs = relative(docsRoot, target).split(sep).join("/");
        node.url = prefix + routeOf(inDocs) + hash;
      } else {
        const kind = statSync(target).isDirectory() ? "tree" : "blob";
        node.url = `${repoUrl}/${kind}/${branch}/${inRepo}${hash}`;
      }
    });
  };
}
