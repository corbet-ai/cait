#!/usr/bin/env node
// cdp.mjs shot|dom|eval — one-shot Chromium CDP runs. Always kills the browser.
import { spawn } from "child_process";
import fs from "fs";
import path from "path";
import os from "os";

const CHROMIUM = process.env.CDP_CHROMIUM || "/usr/bin/chromium";
const PORT = process.env.CDP_PORT || "9333";
const stateHome = process.env.XDG_STATE_HOME || path.join(os.homedir(), ".local", "state");
const PROFILE = process.env.CDP_PROFILE || path.join(stateHome, "cdp-browser", "profile");
const SHOT_DEFAULT = path.join(stateHome, "cdp-browser", "shot.png");
const HEADED = process.env.HEADED === "1";

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

function launch(url) {
  for (const d of [PROFILE, path.dirname(SHOT_DEFAULT)]) { fs.mkdirSync(d, { recursive: true, mode: 0o700 }); fs.chmodSync(d, 0o700); }
  const args = [
    ...(HEADED ? [] : ["--headless=new", "--no-sandbox", "--disable-gpu"]),
    `--remote-debugging-port=${PORT}`,
    "--no-first-run",
    "--no-default-browser-check",
    `--user-data-dir=${PROFILE}`,
    "about:blank",
  ];
  const child = spawn(CHROMIUM, args, { stdio: "ignore", detached: true });
  child.unref();
  return child;
}

async function cdp(path_, method, params) {
  const res = await fetch(`http://127.0.0.1:${PORT}${path_}`, {
    method: method ? "POST" : "GET",
    headers: { "content-type": "application/json" },
    body: method ? JSON.stringify({ ...params, id: 1 }) : undefined,
  });
  return res.json();
}

async function waitDebugger(timeoutMs = 20000) {
  const t0 = Date.now();
  while (Date.now() - t0 < timeoutMs) {
    try {
      const targets = await (await fetch(`http://127.0.0.1:${PORT}/json/list`)).json();
      if (Array.isArray(targets)) return targets;
    } catch {}
    await sleep(250);
  }
  throw new Error("debugger endpoint never came up");
}

async function withPage(url, fn) {
  const targets = await waitDebugger();
  let page = targets.find((t) => t.type === "page");
  if (!page) throw new Error("no page target");
  const ws = new WebSocket(page.webSocketDebuggerUrl, { maxPayload: 256 * 1024 * 1024 });
  let id = 0;
  const pending = new Map();
  const failPending = (err) => { for (const { rej, timer } of pending.values()) { clearTimeout(timer); rej(err); } pending.clear(); };
  await new Promise((res, rej) => { ws.onopen = res; ws.onerror = () => rej(new Error("websocket error")); ws.onclose = () => rej(new Error("websocket closed")); });
  ws.onerror = () => failPending(new Error("websocket error"));
  ws.onclose = () => failPending(new Error("websocket closed"));
  ws.onmessage = (ev) => {
    const msg = JSON.parse(ev.data);
    if (msg.id && pending.has(msg.id)) { const p = pending.get(msg.id); clearTimeout(p.timer); pending.delete(msg.id); p.res(msg); }
  };
  // Five minutes: an evaluated script may wait for its page that long; without a limit a lost reply hung for ever.
  const send = (m, p) => new Promise((res, rej) => {
    const i = ++id;
    const timer = setTimeout(() => { if (pending.has(i)) { pending.delete(i); rej(new Error("cdp timeout: " + m)); } }, 300000);
    pending.set(i, { res, rej, timer });
    try { ws.send(JSON.stringify({ id: i, method: m, params: p })); } catch (e) { clearTimeout(timer); pending.delete(i); rej(e); }
  });
  try {
    await send("Page.enable", {});
    await send("Runtime.enable", {});
    await send("Page.navigate", { url });
    await sleep(HEADED ? 4000 : 2500);
    return await fn(send);
  } finally {
    ws.close();
  }
}

async function focusEl(send, sel, select = false) {
  const act = select ? "e.focus(); if (e.select) e.select();" : "e.focus();";
  const r = await send("Runtime.evaluate", {
    expression: `(()=>{const e=document.querySelector(${JSON.stringify(sel)});if(!e)return false;${act}return true;})()`,
    returnByValue: true,
  });
  if (r.error || r.result?.exceptionDetails || r.result?.result?.value !== true) {
    throw new Error("no such element: " + sel);
  }
}

