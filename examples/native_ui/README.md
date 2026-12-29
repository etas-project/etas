# Etas Canvas

Run this example from its directory on a Linux desktop with a display server.
The window draws a rectangle, changes its color on a click or key press, and
exits on Escape or a window close request. Between events the application waits
without polling.

```sh
etas --no-config pkg lock .
etas --no-config run .
```

With the ABC SDK, compile once and run each engine separately.

```sh
etas --no-config compile -O2 --target abc -o canvas.abc .
etas --no-config exec --backend abc --engine interp --volatile --policy policy.json canvas.abc
etas --no-config exec --backend abc --engine jit --volatile --policy policy.json canvas.abc
```

The runtime profile in `etas.toml` and the ABC policy in `policy.json` grant
only the seven UI actions used by the example. Clipboard, notifications and
filesystem access require separate grants. Without a display, the native host
reports `UiError::Unsupported`. A headless service must be explicitly installed
by a test host.
