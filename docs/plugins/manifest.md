# The manifest: `plugin.json`

Every plugin has a `plugin.json` at the root of its folder: who made it,
what it can do, its states, how it talks to Disled and its installation
note. This page describes version 3 of the plugin API, which Disled 4.0
and later read ([changes](changelog.md)).

A manifest that breaks a rule makes the plugin unreadable, and its details
give the reason and its place in the file. Unknown fields are ignored, so
that the app reads manifests written for a later version.

## JSON Schema

[`plugin-3.schema.json`](plugin-3.schema.json) describes the manifest for
editors and checks. Name it in the manifest:

```json
"$schema": "https://raw.githubusercontent.com/Oui-Dev/Disled/main/docs/plugins/plugin-3.schema.json"
```

The schema comes from the code that reads the manifests, with two
differences:

- It refuses the fields and values that the app ignores, such as an
  unknown field, icon or capability: these are typos most of the time.
- It cannot see some links between fields: an `idle` state that the manifest
  does not define, two states of the same id, or a color whose `x + y` is
  past 1. The app refuses them.

[`plugin.schema.json`](plugin.schema.json) is the schema of version 2, for the
plugins of the apps 3.x.

## Fields

| Field | Type | Required | Rule |
|---|---|---|---|
| `api` | integer | yes | `3`. The app reads no other version: a plugin of an earlier one needs an update ([changes](changelog.md)). |
| `id` | text | yes | `^[a-z0-9][a-z0-9-]{0,31}$`, the name of its folder |
| `name` | text | yes | 1 to 32 characters |
| `version` | text | yes | [SemVer](https://semver.org), such as `1.2.0` |
| `author` | text | yes | 1 to 40 characters, shown after "by" |
| `icon` | text | no | one of the [icons](#icons), `puzzle` otherwise |
| `description` | localized text | yes | 300 characters at most |
| `capabilities` | list | no | `alert`, `lamp` or both ([capabilities](#capabilities)) |
| `states` | list | no | 8 [states](states.md) at most |
| `idle` | state id | no | the state shown when no key is alive ([states](states.md#keys)) |
| `events` | object | without `run` | `from` and `key` ([events](events.md)) |
| `run` | object | without `events` | the command, by system ([programs](programs.md)) |
| `note` | object | no | the [installation note](#the-installation-note) |

A **localized text** is a string, or an object by language such as
`{ "fr": "…", "en": "…" }`. Disled takes the language of the app, else
English, else French, else the first one.

### Icons

`terminal`, `timer`, `bot`, `code`, `git-branch`, `calendar`, `bell`,
`mail`, `message-square`, `music`, `headphones`, `coffee`, `zap`,
`puzzle`: the [Lucide](https://lucide.dev/icons/) icons of these names,
which the app bundles. A plugin never brings an image or HTML: every text
shows as plain text.

## Capabilities

What a plugin can do comes from its manifest only, and the approval lists
it, in these words:

| In the manifest | What the approval says | What it allows |
|---|---|---|
| `run` | "Run a program on this computer, with your permissions:" and the command | Disled runs the command of `run` ([programs](programs.md)) |
| `states` | "Choose the lamp color, when the lamp follows it" | the lamp can follow the plugin and its `states` |
| `events` | "Receive events from …, locally", with `events.from` | a local address ([events](events.md)) |
| `"alert"` in `capabilities` | "Show an alert on the lamp" | the plugin may ask for an [alert](states.md#alerts) |
| `"lamp"` in `capabilities` | "Know the color and brightness of the lamp, and when you touch it" | its program reads the lamp on its input ([reading the lamp](lamp.md)) |

A plugin has `run` or `events`, or both, and `lamp` needs `run`. A plugin
without `run` also gets "Nothing else: no program, no Internet". A program,
on the other hand, can do anything that the user can.

The app ignores a capability it does not know, and never grants it.

## The installation note

Some plugins need a step of the user, such as a line to type in their
program. The note shows it in the details of the
plugin:

| Field | Content |
|---|---|
| `note.text` | a localized list of paragraphs, 500 characters each at most. A passage between backquotes shows as code; nothing else is read: no HTML, no Markdown, no link. |
| `note.file` | the name of the file the block goes into, if any, such as `settings.json`, 64 characters at most |
| `note.block` | the block to copy: a text, or JSON, shown with 2 spaces of indentation. 16 KiB at most. |

**Copy** puts the block in the clipboard. The window adds that Disled never
changes the settings of the program: the user does. The note folds at the
first event, and shows again only when an update brings another one: say in a
paragraph what to do with the former block.

## Examples

- [A first plugin](README.md#a-first-plugin): a program that reads the
  presses on the lid, with `run`, `states` and `lamp`.
- The [Claude Code plugin](https://github.com/Oui-Dev/Disled-plugins/tree/main/plugins/claude-code)
  of the [catalog](sharing.md): `events`, `states`, `alert` and an
  installation note.
