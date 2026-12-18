// A trial of the graph view in a browser: `just view-trial`.
//
// It loads crates/mif-retrieval-mcp/src/view/neighborhood.html in an iframe of
// headless Chrome, as a host of MCP Apps does, and connects it to a real
// `mif-retrieval serve` on an index of the fixture bundle. Every tool call that
// the view makes goes to that server. It runs once in light and once in dark,
// and is driven from the keyboard only.
//
//   node eval/view-trial/trial.mjs <mif-retrieval> <index.db> <out-dir>
//
// It needs `puppeteer-core` and Chrome. It fails with exit code 1 when a check
// does, and writes report.json and one screenshot per theme all the same.
import { spawn } from "node:child_process";
import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { createInterface } from "node:readline";
import path from "node:path";
import puppeteer from "puppeteer-core";

const [program, index, out] = process.argv.slice(2);
if (!out) {
  console.error("usage: trial.mjs <mif-retrieval> <index.db> <out-dir>");
  process.exit(2);
}
const CHROME = process.env.CHROME
  ?? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const here = path.dirname(new URL(import.meta.url).pathname);
const view = readFileSync(
  path.join(here, "../../crates/mif-retrieval-mcp/src/view/neighborhood.html"), "utf8");
mkdirSync(out, { recursive: true });

// The server, spoken to over standard input and output.
const server = spawn(program, ["serve", "--stdio", "--index", index, "--log-level", "off"],
  { stdio: ["pipe", "pipe", "inherit"] });
const answers = new Map();
let sent = 0;
createInterface({ input: server.stdout }).on("line", (line) => {
  const message = JSON.parse(line);
  answers.get(message.id)?.(message);
  answers.delete(message.id);
});
const request = (method, params) => new Promise((resolve) => {
  sent += 1;
  answers.set(sent, resolve);
  server.stdin.write(`${JSON.stringify({ jsonrpc: "2.0", id: sent, method, params })}\n`);
});
const call = async (name, args) =>
  (await request("tools/call", { name, arguments: args })).result;

const checks = [];
const check = (theme, what, passed, found) => {
  checks.push({ theme, what, passed: Boolean(passed), found });
  console.log(`${passed ? "passed" : "FAILED"}  ${theme}: ${what}${found === undefined ? "" : ` (${found})`}`);
};

