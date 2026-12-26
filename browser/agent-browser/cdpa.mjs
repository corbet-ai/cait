// cdpa.mjs: attach to a running Chromium's CDP (default 127.0.0.1:9334, the tunnel port; set CDP to another base) and act on one tab.
// usage: node cdpa.mjs list | nav <tab> <url> | eval <tab> <js> | shot <tab> <file.png> | text <tab>
//        | fill <tab> <js-returning-element> [<text>]   (bring to front, focus, real keystrokes; text from CDP_TEXT when the argument is missing — use it for secrets, never in argv)
//        | click <tab> <js-returning-element> | upload <tab> <js-returning-file-input> <path on the browser's machine>
import { writeFileSync } from 'node:fs';
const base = process.env.CDP || 'http://127.0.0.1:9334';
const [cmd, tab, arg] = process.argv.slice(2);
const tabs = await fetch(`${base}/json/list`).then(r => r.json()).catch(e => {
  console.error(`no browser answers at ${base} (${e.cause?.code ?? e.message})`); process.exit(3);
});
if (cmd === 'list') { for (const t of tabs) if (t.type === 'page') console.log(t.id.slice(0, 8), t.url.slice(0, 100)); process.exit(0); }
const t = tabs.find(x => x.id.startsWith(tab));
if (!t) { console.error('no tab', tab); process.exit(2); }
const ws = new WebSocket(t.webSocketDebuggerUrl);
let id = 0; const pending = new Map();
ws.onmessage = e => { const m = JSON.parse(e.data); if (m.id && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); } };
await new Promise(r => ws.onopen = r);
const send = (method, params = {}) => new Promise(r => { const i = ++id; pending.set(i, r); ws.send(JSON.stringify({ id: i, method, params })); });
const evalJs = async js => { const r = await send('Runtime.evaluate', { expression: js, awaitPromise: true, returnByValue: true }); return r.result?.result?.value ?? r.result?.exceptionDetails?.exception?.description ?? r.result?.exceptionDetails?.text; };
if (cmd === 'nav') { await send('Page.navigate', { url: arg }); await new Promise(r => setTimeout(r, 4000)); console.log(await evalJs('location.href')); }
else if (cmd === 'eval') { const v = await evalJs(arg); console.log(typeof v === 'string' ? v : JSON.stringify(v)); }
else if (cmd === 'fill') {
  const sel = process.argv[4], txt = process.argv[5] ?? process.env.CDP_TEXT ?? '';
  await send('Page.bringToFront');
  await send('Runtime.evaluate', { expression: '(()=>{const e=(' + sel + '); e.focus(); if(e.select) e.select(); return !!e})()' });
  await send('Input.insertText', { text: txt }); await new Promise(r => setTimeout(r, 600));
  console.log('filled', String(await evalJs('(' + sel + ').value')).length, 'chars');
}
else if (cmd === 'click') { // click <tab> <js-returning-element>: a trusted mouse click at the element's centre
  const sel = process.argv[4];
  await send('Page.bringToFront');
  const box = await evalJs('(()=>{const e=(' + sel + '); e.scrollIntoView({block:"center"}); const r=e.getBoundingClientRect(); return JSON.stringify({x:r.x+r.width/2,y:r.y+r.height/2})})()');
  const { x, y } = JSON.parse(box);
  for (const type of ['mouseMoved', 'mousePressed', 'mouseReleased']) await send('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1 });
  console.log('clicked at', Math.round(x), Math.round(y)); }
else if (cmd === 'upload') { // upload <tab> <js-returning-file-input> <path on the BROWSER's machine>: sets the input's file, as if chosen in the dialog
  const sel = process.argv[4], file = process.argv[5];
  const r = await send('Runtime.evaluate', { expression: '(' + sel + ')', returnByValue: false });
  const objectId = r.result?.result?.objectId;
  if (!objectId) { console.error('no element for', sel); process.exit(3); }
  const u = await send('DOM.setFileInputFiles', { files: [file], objectId });
  console.log(u.error ? 'upload failed: ' + u.error.message : 'file set');
  await new Promise(r => setTimeout(r, 1500));
}
else if (cmd === 'text') { console.log(await evalJs('document.body.innerText.slice(0,3000)')); }
else if (cmd === 'shot') { const r = await send('Page.captureScreenshot', { format: 'png' }); writeFileSync(arg, Buffer.from(r.result.data, 'base64')); console.log('saved', arg); }
ws.close(); process.exit(0);
