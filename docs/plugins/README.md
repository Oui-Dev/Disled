# Plugins

A plugin lets another program drive the Disled lamp through the desktop
app: choose its color while the lamp follows the plugin, play an alert, and
read the lamp, its color, its brightness and the presses on its lid. This
section is for people who write one; the
[user guide](../user-guide.md#plugins) explains how to use them.

A plugin is a folder with a [`plugin.json`](manifest.md) file. It talks to
Disled in one of two ways, or both:

- **As a program** ([programs](programs.md)): Disled runs the command of
  the manifest, reads one notification per line on its output, and can
  write the state of the lamp on its input.
- **With events** ([events](events.md)): a program that Disled does not
  run, such as Claude Code, calls a local address, which says the state or
  the alert that it wants. Disled runs nothing of such a plugin.

| Page | What it covers |
|---|---|
| [Manifest](manifest.md) | `plugin.json`, field by field, and its [JSON Schema](plugin-3.schema.json) |
| [States and alerts](states.md) | how the states of a plugin become the color of the lamp |
| [Programs](programs.md) | the command, its environment, its output, its input, its life |
| [Reading the lamp](lamp.md) | the `lamp` capability: the state of the lamp and its presses |
| [Events](events.md) | the local address, the key of an event and the answers |
| [Sharing](sharing.md) | the catalog, and how to publish a plugin in it |
| [Changes](changelog.md) | how to move a plugin to the API of this app |

## A first plugin

This plugin switches between Available and Busy at each press on the lid,
and writes what the lamp shows in its log. It needs Node.js.

1. In the main window of Disled, open the **Plugins** page, then the
   plugins folder.
2. Make a folder `hello` there, with these two files.

`plugin.json`:

```json
{
  "$schema": "https://raw.githubusercontent.com/Oui-Dev/Disled/main/docs/plugins/plugin-3.schema.json",
  "api": 3,
  "id": "hello",
  "name": "Hello",
  "version": "0.1.0",
  "author": "you",
  "icon": "zap",
  "description": "Busy or available, one press on the lid at a time.",
  "capabilities": ["lamp"],
  "states": [
    { "id": "available", "label": "Available", "color": "green" },
    { "id": "busy", "label": "Busy", "color": "red" }
  ],
  "run": { "default": ["node", "index.js"] }
}
```

`index.js`:

```js
const readline = require('node:readline');

let busy = false;
const send = (method, params) =>
  process.stdout.write(`${JSON.stringify({ jsonrpc: '2.0', method, params })}\n`);

send('state', { state: 'available' });
readline.createInterface({ input: process.stdin }).on('line', (line) => {
  const { method, params } = JSON.parse(line);
  if (method === 'lamp' && params.connected) {
    console.error(`lamp ${params.on ? 'on' : 'off'}, ${params.color.name ?? `${params.color.x} ${params.color.y}`}`);
  } else if (method === 'touch') {
    busy = !busy;
    send('state', { state: busy ? 'busy' : 'available' });
  }
});
```

3. Back on the page, choose **Hello** and enable it. The lamp follows it at
   once, as any plugin with states at its first approval.
4. A short press on the lid now switches between Available and Busy, and the
   log of the plugin (`plugins/hello.log` in the log folder of the app) tells
   what the lamp shows at every change.

## While you write it

Any change to a file turns the plugin off ([approval](#approval)): turn it
on again to run the new files. The folder is read again whenever the
window gets the focus.

- Add `$schema` to `plugin.json`, as above: editors that read JSON Schema,
  such as VS Code, then complete the fields and underline the mistakes.
- What the program writes on its error output goes to its log, with the
  lines of its output that Disled refused, and why
  ([programs](programs.md#log)).

## Where plugins live

Each plugin is a folder named by its id in the `plugins` folder of the app
configuration:

| System | Folder |
|---|---|
| Windows | `%APPDATA%\io.github.oui-dev.disled\plugins` (roaming profile) |
| macOS | `~/Library/Application Support/io.github.oui-dev.disled/plugins` |
| Linux | `$XDG_CONFIG_HOME/io.github.oui-dev.disled/plugins`, `~/.config/…` by default |

The **Plugins** page opens it, imports a plugin from a zip file, whose
`plugin.json` sits at its root or in its only folder, and installs the plugins
of the [catalog](sharing.md). Folders whose name starts with a dot are ignored.

On Windows the folder follows the roaming profile, and uninstalling with
"Delete the application data" also deletes the plugins.

## Approval

A plugin arrives disabled. Turning it on asks a question that lists what it
will be able to do, taken from its manifest only
([capabilities](manifest.md#capabilities)). Disled keeps the fingerprint of
the files the user approved: if any file changes, the plugin turns off and
asks again. It turns back on by itself once its files are again the ones
approved, as when an edit is undone.

An update from the [catalog](sharing.md) keeps the approval of a plugin that
is on, when it asks for nothing more: no new capability, and the same command.
A zip file always asks, and so does the update of a plugin made for an earlier
version of the API.

The fingerprint is the SHA-256 of one line per file, sorted by path: the
path inside the folder with `/`, a NUL byte, the size in decimal, a NUL
byte, the SHA-256 of the content in hexadecimal, and a newline. It skips
the files that the Finder and the Explorer write by themselves, `.DS_Store`,
`Thumbs.db` and `desktop.ini`, which an import leaves out. Links and
junctions are refused, and so is a plugin of more than 5 000 files or
100 MiB.