// WCAG 2 contrast of two CSS colors as the browser computed them.
const luminance = (css) => {
  const [r, g, b] = css.match(/[\d.]+/g).slice(0, 3).map((v) => {
    const c = Number(v) / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
const contrast = (a, b) => {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
};

const host = `<!doctype html><html><body style="margin:0">
<iframe id="app" style="width:1000px;height:760px;border:0"></iframe>
<script>
  const app = document.getElementById("app");
  window.log = [];
  window.addEventListener("message", async (event) => {
    const message = event.data;
    if (event.source !== app.contentWindow || message?.jsonrpc !== "2.0") return;
    window.log.push(message.method ?? "answer");
    if (message.id === undefined) return;
    let result;
    if (message.method === "ui/initialize") {
      result = { protocolVersion: "2026-01-26", hostContext: { theme: window.theme } };
    } else if (message.method === "tools/call") {
      result = await window.toServer(message.params.name, message.params.arguments);
    } else {
      app.contentWindow.postMessage({ jsonrpc: "2.0", id: message.id,
        error: { code: -32601, message: "Method not found" } }, "*");
      return;
    }
    app.contentWindow.postMessage({ jsonrpc: "2.0", id: message.id, result }, "*");
  });
  window.give = (method, params) =>
    app.contentWindow.postMessage({ jsonrpc: "2.0", method, params }, "*");
</script></body></html>`;

const trial = async (browser, theme, start, other) => {
  const page = await browser.newPage();
  await page.setViewport({ width: 1000, height: 760 });
  await page.emulateMediaFeatures([{ name: "prefers-color-scheme", value: theme }]);
  const calls = [];
  await page.exposeFunction("toServer", async (name, args) => {
    calls.push(name);
    return call(name, args);
  });
  await page.setContent(host);
  await page.evaluate((theme, html) => {
    window.theme = theme;
    document.getElementById("app").srcdoc = html;
  }, theme, view);
  const frame = await (await page.waitForSelector("#app")).contentFrame();
  await page.waitForFunction(() => window.log.includes("ui/notifications/initialized"));
  check(theme, "the view starts and tells the host that it is ready", true);

  // A neighborhood, as the server gives it.
  const around = await call("mif_retrieval_expand_neighborhood", { id: start });
  await page.evaluate((params) => window.give("ui/notifications/tool-result", params), around);
  await frame.waitForSelector(".node");
  const state = () => frame.evaluate(() => ({
    nodes: document.querySelectorAll(".node").length,
    columns: document.querySelectorAll(".column").length,
    types: document.querySelectorAll("#types input").length,
    status: document.getElementById("status").textContent,
    focus: document.activeElement?.className === "node" || document.activeElement?.classList?.contains("node")
      ? document.activeElement.firstChild.textContent : document.activeElement?.tagName,
    column: [...document.querySelectorAll(".column")]
      .findIndex((c) => c.contains(document.activeElement)),
    pressed: document.querySelector('.node[aria-pressed="true"]')?.firstChild.textContent ?? null,
    detail: !document.getElementById("detail").hidden,
    text: document.querySelector("#detail pre")?.textContent ?? "",
    theme: document.documentElement.dataset.theme,
  }));
  let now = await state();
  const served = around.structuredContent.untrusted.nodes.length;
  check(theme, "it shows every document of the server's answer", now.nodes === served,
    `${now.nodes} of ${served} in ${now.columns} columns`);
  check(theme, "it has taken the host's theme", now.theme === theme, now.theme);

  // Colors, as the browser computed them.
  const colors = await frame.evaluate(() => {
    const of = (selector, property) =>
      getComputedStyle(document.querySelector(selector))[property];
    return {
      page: of("body", "backgroundColor"), text: of("body", "color"),
      quiet: of("#status", "color"), card: of(".node", "backgroundColor"),
      node: of(".node", "color"),
    };
  });
  const body = contrast(colors.text, colors.page), quiet = contrast(colors.quiet, colors.page);
  const node = contrast(colors.node, colors.card);
  check(theme, "text against the page has a contrast of at least 4.5", body >= 4.5, body.toFixed(1));
  check(theme, "the status line has a contrast of at least 4.5", quiet >= 4.5, quiet.toFixed(1));
  check(theme, "a document's name on its card has a contrast of at least 4.5", node >= 4.5, node.toFixed(1));
  const dark = luminance(colors.page) < 0.2;
  check(theme, "the page is as light or as dark as the theme says",
    dark === (theme === "dark"), colors.page);

  // The keyboard only, from here on.
  await page.focus("#app");
  for (let i = 0; i < 40 && typeof (now = await state()).focus !== "string" || now.column < 0; i += 1) {
    await page.keyboard.press("Tab");
    now = await state();
    if (now.column >= 0) break;
  }
  check(theme, "Tab reaches a document", now.column >= 0, now.focus);
  const first = now.focus;
  await page.keyboard.press("ArrowRight");
  now = await state();
  check(theme, "the right arrow moves to the next column", now.column === 1, now.focus);
  const there = now.focus;
  await page.keyboard.press("ArrowDown");
  const below = await state();
  await page.keyboard.press("ArrowUp");
  now = await state();
  check(theme, "down moves to another document of the column, and up comes back",
    now.focus === there && below.column === 1 && below.focus !== there,
    `${there} / ${below.focus}`);
  await page.keyboard.press("ArrowLeft");
  now = await state();
  check(theme, "the left arrow comes back to the first column", now.focus === first, now.focus);
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Enter");
  await frame.waitForFunction(() => {
    const text = document.querySelector("#detail pre")?.textContent ?? "";
    return text !== "" && text !== "Reading";
  });
  now = await state();
  check(theme, "Enter chooses the document and opens its details",
    now.pressed === there && now.detail, now.pressed);
  check(theme, "its text is read from the server",
    calls.includes("mif_retrieval_get_concept") && now.text.length > 20
      && !now.text.startsWith("The "), `${now.text.length} characters`);
  check(theme, "what a document says is shown as text, not as markup",
    !(await frame.evaluate(() => document.querySelector("#detail pre").children.length)));

  // A relationship type, switched off and on by the keyboard.
  await frame.evaluate(() => document.querySelector("#types input")?.focus());
  await page.keyboard.press("Space");
  const off = await frame.evaluate(() => document.querySelector("#types input").checked);
  await page.keyboard.press("Space");
  const on = await frame.evaluate(() => document.querySelector("#types input").checked);
  check(theme, "Space switches a relationship type off and on", !off && on, `${now.types} types`);

  // The graph around the chosen document, asked for from the view.
  const before = calls.filter((name) => name === "mif_retrieval_expand_neighborhood").length;
  for (let i = 0; i < 60; i += 1) {
    if (await frame.evaluate(() => document.activeElement?.classList.contains("open"))) break;
    await page.keyboard.press("Tab");
  }
  const onButton = await frame.evaluate(() => document.activeElement?.classList.contains("open"));
  check(theme, "Tab reaches \"Show the graph around this one\"", onButton);
  await page.screenshot({ path: path.join(out, `${theme}-neighborhood.png`) });
  await page.keyboard.press("Enter");
  await page.waitForFunction((n) => window.calls?.() > n, {}, before).catch(() => {});
  await frame.waitForFunction((title) =>
    document.activeElement?.classList.contains("node")
      && document.querySelector(".column .node")?.firstChild.textContent === title, {}, there)
    .catch(() => {});
  now = await state();
  const after = calls.filter((name) => name === "mif_retrieval_expand_neighborhood").length;
  check(theme, "Enter on it asks the server and shows the new graph, with the focus on its first document",
    after === before + 1 && now.column === 0 && now.focus === there, `${now.nodes} documents around ${now.focus}`);

  // A path between two documents.
  const way = await call("mif_retrieval_find_path", { from: start, to: other });
  await page.evaluate((params) => window.give("ui/notifications/tool-result", params), way);
  await frame.waitForFunction(() => document.querySelector(".column h2")?.textContent === "From here");
  now = await state();
  check(theme, "it shows a path between two documents", now.columns >= 2 && now.nodes >= 2,
    `${now.nodes} documents in ${now.columns} columns`);
  await page.screenshot({ path: path.join(out, `${theme}-path.png`) });

  // An answer that was refused.
  await page.evaluate(() => window.give("ui/notifications/tool-result", { isError: true }));
  await frame.waitForFunction(() => document.getElementById("status").textContent === "The request was refused");
  check(theme, "a refused request is said so", true);
  await page.close();
};

await request("initialize", { protocolVersion: "2025-06-18", capabilities: {},
  clientInfo: { name: "view-trial", version: "1" } });
server.stdin.write(`${JSON.stringify({ jsonrpc: "2.0", method: "notifications/initialized" })}\n`);

// A document that has relationships, and one that it leads to.
const found = await call("mif_retrieval_search", { query: "copper rings" });
const ids = [];
JSON.stringify(found.structuredContent, (key, value) => {
  if (key === "id" && typeof value === "string") ids.push(value);
  return value;
});
// The one with the most documents around it, and two or more of them one
// step away, so that every arrow key has somewhere to go.
let start, other, most = 0;
for (const id of [...new Set(ids)]) {
  const around = (await call("mif_retrieval_expand_neighborhood", { id })).structuredContent?.untrusted;
  const near = (around?.nodes ?? []).filter((node) => node.hop === 1);
  if (near.length >= 2 && around.nodes.length > most) {
    [start, other, most] = [id, near[near.length - 1].id, around.nodes.length];
  }
}
if (!start) {
  console.error("no document with two or more related documents was found");
  process.exit(2);
}

const browser = await puppeteer.launch({ executablePath: CHROME, headless: true });
const version = await browser.version();
try {
  for (const theme of ["light", "dark"]) await trial(browser, theme, start, other);
} finally {
  await browser.close();
  server.kill();
}
const failed = checks.filter((c) => !c.passed);
writeFileSync(path.join(out, "report.json"),
  `${JSON.stringify({ browser: version, start, other, checks }, null, 1)}\n`);
console.log(`${checks.length - failed.length} of ${checks.length} checks passed in ${version}`);
process.exit(failed.length ? 1 : 0);