// The one browser this process started. It is killed by its exact process group (spawn is detached, so the child leads its own group),
// never by a command-line pattern: a pattern would also hit any other browser on the same debugging port.
let browser = null;
async function killBrowser() {
  if (!browser) return;
  const pid = browser.pid;
  browser = null;
  try { process.kill(-pid, "SIGTERM"); } catch {}
  const t0 = Date.now();
  while (Date.now() - t0 < 8000) { await sleep(500); try { process.kill(-pid, 0); } catch { return; } }
  try { process.kill(-pid, "SIGKILL"); } catch {}
}
for (const sig of ["SIGINT", "SIGTERM"]) process.on(sig, () => { killBrowser().finally(() => process.exit(130)); });

async function main() {
  const [cmd, url, arg] = process.argv.slice(2);
  if (!cmd || !url) { console.error("usage: cdp.mjs shot|dom|eval|fill|click|upload|text <url> [arg]"); process.exit(2); }
  const child = launch(url);
  browser = child;
  try {
    if (cmd === "shot") {
      const out = arg || SHOT_DEFAULT;
      const rawW = process.argv[5];
      const parsedW = rawW !== undefined ? parseInt(rawW, 10) : NaN;
      const width = Number.isFinite(parsedW) && parsedW > 0 ? parsedW : 1280;
      await withPage(url, async (send) => {
        await send("Emulation.setDeviceMetricsOverride", { width, height: 900, deviceScaleFactor: 1, mobile: false });
        await sleep(800);
        const r = await send("Page.captureScreenshot", { format: "png" });
        fs.writeFileSync(out, Buffer.from(r.result.data, "base64"));
        console.log(out);
      });
    } else if (cmd === "dom") {
      await withPage(url, async (send) => {
        const r = await send("Runtime.evaluate", { expression: "document.documentElement.outerHTML", returnByValue: true });
        process.stdout.write(r.result.result.value || "");
      });
    } else if (cmd === "eval") {
      await withPage(url, async (send) => {
        const r = await send("Runtime.evaluate", { expression: arg || "document.title", returnByValue: true });
        console.log(JSON.stringify(r.result.result.value ?? null));
      });
    } else if (cmd === "text") {
      await withPage(url, async (send) => {
        const r = await send("Runtime.evaluate", { expression: "document.body.innerText.slice(0,4000)", returnByValue: true });
        process.stdout.write((r.result.result.value || "") + "\n");
      });
    } else if (cmd === "fill") {
      // arg: "selector<TAB>text" — text from env CDP_TEXT when arg has no TAB
      let sel = arg, text = process.env.CDP_TEXT || "";
      if (arg && arg.includes("\t")) [sel, text] = arg.split("\t");
      await withPage(url, async (send) => {
        await focusEl(send, sel);
        await send("Input.insertText", { text });
      });
      console.log("filled " + sel);
    } else if (cmd === "click") {
      await withPage(url, async (send) => {
        const r = await send("Runtime.evaluate", { expression: `(d => { const e = document.querySelector(${JSON.stringify(arg)}); if (!e) return null; const b = e.getBoundingClientRect(); return [b.x + b.width/2, b.y + b.height/2]; })(document)`, returnByValue: true });
        const p = r.result.result.value;
        if (!p) throw new Error("no such element: " + arg);
        await send("Input.dispatchMouseEvent", { type: "mousePressed", x: p[0], y: p[1], button: "left", clickCount: 1 });
        await send("Input.dispatchMouseEvent", { type: "mouseReleased", x: p[0], y: p[1], button: "left", clickCount: 1 });
        await sleep(2500);
      });
      console.log("clicked " + arg);
    } else if (cmd === "upload") {
      // arg: "selector<TAB>filepath"
      const [sel, file] = arg.split("\t");
      await withPage(url, async (send) => {
        const r = await send("DOM.getDocument", { depth: 0 });
        const q = await send("DOM.querySelector", { nodeId: r.result.root.nodeId, selector: sel });
        if (!q.result?.nodeId) throw new Error("no such element: " + sel);
        const sr = await send("DOM.setFileInputFiles", { files: [file], nodeId: q.result.nodeId });
        if (sr.error) throw new Error("setFileInputFiles: " + sr.error.message);
        await sleep(2500);
      });
      console.log("uploaded to " + sel);
    } else if (cmd === "flow") {
      // arg: path to JSON steps file. Step: {fill:[sel], text|env} {click:sel}
      // {shot:file} {sleep:ms} {text:true}. Secrets via env names, never in file.
      const steps = JSON.parse(fs.readFileSync(arg, "utf8"));
      await withPage(url, async (send) => {
        for (const s of steps) {
          if (s.fill) {
            const text = s.env ? (process.env[s.env] || "") : (s.text || "");
            await focusEl(send, s.fill);
            await send("Input.insertText", { text });
          } else if (s.keys) {
            const text = s.env ? (process.env[s.env] || "") : (s.text || "");
            await focusEl(send, s.keys, true);
            for (const ch of text) {
              await send("Input.dispatchKeyEvent", { type: "keyDown", key: ch });
              await send("Input.dispatchKeyEvent", { type: "char", text: ch, unmodifiedText: ch });
              await send("Input.dispatchKeyEvent", { type: "keyUp", key: ch });
              await sleep(120);
            }
          } else if (s.click) {
            const r = await send("Runtime.evaluate", { expression: `(d => { const e = document.querySelector(${JSON.stringify(s.click)}); if (!e) return null; const b = e.getBoundingClientRect(); return [b.x + b.width/2, b.y + b.height/2]; })(document)`, returnByValue: true });
            const p = r.result.result.value;
            if (!p) throw new Error("no such element: " + s.click);
            await send("Input.dispatchMouseEvent", { type: "mousePressed", x: p[0], y: p[1], button: "left", clickCount: 1 });
            await send("Input.dispatchMouseEvent", { type: "mouseReleased", x: p[0], y: p[1], button: "left", clickCount: 1 });
            await sleep(2500);
          } else if (s.shot) {
            const r = await send("Page.captureScreenshot", { format: "png" });
            fs.writeFileSync(s.shot, Buffer.from(r.result.data, "base64"));
          } else if (s.text) {
            const r = await send("Runtime.evaluate", { expression: "document.body.innerText.slice(0,1500)", returnByValue: true });
            console.log("TEXT:" + (r.result.result.value || ""));
          } else if (s.dump) {
            const r = await send("Runtime.evaluate", { expression: `[...document.querySelectorAll(${JSON.stringify(s.dump)})].map(e => e.outerHTML.slice(0,600)).join("\\n---\\n")`, returnByValue: true });
            console.log("DUMP:" + (r.result.result.value || "(none)"));
          } else if (s.jsclick) {
            const r = await send("Runtime.evaluate", { expression: `(()=>{const e=document.querySelector(${JSON.stringify(s.jsclick)});if(!e)return false;e.click();return true;})()`, returnByValue: true });
            if (r.error || r.result?.exceptionDetails || r.result?.result?.value !== true) throw new Error("no such element: " + s.jsclick);
            await sleep(2500);
          } else if (s.goto) {
            await send("Page.navigate", { url: s.goto });
            await sleep(3000);
          } else if (s.js) {
            const r = await send("Runtime.evaluate", { expression: s.js, awaitPromise: true, returnByValue: true });
            console.log("JS:" + JSON.stringify(r.result.result.value ?? r.result.exceptionDetails?.text ?? null).slice(0,500));
          } else if (s.upload) {
            const [sel, file] = s.upload.split("\t");
            const dr = await send("DOM.getDocument", { depth: 0 });
            const qq = await send("DOM.querySelector", { nodeId: dr.result.root.nodeId, selector: sel });
            if (!qq.result?.nodeId) throw new Error("no such element: " + sel);
            const sr = await send("DOM.setFileInputFiles", { files: [file], nodeId: qq.result.nodeId });
            if (sr.error) throw new Error("setFileInputFiles: " + sr.error.message);
            const chk = await send("Runtime.evaluate", { expression: `document.querySelector(${JSON.stringify(sel)}).files.length`, returnByValue: true });
            console.log("upload-immediate-files:" + chk.result.result.value);
            await sleep(1500);
          } else if (s.sleep) { await sleep(s.sleep); }
        }
      });
      console.log("flow done");
    } else { throw new Error("unknown cmd"); }
  } finally {
    await killBrowser();
  }
}
main().catch(async (e) => { console.error("cdp:", e.message); await killBrowser(); process.exit(1); });
