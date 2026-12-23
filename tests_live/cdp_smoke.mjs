// Live smoke test: drives the running Tauri app through WebView2's CDP port.
// Usage: node cdp_smoke.mjs [port]
const port = process.argv[2] || "9222";
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const isPortal = (t) => t.type === "page" && t.url.startsWith("http://127.0.0.1:");
let targets = [];
for (let i = 0; i < 30; i++) {
  try {
    targets = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
    if (targets.some(isPortal)) break;
  } catch {}
  await sleep(1000);
}
const page = targets.find(isPortal);
if (!page) { console.log("FAIL no portal page on CDP port"); process.exit(2); }
console.log("page:", page.url);

const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((r, j) => { ws.onopen = r; ws.onerror = j; });
let id = 0; const pending = new Map(); const consoleLog = [];
ws.onmessage = (ev) => {
  const m = JSON.parse(ev.data);
  if (m.id && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); }
  if (m.method === "Runtime.consoleAPICalled") consoleLog.push(`${m.params.type}: ${m.params.args.map((a) => a.value ?? a.description).join(" ")}`);
  if (m.method === "Runtime.exceptionThrown") consoleLog.push(`EXCEPTION: ${m.params.exceptionDetails.exception?.description ?? m.params.exceptionDetails.text}`);
};
const send = (method, params = {}) => new Promise((r) => { const i = ++id; pending.set(i, r); ws.send(JSON.stringify({ id: i, method, params })); });
const ev = async (expr) => (await send("Runtime.evaluate", { expression: expr, awaitPromise: true, returnByValue: true })).result?.result?.value;

await send("Runtime.enable");
await send("Page.reload"); await sleep(4000);

const results = [];
const check = (name, ok, detail) => { results.push({ name, ok, detail }); console.log(`${ok ? "PASS" : "FAIL"} ${name} :: ${detail}`); };

const pages = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).filter((t) => t.type === "page");
check("one window", pages.length === 1, pages.map((p) => p.url).join(" "));
const tabs = await ev(`[...document.querySelectorAll('#tabs [data-t]')].map(b=>b.dataset.t)`);
const want = ["studio", "chat", "code", "templates", "gallery", "music", "home", "image", "models", "settings"];
check("all tabs", want.every((t) => tabs?.includes(t)), JSON.stringify(tabs));
const tiles = await ev(`[...document.querySelectorAll('#hero .ht')].map(b=>b.dataset.go)`);
check("home tiles", ["image", "video", "3d", "music", "chat", "code", "gallery", "comfy", "models"].every((t) => tiles?.includes(t)), JSON.stringify(tiles));
await ev(`show('studio'); document.querySelector('#hero [data-go=chat]').click()`);
await sleep(2000);
const chat = await ev(`document.getElementById('chat').classList.contains('on') && document.getElementById('hc-state').textContent`);
check("chat tile opens Chat", !!chat && !/Checking|Could not reach/.test(chat), chat);
await ev(`show('studio'); document.querySelector('#hero [data-go=code]').click()`);
await sleep(2000);
const tree = await ev(`document.getElementById('code').classList.contains('on') && document.getElementById('cd-tree').textContent`);
check("code tile opens Code", !!tree, String(tree).slice(0, 120));
const shot = await send("Page.captureScreenshot", { format: "png" });
if (shot.result?.data) { const fs = await import("node:fs"); fs.writeFileSync(new URL("./live_screenshot.png", import.meta.url), Buffer.from(shot.result.data, "base64")); console.log("screenshot saved"); }

const fatal = consoleLog.filter((l) => /^(error|EXCEPTION)/.test(l));
check("no script errors", fatal.length === 0, fatal.join(" | ") || "none");
ws.close();
process.exit(results.every((r) => r.ok) ? 0 : 1);
