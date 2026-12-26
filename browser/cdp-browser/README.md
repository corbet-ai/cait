# cdp-browser: drive a Chromium over its debugging port

`cdp.mjs` starts `/usr/bin/chromium` itself (headless by default), attaches
over the Chrome DevTools Protocol with zero-dependency Node (built-in
`WebSocket`), does one job, and always kills the browser it started.
It shares the shot/dom/eval/fill/click/upload/text verbs with
`../agent-browser/cdpa.mjs`, which instead attaches to an already-running
browser; the two are kept separate on purpose.

    node cdp.mjs shot <url> [out.png] [width]   # screenshot (default $XDG_STATE_HOME/cdp-browser/shot.png, else ~/.local/state/cdp-browser/shot.png; width after the file name, default 1280)
    node cdp.mjs dom <url>                      # rendered HTML to stdout
    node cdp.mjs eval <url> [js-expr]           # JS result as JSON (default document.title)
    node cdp.mjs text <url>                     # body text
    node cdp.mjs flow <url> <steps.json>        # multi-step single session:
    # fill/click/jsclick/keys/upload/js/dump/goto/shot/sleep/text steps
    node cdp.mjs fill|click|upload <url> <arg>  # one-shot forms of those steps

Settings: `CDP_PORT` (debugging port, default 9333), `CDP_PROFILE`
(profile folder, default `$XDG_STATE_HOME/cdp-browser/profile`, else
`~/.local/state/cdp-browser/profile`, created with mode 0700, so a
hand-completed login persists across runs in the same folder; a custom
`CDP_PROFILE` keeps working and the picture folder is still created),
`HEADED=1` for a headed window (needs `WAYLAND_DISPLAY`), `CDP_TEXT`
(fill text when the argument has no TAB; `keys` flow steps take text the
same way, from `env` naming the variable), and `CDP_CHROMIUM` (browser
path, default `/usr/bin/chromium`). No setting here has a `_COMMAND`
form. Never point it at URLs with secrets in query strings.
