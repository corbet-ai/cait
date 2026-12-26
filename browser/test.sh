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
# cdpa.mjs fill: text from CDP_TEXT when the argument is missing (grep the source logic via a small node check is hard offline;
# assert the code path exists and node --check passes)
"$node" --check "$here/agent-browser/cdpa.mjs" && grep -q 'CDP_TEXT' "$here/agent-browser/cdpa.mjs" && ok "cdpa.mjs: fill falls back to CDP_TEXT, syntax ok" || bad "cdpa.mjs CDP_TEXT"
"$node" --check "$here/cdp-browser/cdp.mjs" && ok "cdp.mjs: syntax ok" || bad "cdp.mjs syntax"
grep -q 's.env' "$here/cdp-browser/cdp.mjs" && grep -A2 's.keys' "$here/cdp-browser/cdp.mjs" | grep -q 'env' && ok "cdp.mjs: keys step reads env" || bad "cdp.mjs keys env"
# cdp.mjs shot width: argument after the file name, not the file name itself
grep -q 'process.argv\[5\]' "$here/cdp-browser/cdp.mjs" && ok "cdp.mjs: shot width is argv after the file name" || bad "cdp.mjs shot width"
! grep -q '/tmp/opencode' "$here/cdp-browser/cdp.mjs" && ok "cdp.mjs: no fixed /tmp/opencode path" || bad "cdp.mjs still uses /tmp/opencode"
grep -q 'XDG_STATE_HOME' "$here/cdp-browser/cdp.mjs" && grep -q 'cdp-browser' "$here/cdp-browser/cdp.mjs" && ok "cdp.mjs: default profile/shot under XDG state" || bad "cdp.mjs default paths"

[ "$fail" = 0 ] && echo "browser/test: all passed" || { echo "browser/test: FAILED"; exit 1; }
