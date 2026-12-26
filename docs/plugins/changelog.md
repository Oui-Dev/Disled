# Changes of the plugin API

The plugin API keeps version 3 (`"api": 3`) as long as it grows in
compatible ways: a later app reads the plugins written for an earlier one,
and an earlier app ignores the fields and capabilities that it does not
know. Version 4 will come only with a change that breaks a plugin.

## App 4.0: version 3

The app reads version 3 only: the page of a plugin of version 2 says "Made for
an earlier Disled" and leads to the catalog. When the plugin was on, the popup
says "Needs an update, in the settings".

To move a plugin to version 3:

- `"api": 3`, and `plugin-3.schema.json` in `$schema`.
- `capabilities` lists only `alert` and `lamp`
  ([capabilities](manifest.md#capabilities)): `run`, `states` and `events`
  say the rest by their presence. Without either, the field goes.
- The id of a state no longer starts with a dash.

For a plugin with events, the sender names the state in the address
([events](events.md)), in place of the rules of the manifest:

- `events.rules` goes. Each rule becomes the address that the sender calls
  for its event: `/v1/<id>/state/<state>`, with `?alert` for an alert,
  `/v1/<id>/clear` or `/v1/<id>/alert`. A choice that depends on what an
  event holds moves to the sender.
- The token goes, with its `X-Disled-Token` header. The header
  `Content-Type: application/json` becomes required.
- `{{url}}` and `{{token}}` in the block of the installation note stay as
  they are written: write the address out.
- `/v1/hooks/<id>` goes. Tell the users, in the note, to remove what they
  pasted for it. Only that of `claude-code` still answers, `204`, and does
  nothing.

What version 3 adds:

- `events.key` may be a list of pointers, and a key that leaves takes the
  keys under it along ([the key](events.md#the-key)).
- A `state` notification of a program may carry `"alert": true`
  ([programs](programs.md#output)).
- The log of a program says why Disled refused a line, a state or an alert.
- A program gets the `PATH` of the login shell on macOS and Linux.

## App 3.0: version 2

The colors became CIE 1931 chromaticities, and `warm` became `warm_white`
([states](states.md#colors)). `color.x` and `color.y` took the place of
`color.hex` in the `lamp` notifications ([reading the lamp](lamp.md)).
