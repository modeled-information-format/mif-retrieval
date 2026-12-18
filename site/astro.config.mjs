import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { defineConfig } from "astro/config";
import { unified } from "@astrojs/markdown-remark";
import starlight from "@astrojs/starlight";
import starlightLlmsTxt from "starlight-llms-txt";
import astroMermaid from "astro-mermaid";
import remarkRepoLinks from "./src/plugins/remark-repo-links.mjs";

// mif-retrieval documentation site: Astro + Starlight, modeled on the sites of
// mif-rs and the mif-docs plugin (the same llms.txt, Mermaid, and mif-brand
// wiring, at the same Astro 7 / Starlight 0.41 majors). Deployed to project
// Pages at /mif-retrieval. The repository's docs/ tree is the content, read
// through the src/content/docs link.
const repoRoot = join(dirname(fileURLToPath(import.meta.url)), "..");
const base = "/mif-retrieval";
const githubRepo = "https://github.com/modeled-information-format/mif-retrieval";

export default defineConfig({
  site: "https://modeled-information-format.github.io",
  base,
  // docs/ is linked into src/content/docs. Without preserveSymlinks, Vite
  // resolves an MDX file (the splash index.mdx) to its real path at the
  // repository root, where imports such as `@astrojs/starlight/components`
  // cannot be resolved: there is no node_modules there.
  vite: { resolve: { preserveSymlinks: true } },
  // The link rewriting is a remark plugin, so Markdown is rendered by the
  // unified processor of @astrojs/markdown-remark (a dependency of this site;
  // Astro 7 no longer installs it by default). astro-mermaid adds its own
  // remark plugin to the same processor.
  markdown: {
    processor: unified({
      remarkPlugins: [[remarkRepoLinks, { repoRoot, base, repoUrl: githubRepo }]],
    }),
  },
  integrations: [
    astroMermaid(),
    starlight({
      plugins: [starlightLlmsTxt()],
      title: "mif-retrieval",
      description:
        "Hybrid and graph retrieval over Modeled Information Format (MIF) documents: one derived index, a command line, and a Model Context Protocol server.",
      customCss: ["./src/styles/mif-brand.css"],
      favicon: "/favicon.svg",
      logo: {
        light: "./src/assets/logo-light.svg",
        dark: "./src/assets/logo-dark.svg",
        replacesTitle: true,
      },
      social: [{ icon: "github", label: "GitHub", href: githubRepo }],
      sidebar: [
        { label: "Tutorials", items: [{ autogenerate: { directory: "tutorials" } }] },
        { label: "How-to guides", items: [{ autogenerate: { directory: "how-to" } }] },
        { label: "Reference", items: [{ autogenerate: { directory: "reference" } }] },
        { label: "Explanation", items: [{ autogenerate: { directory: "explanation" } }] },
        {
          label: "Specs",
          items: [
            {
              label: "Working concept",
              items: [
                { label: "Requirements", link: "/specs/graph-rag/requirements/" },
                { label: "Design and decision log", link: "/specs/graph-rag/design/" },
                { label: "Tasks", link: "/specs/graph-rag/tasks/" },
              ],
            },
            {
              label: "Team and enterprise scale",
              items: [
                { label: "Requirements", link: "/specs/graph-rag-scale/requirements/" },
                { label: "Design", link: "/specs/graph-rag-scale/design/" },
                { label: "Tasks", link: "/specs/graph-rag-scale/tasks/" },
              ],
            },
          ],
        },
        {
          label: "Proposals to the specification",
          collapsed: true,
          items: [{ autogenerate: { directory: "proposals" } }],
        },
        {
          label: "Audits",
          collapsed: true,
          items: [{ autogenerate: { directory: "audits" } }],
        },
        {
          label: "MIF ecosystem",
          items: [
            { label: "MIF home", link: "https://modeled-information-format.github.io/" },
            { label: "Ecosystem docs", link: "https://modeled-information-format.github.io/docs/" },
            { label: "mif-rs", link: "https://modeled-information-format.github.io/mif-rs/" },
            { label: "mif-release", link: "https://modeled-information-format.github.io/mif-release/" },
            { label: "mif-docs plugin", link: "https://modeled-information-format.github.io/mif-docs-plugin/" },
            { label: "Ontology corpus", link: "https://modeled-information-format.github.io/ontologies/" },
            { label: "Research harness", link: "https://modeled-information-format.github.io/research-harness-template/" },
            { label: "Plugin marketplace", link: "https://modeled-information-format.github.io/claude-code-plugins/" },
            { label: "Structured MADR", link: "https://smadr.dev/" },
            { label: "Specification (mif-spec.dev)", link: "https://mif-spec.dev/" },
          ],
        },
      ],
    }),
  ],
});
