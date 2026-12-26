# agent-browser: a browser with its own profile, driven from here

`agent-browser` starts (or reuses) a Chromium with its own persistent
profile on a target machine — over ssh, or on this machine when no host is
set — opens a tunnel to its debugging port, and `cdpa.mjs` then lists,
reads, navigates and pictures its tabs. The profile and its logins stay
across stops; delete the profile folder to reset it (a reset profile gets
the Bitwarden extension back through "External Extensions"; unlock it once).
It shares the list/nav/eval/fill/click/text/shot verbs with
`../cdp-browser/cdp.mjs`, which instead starts a throwaway browser per run
and kills it; the two are kept separate on purpose.

    agent-browser start [url...]   # start/reuse the browser, open the URLs, open the tunnel
    agent-browser stop             # stop the browser (the profile stays)
    agent-browser status           # list the running browser's tabs
    node cdpa.mjs list|nav|eval|fill|click|upload|text|shot ...

`start` needs systemd user services on the target (`systemctl --user`,
`systemd-run --user`) and Wayland there (`WAYLAND_DISPLAY`, ozone
wayland). Addresses given to `start` are used only when the browser is
not running yet; a running browser keeps its tabs. `cdpa.mjs` called by
hand on this machine needs `CDP=http://127.0.0.1:9333` (the local start
uses port 9333; through the tunnel from another machine it is 9334).
For `cdpa.mjs fill`, pass the text as an argument only for non-secrets;
for secrets set `CDP_TEXT` and leave the argument off — a password in an
argument stands in the process list.

Settings (environment or the settings file `AGENT_BROWSER_SETTINGS`,
default `~/.config/cait/agent-browser.sh`; a `<name>_COMMAND` setting
prints the value for `AGENT_BROWSER_HOST` and `AGENT_BROWSER_PROFILE`
only — the other settings have no `_COMMAND` form): `AGENT_BROWSER_HOST` (ssh target
`user@host`; empty = this machine), `AGENT_BROWSER_PROFILE` (profile
folder on the target, default `~/.local/state/agent-browser/profile`),
`AGENT_BROWSER_REMOTE_PORT` (CDP port on the target, default 9333),
`AGENT_BROWSER_LOCAL_PORT` (tunnel port here, default 9334),
`AGENT_BROWSER_CHROMIUM` (browser command on the target, default
`chromium`), `AGENT_BROWSER_UNIT` (user service name, default
`agent-browser`), and `CDP` for `cdpa.mjs` (base URL, default
`http://127.0.0.1:9334`).
