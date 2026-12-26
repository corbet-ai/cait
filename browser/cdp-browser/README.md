# cdp-browser: drive a Chromium over its debugging port

`cdp.mjs` starts `/usr/bin/chromium` itself (headless by default), attaches
over the Chrome DevTools Protocol with zero-dependency Node (built-in
`WebSocket`), does one job, and always kills the browser it started.
It shares the shot/dom/eval/fill/click/upload/text verbs with
`../agent-browser/cdpa.mjs`, which instead attaches to an already-running
browser; the two are kept separate on purpose.

    node cdp.mjs shot <url> [out.png]           # screenshot (default /tmp/opencode/shot.png)
    node cdp.mjs dom <url>                      # rendered HTML to stdout
    node cdp.mjs eval <url> [js-expr]           # JS result as JSON (default document.title)
    node cdp.mjs text <url>                     # body text
    node cdp.mjs flow <url> <steps.json>        # multi-step single session:
    # fill/click/jsclick/keys/upload/js/dump/goto/shot/sleep/text steps
    node cdp.mjs fill|click|upload <url> <arg>  # one-shot forms of those steps

Settings: `CDP_PORT` (debugging port, default 9333), `CDP_PROFILE` (profile
folder, default `/tmp/opencode/cdp-profile`, so a hand-completed login
persists across runs in the same folder), `HEADED=1` for a headed window
(needs `WAYLAND_DISPLAY`), `CDP_TEXT` (fill text when the argument has no
TAB), and `CDP_CHROMIUM` (browser path, default `/usr/bin/chromium`).
Never point it at URLs with secrets in query strings.
