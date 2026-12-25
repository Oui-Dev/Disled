# Sharing a plugin

The plugins that people share live in the catalog,
[Oui-Dev/Disled-plugins](https://github.com/Oui-Dev/Disled-plugins): one
folder a plugin, under the MIT license, which its maintainers review at
every version. Disled installs them from its **Plugins** page.

## In the app

Disled reads the index of the catalog from the network when the user opens the
**Plugins** page, and once a day while a plugin that came from it is installed,
unless the daily check for updates is off. The files of a plugin come only when the
user installs it. An installed plugin shows its update when the catalog has a
later version, or when Disled cannot read the one installed, such as a plugin
made for an earlier version of the API.

An install:

1. downloads the zip of the plugin, and checks its SHA-256 against the
   signed index, which settles what it holds;
2. unpacks it;
3. puts it in the plugins folder, in place of the plugin of the same id,
   whose colors stay;
4. asks for the approval, as for any plugin: the plugin stays off until the
   user accepts what it will be able to do. An update of a plugin that is on
   keeps its approval when it asks for nothing more: no new
   [capability](manifest.md#capabilities), and the same command. The update of
   one made for an earlier version of the API always asks.

Disled then says of the plugin that the catalog reviewed it, for as long as
its files stay those of the zip.

Disled refuses an index that the catalog key did not sign: the
`index.json.sig` of the catalog, in the format of `tauri signer`, signs
`index.json`, its file name included. The catalog key is not the update
key of the app. Every text of the catalog shows as plain text, and its
icons come from the list that the app bundles.

## The index

The catalog publishes on GitHub Pages, at
`https://oui-dev.github.io/Disled-plugins/`:

| File | Content |
|---|---|
| `index.json` | `{ "schema": 1, "plugins": [...] }`, a plugin being `{ "manifest", "sha256", "fingerprint" }` |
| `index.json.sig` | the signature of `index.json` with the catalog key |
| `zips/<id>-<version>.zip` | the files of the plugin, `plugin.json` at the root, and the license of the catalog |

`manifest` is the `plugin.json` of the plugin, which Disled reads as it
reads the manifests of the plugins folder: a plugin that this version of
the app cannot read, such as one of another API, or that has no command for
this system, does not show.
`sha256` is that of the zip. `fingerprint`, that of the files, serves the
check of the catalog. An index of a later `schema` asks for a later app.

## Publish a plugin

1. Write the plugin, and try it in the plugins folder
   ([a first plugin](README.md#a-first-plugin)).
2. Fork the catalog, and add its folder as `plugins/<id>/`, with a
   `README.md` for its users.
3. Open a pull request. Its checks run the manifest against the
   [schema](plugin-3.schema.json) and the rules of the catalog, and list what
   the plugin asks for; then a maintainer reads every file.
4. Once merged, the plugin shows in the catalog of every Disled 4.0 and
   later, within minutes.

The [rules of the catalog](https://github.com/Oui-Dev/Disled-plugins/blob/main/CONTRIBUTING.md)
say what a plugin may hold. A change of its files needs a new version:
Disled offers an update only for a later one.

## Without the catalog

A plugin also travels as a zip file
([import](README.md#where-plugins-live)): no one reviewed it, so
only import plugins from people you trust.
