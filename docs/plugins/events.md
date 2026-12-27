# Events

A plugin with `events` gets its events from a program that Disled does not
run, such as Claude Code: at each event, that program calls a local address,
which says the state or the alert that it wants. Disled runs nothing of such
a plugin.

## The address

| Request | Effect |
|---|---|
| `POST /v1/<id>/state/<state>` | the key of the event takes that state, one of the manifest ([states](states.md#keys)) |
| `POST /v1/<id>/state/<state>?alert` | the same, with an [alert](states.md#alerts) when the key really changes state: a repeated event does not alert again |
| `POST /v1/<id>/clear` | the key of the event leaves, with the keys under it |
| `POST /v1/<id>/alert` | an alert alone |

`<id>` is the id of the plugin, on `http://127.0.0.1:47831`. The body is the
JSON of the event, whatever it holds, or `{}`:

```sh
curl 'http://127.0.0.1:47831/v1/my-tool/state/waiting?alert' \
  -H "Content-Type: application/json" -d '{"session":"a1"}'
```

These are the three verbs of a program ([programs](programs.md#output)).
`?alert` and `/alert` need the `alert`
[capability](manifest.md#capabilities).

## The key

```json
"events": { "from": "My tool", "key": ["/session", "/agent"] }
```

- `from` names the program, a localized text of 40 characters at most, in
  the approval and in the window.
- `key` says where an event tells its source, such as a session
  ([keys](states.md#keys)): a
  [JSON pointer](https://www.rfc-editor.org/rfc/rfc6901), or a list of them
  from the widest to the narrowest. The values, texts or numbers, make the
  key with `/` between them, without those that the event lacks:
  `a1/7` for `{ "session": "a1", "agent": 7 }`, `a1` for
  `{ "session": "a1" }`. Without any, the key is `default`.

A `clear` takes the keys under its own along: the end of the session `a1`
ends `a1/7`, and the end of `a1/7` leaves `a1`.

Disled reads only these values, then drops the event: nothing of it is kept
or written to a log. Send only what the key needs all the same: while Disled
is closed, another program of the computer may hold the port. Drop its
answer too, as with `>/dev/null` after `curl`.

## The answers

The server answers at once with `204` and an empty body, then handles the
event. Its other answers are short texts:

| Status | When |
|---|---|
| `204` | the event is taken, or dropped because the plugin is off, so that its program shows no error |
| `400`, `422` | the body is not JSON that Disled can read, or something else than `?alert` follows the state |
| `403` | a request that names another host, or carries an `Origin` header, as every browser request does, or an alert without the `alert` capability |
| `404` | no approved plugin with events of that id, or no state of that name, which the text gives |
| `405` | another method than `POST` |
| `413` | a body over 8 MiB |
| `415` | no `Content-Type: application/json` |
| `503` | 256 events already wait |

The server listens on `127.0.0.1` only, and only while there is a plugin with
events that the user approved, even if its files changed since or are made for
an earlier version of the API. If another program holds port 47831, Disled
tries again every 30 s, and the windows say so. Any program of the computer
can call it: all it can do is choose a state of a plugin that the user
approved, or ask for its alert. A web page cannot.

`/v1/hooks/claude-code`, the address of the Claude Code plugin in version 2,
answers `204` and does nothing, so that the hooks that a user pasted for it
show no error until they are removed.

## Behind a proxy

A program that sends its events through an HTTP proxy, set with
`HTTPS_PROXY` or `HTTP_PROXY`, must not send `127.0.0.1` to that proxy. If
the events of a plugin never arrive behind a proxy, add `127.0.0.1` to
`NO_PROXY` in the environment of that program, or call `curl` with
`--noproxy '*'`.

## From WSL, SSH or a container

The program must run on the same system as Disled, since the server listens
on `127.0.0.1` only. In WSL 2, set `networkingMode=mirrored` under `[wsl2]`
in `.wslconfig`, with Windows 11 22H2 or later
([WSL](https://learn.microsoft.com/en-us/windows/wsl/networking)). A session
over SSH or in a container does not reach Disled.

## An example

The [Claude Code plugin](https://github.com/Oui-Dev/Disled-plugins/tree/main/plugins/claude-code)
of the catalog gives Claude Code three states. Its hooks, the calls to these
addresses, are a plugin of Claude Code itself, in the same folder, which one
line installs.
