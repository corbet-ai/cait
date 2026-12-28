#!/usr/bin/env bash
# Tests for agent-browser and the two .mjs files with fake programs (no browser, no network). Run: bash browser/test.sh
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
t=$(mktemp -d "${TMPDIR:-/tmp}/browser-test.XXXXXX")
trap 'find "$t" -mindepth 1 -delete 2>/dev/null; rmdir "$t" 2>/dev/null' EXIT
mkdir -p "$t/bin" "$t/home"
node=$(command -v node)   # the real one: a fake stands before it in PATH below
fail=0; ok() { echo "ok    $1"; }; bad() { echo "FAIL  $1"; fail=1; }

# fake chromium/systemctl/systemd-run/ssh/node: record argv, one argument per line, to $FAKE_LOG.<prog>
for prog in chromium systemctl systemd-run ssh node pgrep; do
  cat > "$t/bin/$prog" <<'S'
#!/usr/bin/env bash
p=${0##*/}
{ echo "== $p"; printf '%s\n' "$@"; } >> "$FAKE_LOG"
# systemctl --user is-active: report inactive so systemd-run runs
[ "$p" = systemctl ] && exit 1
[ "$p" = pgrep ] && exit 1
exit 0
S
  chmod +x "$t/bin/$prog"
done
export FAKE_LOG="$t/log" PATH="$t/bin:$PATH" HOME="$t/home" AGENT_BROWSER_SETTINGS="$t/no-settings"
mkdir -p "$t/remote"
# local case: profile path with a space, no urls -> chromium must get no empty argument; profile stays one word
: > "$FAKE_LOG"
AGENT_BROWSER_PROFILE="$t/prof ile" bash "$here/agent-browser/agent-browser" start >/dev/null 2>"$t/err" || true
# the remote heredoc runs via bash -s with argv; fake systemd-run records chromium args after it; check no empty line and profile path present as one argument prefix
if grep -q '^$' "$FAKE_LOG"; then bad "local start: empty argument passed"; else ok "local start without urls: no empty argument"; fi
grep -q -- "--user-data-dir=" "$FAKE_LOG" && ok "local start: user-data-dir passed" || bad "local start: no user-data-dir (log: $(cat "$FAKE_LOG"))"
grep -qF "$t/prof ile" "$FAKE_LOG" && ok "local start: profile with space kept as one word" || bad "local start: profile with space split (log: $(cat "$FAKE_LOG"))"
# with a url: url present, still no empty argument
: > "$FAKE_LOG"
AGENT_BROWSER_PROFILE="$t/prof ile" bash "$here/agent-browser/agent-browser" start "https://example.com/a b" >/dev/null 2>&1 || true
grep -qF "https://example.com/a b" "$FAKE_LOG" && ok "local start with url: url kept as one word" || bad "local start url (log: $(cat "$FAKE_LOG"))"
grep -q '^$' "$FAKE_LOG" && bad "local start with url: empty argument" || ok "local start with url: no empty argument"
# the default profile on this machine: under HOME, not in a folder called $HOME
: > "$FAKE_LOG"
( cd "$t" && bash "$here/agent-browser/agent-browser" start >/dev/null 2>&1 )
grep -qxF -- "--user-data-dir=$t/home/.local/state/agent-browser/profile" "$FAKE_LOG" && [ ! -e "$t/\$HOME" ] && ok "local start: default profile under HOME" || bad "local start: default profile (log: $(cat "$FAKE_LOG"))"
# remote case: like the real ssh, the fake joins its arguments with spaces and lets a shell read them
cat > "$t/bin/ssh" <<'S'
#!/usr/bin/env bash
{ echo "== ssh"; printf '%s\n' "$@"; } >> "$FAKE_LOG"
while [ $# -gt 0 ]; do case $1 in -o) shift 2 ;; -f | -N) shift ;; -L) exit 0 ;; *) break ;; esac; done
shift; [ $# -gt 0 ] || exit 0
exec sh -c "$*"
S
: > "$FAKE_LOG"
AGENT_BROWSER_HOST="user@host" AGENT_BROWSER_PROFILE="$t/prof ile" bash "$here/agent-browser/agent-browser" start "https://example.com/?a=1&touch=x" "https://example.com/;touch $t/ran" >/dev/null 2>&1
grep -qxF "https://example.com/?a=1&touch=x" "$FAKE_LOG" && grep -qxF "https://example.com/;touch $t/ran" "$FAKE_LOG" && [ ! -e "$t/ran" ] && ok "remote start: addresses arrive whole, nothing in them runs" || bad "remote start: addresses (log: $(cat "$FAKE_LOG"))"
grep -qxF -- "--user-data-dir=$t/prof ile" "$FAKE_LOG" && ok "remote start: profile with space kept as one word" || bad "remote start: profile split (log: $(cat "$FAKE_LOG"))"
: > "$FAKE_LOG"
AGENT_BROWSER_HOST="user@host" bash "$here/agent-browser/agent-browser" start >/dev/null 2>&1
grep -qxF -- "--user-data-dir=$t/home/.local/state/agent-browser/profile" "$FAKE_LOG" && ! grep -q '^$' "$FAKE_LOG" && ok "remote start: default profile, no empty argument" || bad "remote start default (log: $(cat "$FAKE_LOG"))"

: > "$FAKE_LOG"
bash "$here/agent-browser/agent-browser" start "--gpu-launcher=touch $t/ran" >/dev/null 2>&1; [ $? = 2 ] && [ ! -s "$FAKE_LOG" ] && ok "start: an option in place of an address is refused" || bad "start: option as address"
"$node" --check "$here/cdp-browser/cdp.mjs" && ok "cdp.mjs: syntax ok" || bad "cdp.mjs syntax"
! grep -q '/tmp/opencode' "$here/cdp-browser/cdp.mjs" && ok "cdp.mjs: no fixed /tmp/opencode path" || bad "cdp.mjs still uses /tmp/opencode"

# Local mock CDP HTTP + WebSocket server for offline behavioural tests of cdpa.mjs and cdp.mjs.
cat > "$t/mock-cdp.mjs" <<'MOCK'
import http from 'node:http';
import crypto from 'node:crypto';
import fs from 'node:fs';
import vm from 'node:vm';

const mode = process.env.MOCK_MODE || 'missing';
const portFile = process.env.MOCK_PORT_FILE;
const logFile = process.env.MOCK_LOG_FILE;
const paramsFile = process.env.MOCK_PARAMS_FILE;
const log = (m) => fs.appendFileSync(logFile, m + '\n');

function sendFrame(sock, obj) {
  const payload = Buffer.from(JSON.stringify(obj));
  let header;
  if (payload.length < 126) {
    header = Buffer.from([0x81, payload.length]);
  } else if (payload.length < 65536) {
    header = Buffer.alloc(4);
    header[0] = 0x81; header[1] = 126; header.writeUInt16BE(payload.length, 2);
  } else {
    header = Buffer.alloc(10);
    header[0] = 0x81; header[1] = 127; header.writeBigUInt64BE(BigInt(payload.length), 2);
  }
  sock.write(Buffer.concat([header, payload]));
}

function handleMsg(sock, raw) {
  const msg = JSON.parse(raw);
  log(msg.method);
  if (paramsFile) {
    fs.appendFileSync(paramsFile, JSON.stringify({ method: msg.method, params: msg.params ?? {} }) + '\n');
  }
  if (mode === 'drop' && msg.method === 'Runtime.evaluate') {
    sock.destroy();
    return;
  }
  if (msg.method === 'Runtime.evaluate') {
    if (mode === 'upload_err' && msg.params?.returnByValue === false) {
      sendFrame(sock, { id: msg.id, result: { result: { type: 'object', objectId: 'obj-1' } } });
      return;
    }
    try {
      const doc = mode === 'ok'
        ? { querySelector: () => ({ focus() {}, select() {}, value: '' }), body: { innerText: '' } }
        : { querySelector: () => null, body: { innerText: '' } };
      const val = vm.runInNewContext(msg.params.expression, {
        document: doc,
      });
      sendFrame(sock, { id: msg.id, result: { result: { type: typeof val, value: val } } });
    } catch (e) {
      sendFrame(sock, {
        id: msg.id,
        result: {
          result: { type: 'object', subtype: 'error' },
          exceptionDetails: { text: 'Uncaught', exception: { description: String(e) } },
        },
      });
    }
    return;
  }
  if (msg.method === 'Page.captureScreenshot') {
    sendFrame(sock, { id: msg.id, result: { data: Buffer.from('fake-png').toString('base64') } });
    return;
  }
  if (msg.method === 'DOM.getDocument') {
    sendFrame(sock, { id: msg.id, result: { root: { nodeId: 1 } } });
    return;
  }
  if (msg.method === 'DOM.querySelector') {
    sendFrame(sock, { id: msg.id, result: { nodeId: mode === 'upload_missing' ? 0 : 2 } });
    return;
  }
  if (msg.method === 'DOM.setFileInputFiles') {
    if (mode === 'upload_err') {
      sendFrame(sock, { id: msg.id, error: { code: -32000, message: 'file not found' } });
    } else {
      sendFrame(sock, { id: msg.id, result: {} });
    }
    return;
  }
  sendFrame(sock, { id: msg.id, result: {} });
}

let port = 0;
const srv = http.createServer((req, res) => {
  if (req.url === '/json/list') {
    res.writeHead(200, { 'content-type': 'application/json' });
    res.end(JSON.stringify([{
      id: 'tab10000-0000-0000-0000-000000000000',
      type: 'page',
      url: 'http://127.0.0.1/',
      webSocketDebuggerUrl: `ws://127.0.0.1:${port}/devtools/page/tab1`,
    }]));
    return;
  }
  res.writeHead(404); res.end();
});
srv.on('upgrade', (req, sock) => {
  const key = req.headers['sec-websocket-key'];
  const accept = crypto.createHash('sha1').update(key + '258EAFA5-E914-47DA-95CA-C5AB0DC85B11').digest('base64');
  sock.write(`HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ${accept}\r\n\r\n`);
  let buf = Buffer.alloc(0);
  sock.on('data', (chunk) => {
    buf = Buffer.concat([buf, chunk]);
    while (buf.length >= 2) {
      const opcode = buf[0] & 0x0f;
      const masked = (buf[1] & 0x80) !== 0;
      let len = buf[1] & 0x7f;
      let off = 2;
      if (len === 126) {
        if (buf.length < 4) return;
        len = buf.readUInt16BE(2); off = 4;
      } else if (len === 127) {
        if (buf.length < 10) return;
        len = Number(buf.readBigUInt64BE(2)); off = 10;
      }
      const maskOff = off;
      if (masked) off += 4;
      if (buf.length < off + len) return;
      const payload = Buffer.from(buf.subarray(off, off + len));
      if (masked) {
        for (let i = 0; i < len; i++) payload[i] ^= buf[maskOff + (i & 3)];
      }
      buf = buf.subarray(off + len);
      if (opcode === 8) { sock.end(); return; }
      if (opcode === 1) handleMsg(sock, payload.toString('utf8'));
    }
  });
});
srv.listen(0, '127.0.0.1', () => {
  port = srv.address().port;
  fs.writeFileSync(portFile, String(port));
});
MOCK

cat > "$t/fake-chromium" <<'S'
#!/usr/bin/env bash
[ -n "${FAKE_CHROMIUM_ARGS:-}" ] && printf '%s\n' "$@" > "$FAKE_CHROMIUM_ARGS"
exec sleep 30
S
chmod +x "$t/fake-chromium"

start_mock() { # <mode>: sets MOCK_PID and MOCK_PORT
  : > "$t/cdp-calls.log"
  : > "$t/cdp-params.log"
  rm -f "$t/mock.port"
  MOCK_MODE="$1" MOCK_PORT_FILE="$t/mock.port" MOCK_LOG_FILE="$t/cdp-calls.log" MOCK_PARAMS_FILE="$t/cdp-params.log" "$node" "$t/mock-cdp.mjs" &
  MOCK_PID=$!
  for _ in $(seq 1 50); do [ -s "$t/mock.port" ] && break; sleep 0.05; done
  MOCK_PORT=$(cat "$t/mock.port")
}
stop_mock() { kill "$MOCK_PID" 2>/dev/null || true; wait "$MOCK_PID" 2>/dev/null || true; }

mkdir -p "$t/state"
export XDG_STATE_HOME="$t/state"

# Row 2: cdpa.mjs fill must exit non-zero and must not type CDP_TEXT when selector returns null
start_mock missing
CDP="http://127.0.0.1:$MOCK_PORT" CDP_TEXT="secret-val" timeout 10 "$node" "$here/agent-browser/cdpa.mjs" fill tab1 "document.querySelector('#missing')" >"$t/out" 2>"$t/err"; rc=$?
stop_mock
if [ "$rc" != 0 ] && ! grep -q '^Input.insertText$' "$t/cdp-calls.log"; then
  ok "cdpa.mjs fill: missing element exits non-zero without typing"
else
  bad "cdpa.mjs fill missing element (rc=$rc, typed=$(grep -c '^Input.insertText$' "$t/cdp-calls.log"))"
fi

# Row 16: cdpa.mjs upload error must exit non-zero
start_mock upload_err
CDP="http://127.0.0.1:$MOCK_PORT" timeout 10 "$node" "$here/agent-browser/cdpa.mjs" upload tab1 "document.querySelector('input')" /no/such >"$t/out" 2>"$t/err"; rc=$?
stop_mock
if [ "$rc" != 0 ]; then
  ok "cdpa.mjs upload: CDP error exits non-zero"
else
  bad "cdpa.mjs upload CDP error exited 0 (out=$(cat "$t/out"))"
fi

# Row 16: cdpa.mjs must exit non-zero with a clean error when the WebSocket drops mid-command
start_mock drop
CDP="http://127.0.0.1:$MOCK_PORT" timeout 10 "$node" "$here/agent-browser/cdpa.mjs" eval tab1 "1+1" >"$t/out" 2>"$t/err"; rc=$?
stop_mock
if [ "$rc" = 3 ] && grep -qi 'closed\|error\|disconnect' "$t/err"; then
  ok "cdpa.mjs eval: dropped WebSocket exits 3 with error message"
else
  bad "cdpa.mjs eval dropped WebSocket (rc=$rc, err=$(cat "$t/err"))"
fi

# Row 3: cdp.mjs fill must exit non-zero and must not type CDP_TEXT when element is missing
start_mock missing
CDP_CHROMIUM="$t/fake-chromium" CDP_PORT="$MOCK_PORT" CDP_PROFILE="$t/prof" CDP_TEXT="secret-val" \
  timeout 15 "$node" "$here/cdp-browser/cdp.mjs" fill http://127.0.0.1/ "#missing" >"$t/out" 2>"$t/err"; rc=$?
stop_mock
if [ "$rc" != 0 ] && ! grep -q '^Input.insertText$' "$t/cdp-calls.log"; then
  ok "cdp.mjs fill: missing element exits non-zero without typing"
else
  bad "cdp.mjs fill missing element (rc=$rc, typed=$(grep -c '^Input.insertText$' "$t/cdp-calls.log"), err=$(cat "$t/err"))"
fi

# Row 3: cdp.mjs flow fill must exit non-zero and must not type
printf '[{"fill":"#missing","env":"CDP_TEXT"}]\n' > "$t/flow-fill.json"
start_mock missing
CDP_CHROMIUM="$t/fake-chromium" CDP_PORT="$MOCK_PORT" CDP_PROFILE="$t/prof" CDP_TEXT="secret-val" \
  timeout 15 "$node" "$here/cdp-browser/cdp.mjs" flow http://127.0.0.1/ "$t/flow-fill.json" >"$t/out" 2>"$t/err"; rc=$?
stop_mock
if [ "$rc" != 0 ] && ! grep -q '^Input.insertText$' "$t/cdp-calls.log"; then
  ok "cdp.mjs flow fill: missing element exits non-zero without typing"
else
  bad "cdp.mjs flow fill missing element (rc=$rc, typed=$(grep -c '^Input.insertText$' "$t/cdp-calls.log"), err=$(cat "$t/err"))"
fi

# Row 3: cdp.mjs flow keys must exit non-zero and must not dispatch keys
printf '[{"keys":"#missing","env":"CDP_TEXT"}]\n' > "$t/flow-keys.json"
start_mock missing
CDP_CHROMIUM="$t/fake-chromium" CDP_PORT="$MOCK_PORT" CDP_PROFILE="$t/prof" CDP_TEXT="secret-val" \
  timeout 15 "$node" "$here/cdp-browser/cdp.mjs" flow http://127.0.0.1/ "$t/flow-keys.json" >"$t/out" 2>"$t/err"; rc=$?
stop_mock
if [ "$rc" != 0 ] && ! grep -q '^Input.dispatchKeyEvent$' "$t/cdp-calls.log"; then
  ok "cdp.mjs flow keys: missing element exits non-zero without typing"
else
  bad "cdp.mjs flow keys missing element (rc=$rc, keys=$(grep -c '^Input.dispatchKeyEvent$' "$t/cdp-calls.log"), err=$(cat "$t/err"))"
fi

# Neighbouring: cdp.mjs flow jsclick on missing element must exit non-zero
printf '[{"jsclick":"#missing"}]\n' > "$t/flow-jsclick.json"
start_mock missing
CDP_CHROMIUM="$t/fake-chromium" CDP_PORT="$MOCK_PORT" CDP_PROFILE="$t/prof" \
  timeout 15 "$node" "$here/cdp-browser/cdp.mjs" flow http://127.0.0.1/ "$t/flow-jsclick.json" >"$t/out" 2>"$t/err"; rc=$?
stop_mock
if [ "$rc" != 0 ] && grep -q 'no such element' "$t/err"; then
  ok "cdp.mjs flow jsclick: missing element exits non-zero"
else
  bad "cdp.mjs flow jsclick missing element (rc=$rc, err=$(cat "$t/err"))"
fi

# Neighbouring: cdp.mjs upload error must exit non-zero
start_mock upload_err
CDP_CHROMIUM="$t/fake-chromium" CDP_PORT="$MOCK_PORT" CDP_PROFILE="$t/prof" \
  timeout 15 "$node" "$here/cdp-browser/cdp.mjs" upload http://127.0.0.1/ "$(printf '#file\t/no/such')" >"$t/out" 2>"$t/err"; rc=$?
stop_mock
if [ "$rc" != 0 ] && grep -q 'file not found' "$t/err"; then
  ok "cdp.mjs upload: CDP error exits non-zero"
else
  bad "cdp.mjs upload CDP error (rc=$rc, err=$(cat "$t/err"))"
fi

# Neighbouring: cdp.mjs must exit non-zero with a clean error when the WebSocket drops mid-command
start_mock drop
CDP_CHROMIUM="$t/fake-chromium" CDP_PORT="$MOCK_PORT" CDP_PROFILE="$t/prof" \
  timeout 15 "$node" "$here/cdp-browser/cdp.mjs" eval http://127.0.0.1/ "1+1" >"$t/out" 2>"$t/err"; rc=$?
stop_mock
if [ "$rc" = 1 ] && grep -qi 'closed\|error\|disconnect' "$t/err"; then
  ok "cdp.mjs eval: dropped WebSocket exits 1 with error message"
else
  bad "cdp.mjs eval dropped WebSocket (rc=$rc, err=$(cat "$t/err"))"
fi

# cdpa.mjs fill: text from CDP_TEXT when argv[5] is omitted
start_mock ok
"$node" --check "$here/agent-browser/cdpa.mjs" && \
CDP="http://127.0.0.1:$MOCK_PORT" CDP_TEXT="from-env" timeout 10 "$node" "$here/agent-browser/cdpa.mjs" fill tab1 "document.querySelector('#ok')" >"$t/out" 2>"$t/err"; rc=$?
stop_mock
if [ "$rc" = 0 ] && grep -qF '"method":"Input.insertText","params":{"text":"from-env"}' "$t/cdp-params.log"; then
  ok "cdpa.mjs: fill falls back to CDP_TEXT, syntax ok"
else
  bad "cdpa.mjs CDP_TEXT (rc=$rc, err=$(cat "$t/err"), params=$(cat "$t/cdp-params.log"))"
fi

# cdp.mjs flow keys: reads value from env named in step
printf '[{"keys":"#ok","env":"MY_KEYS"}]\n' > "$t/flow-keys-env.json"
start_mock ok
CDP_CHROMIUM="$t/fake-chromium" CDP_PORT="$MOCK_PORT" CDP_PROFILE="$t/prof" MY_KEYS="ab" \
  timeout 15 "$node" "$here/cdp-browser/cdp.mjs" flow http://127.0.0.1/ "$t/flow-keys-env.json" >"$t/out" 2>"$t/err"; rc=$?
stop_mock
if [ "$rc" = 0 ] && \
   grep -qF '"method":"Input.dispatchKeyEvent","params":{"type":"char","text":"a","unmodifiedText":"a"}' "$t/cdp-params.log" && \
   grep -qF '"method":"Input.dispatchKeyEvent","params":{"type":"char","text":"b","unmodifiedText":"b"}' "$t/cdp-params.log"; then
  ok "cdp.mjs: keys step reads env"
else
  bad "cdp.mjs keys env (rc=$rc, err=$(cat "$t/err"), params=$(cat "$t/cdp-params.log"))"
fi

# cdp.mjs shot width: argument after the file name
start_mock ok
CDP_CHROMIUM="$t/fake-chromium" CDP_PORT="$MOCK_PORT" CDP_PROFILE="$t/prof" \
  timeout 15 "$node" "$here/cdp-browser/cdp.mjs" shot http://127.0.0.1/ "$t/custom-shot.png" 1600 >"$t/out" 2>"$t/err"; rc=$?
stop_mock
if [ "$rc" = 0 ] && [ "$(cat "$t/out")" = "$t/custom-shot.png" ] && [ -s "$t/custom-shot.png" ] && \
   grep -qF '"method":"Emulation.setDeviceMetricsOverride","params":{"width":1600,' "$t/cdp-params.log"; then
  ok "cdp.mjs: shot width is argv after the file name"
else
  bad "cdp.mjs shot width (rc=$rc, out=$(cat "$t/out"), err=$(cat "$t/err"), params=$(cat "$t/cdp-params.log"))"
fi

# cdp.mjs default profile and shot under XDG_STATE_HOME
rm -f "$t/chromium-args.log"
start_mock ok
env -u CDP_PROFILE XDG_STATE_HOME="$t/xdg-state" CDP_CHROMIUM="$t/fake-chromium" FAKE_CHROMIUM_ARGS="$t/chromium-args.log" CDP_PORT="$MOCK_PORT" \
  timeout 15 "$node" "$here/cdp-browser/cdp.mjs" shot http://127.0.0.1/ >"$t/out" 2>"$t/err"; rc=$?
stop_mock
if [ "$rc" = 0 ] && [ "$(cat "$t/out")" = "$t/xdg-state/cdp-browser/shot.png" ] && [ -s "$t/xdg-state/cdp-browser/shot.png" ] && \
   grep -qxF -- "--user-data-dir=$t/xdg-state/cdp-browser/profile" "$t/chromium-args.log"; then
  ok "cdp.mjs: default profile/shot under XDG state"
else
  bad "cdp.mjs default paths (rc=$rc, out=$(cat "$t/out"), err=$(cat "$t/err"), args=$(cat "$t/chromium-args.log" 2>/dev/null))"
fi

[ "$fail" = 0 ] && echo "browser/test: all passed" || { echo "browser/test: FAILED"; exit 1; }
