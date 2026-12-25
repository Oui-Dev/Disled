# Releasing

[release-please](https://github.com/googleapis/release-please) releases the
firmware and the desktop app separately, each with its own version, tag and
changelog. The maintainers release the hardware by hand
([Hardware releases](#hardware-releases)).

| Component | Path | Tag | Changelog | Version source |
|---|---|---|---|---|
| Firmware | `firmware/` | `fw-vX.Y.Z` | [firmware/CHANGELOG.md](../firmware/CHANGELOG.md) | `firmware/version.txt`, read by `scripts/version.py` |
| Desktop app | `app/` | `app-vX.Y.Z` | [app/CHANGELOG.md](../app/CHANGELOG.md) | `app/package.json`, read by `tauri.conf.json` |

The firmware build, the lamp updates of the app and the release workflow
rely on these tag names, which `component`, `include-component-in-tag` and
`tag-separator` make in `release-please-config.json`.

## Flow

1. Work on a branch and merge it into `main` with a pull request. The
   commit types decide what gets released
   ([CONTRIBUTING.md](../CONTRIBUTING.md#commit-messages)), and
   `changelog-sections` in `release-please-config.json` lists them.
2. On each push to `main`, the `release` workflow opens or updates a single
   release pull request. It bumps only the components that have releasable
   commits, with their next version, computed from the commits, and their
   changelog entries. release-please assigns each commit to a component by
   the files it changes.
3. Just before merging, you may write a few lines on what the release
   brings at the top of a component's section, in the body of the release
   pull request. release-please writes the body again on each push to
   `main`, and takes the release notes from it.
4. Merge the release pull request when you want to release. release-please
   then tags the merge commit for each bumped component and creates one
   **draft** release per component, with its changelog. Only the
   maintainers see drafts. The workflow runs the checks on each tag and
   builds it, then its `publish` job signs the files, attaches them to the
   drafts, and publishes:
   - **Firmware.** Release and debug builds as `.hex`, `.bin` and `.elf`,
     with `SHA256SUMS`, and the signature of the release build for the app
     (`disled-fw-X.Y.Z.hex.sig`).
   - **App.** Windows installer (`.exe`), macOS disk image for Apple
     Silicon (`.dmg`), Linux `.deb`. For the updater, the macOS app archive
     (`.app.tar.gz`), one signature (`.sig`) per file it installs and
     `latest.json`. The source of the wchisp inside the installers and its
     notice (`wchisp-X.Y.Z-source.tar.gz`, `wchisp-NOTICE.md`).

   Published releases are immutable, a repository setting (Settings,
   General, Releases). Their files and tag can no longer change, only their
   title, their notes, and their marks as the latest release or as a
   pre-release ([When a published release is bad](#when-a-published-release-is-bad)).
5. When both components release, nothing is published unless both pass
   their checks and build: a failed app build must not leave a new firmware
   alone, which the app before it would offer to every lamp. The firmware
   goes out first, so that an app never goes out before the firmware it
   installs. For the same reason, an app that releases alone takes with it a
   firmware that a failed run left a draft.

Both components are past 1.0.0: a breaking change raises the major
version, `feat` the minor version and the other releasing types the patch
version.

## Try the chain

Run the `release` workflow by hand (Actions, release, Run workflow) on any
branch, with **dry-run** ticked, as it is by default. It checks, builds and
signs the firmware and the app of that branch under their current versions,
writes `latest.json`, and keeps everything in the artifact `dry-run` of the
run. It touches no tag and no release. If the environment `release` accepts
`main` only ([Update key](#update-key-once)), another branch stops at the
signature.

## When a release build fails

The release stays a draft, with its tag, and nothing is published. When
both components release, a failed job of one also holds the other back.

- If the cause is outside the code (runner, secret, network), re-run the
  failed jobs, and the publication follows. The `publish` job can run
  again at any point: it skips a release already published.
- If the failed jobs can no longer be re-run, or if all the jobs were
  re-run, which makes release-please skip every build, run the workflow by
  hand on `main` with **dry-run** unticked. It builds the current version
  of each component whose release is still a draft, from its tag, with the
  workflows of `main`, and publishes it. The steps in `.github/actions`
  come from the tag.
- If the code must change, fix it on `main`, and the fix goes out with the
  next version. Leave the unpublished draft as it is: a firmware held back
  by the app goes out with the next app. An app held back by the firmware
  does not: once the fixed firmware is out, run the workflow by hand.
- If the firmware stops at its **Compiler** step, the platform has a new
  compiler ([Dependencies](../CONTRIBUTING.md#dependencies)). Name it on
  `main`, then run the workflow by hand: a re-run keeps the former name.
- Never delete a release or a tag made by release-please. It finds the
  previous release of each component through them, drafts included, and
  without them the next changelog would take the whole history. A deleted
  published release also leaves its name unusable.

## When a published release is bad

Its files stay, but the apps stop offering it at their next check:

- **App.** Mark the previous version as the latest:
  `gh release edit app-vX.Y.Z --latest`.
- **Firmware.** Mark the bad one as a pre-release, which the app never
  lists: `gh release edit fw-vX.Y.Z --prerelease`.

Then fix it on `main`. Computers and lamps already updated get the fix with
the next version.

## Hardware releases

The PCB and the enclosure have their own versions, tags and changelogs,
written by hand, because a hardware version is a decision (a board order,
a print), not a sum of commits.

| Design | Path | Tag | Changelog |
|---|---|---|---|
| PCB | `hardware/pcb/` | `pcb-vX.Y.Z` | [hardware/pcb/CHANGELOG.md](../hardware/pcb/CHANGELOG.md) |
| Enclosure | `hardware/enclosure/` | `enclosure-vX.Y.Z` | [hardware/enclosure/CHANGELOG.md](../hardware/enclosure/CHANGELOG.md) |

1. Merge the new files into `main`, over the old ones, with a section for
   the version at the top of the changelog: `## X.Y.Z (YYYY-MM-DD)`, the
   date of the design, then the changes. Links in a section must be
   absolute, because the section becomes the notes of the release. A new
   board revision carries its version on the silkscreen, "Rev 1.1" for
   pcb 1.1.0.
2. Run the **hardware release** workflow on `main` (Actions, hardware
   release, Run workflow) with the design and the version. Tick
   pre-release for a design that will not be manufactured.
3. The workflow tags the commit and publishes the release with the files of
   the folder (its changelog aside), named `disled-<design>-X.Y.Z.<ext>`, or
   `disled-<design>-X.Y.Z-<name>.<ext>` when the folder has several of
   that type. It is never the "Latest" one. A version already released, or
   without a section in the changelog, is refused.

The workflow releases the commit that runs. For an older commit whose
workflow files differ from those of `main`, GitHub refuses the workflow
token both the tag and the release (HTTP 403), even with the tag pushed by
hand. Release such a version by hand on the releases page, with its files
named as above, its changelog section as notes, and **Set as the latest
release** unticked.

## The "Latest" release

GitHub marks one release per repository as "Latest", whatever the
component. It is always the newest app release, because the installed apps
read `releases/latest/download/latest.json`. The workflows publish firmware
and hardware releases without the flag, and the app finds the newest
firmware by its `fw-v*` tag.

## App updates

The installed apps update themselves from the latest GitHub release:

- the `publish` job signs what the updater installs with the update key
  (the secrets below), as a `.sig` next to each file. The jobs that build,
  and run the code of every dependency, never see that key;
- it writes `latest.json` from these signatures
  (`app/scripts/updater-manifest.mjs`), and publishes the release as the
  latest;
- the app installs an update only if its signature names the version that
  `latest.json` announces (`requireSignedVersion` in `tauri.conf.json`), so
  a forged manifest cannot pair a newer version number with an older signed
  installer.

### Update key (once)

1. Create the key pair outside the repository, with a password:

   ```sh
   cd app
   npm run tauri signer generate -- -w ~/.tauri/disled-updater.key
   ```

   In PowerShell, write the path `$env:USERPROFILE\.tauri\disled-updater.key`.

2. In the repository settings (Environments, `release`), add two secrets:
   `TAURI_SIGNING_PRIVATE_KEY`, the content of `disled-updater.key`, and
   `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, its password. The `publish` job
   runs in that environment. Limit its deployment branches to `main`, so
   that a workflow of another branch cannot read the key. Repository
   secrets of the same names work too, without that limit.
3. Put the content of `disled-updater.key.pub` in `plugins.updater.pubkey`
   of `app/src-tauri/tauri.conf.json`.
4. Keep a backup of the private key and its password, outside the computer.
   The installed apps accept no other key, for their own updates and for
   the lamp firmware, and a new key means a manual reinstall for every
   user.

## Lamp updates

The app updates the lamp firmware from the newest published `fw-v*`
release:

- the `publish` job signs the release build with the same update key, the
  version included in the signature (`tauri signer sign --app-version`),
  and the app refuses any other file;
- `.github/workflows/installers.yml` builds wchisp, at the version of
  `app/src-tauri/third-party/wchisp/VERSION`, and puts it in the
  installers;
- the `publish` job attaches the crates.io package of that wchisp, checked
  against the crates.io index, and its notice. wchisp is GPL-2.0, so its
  source goes with the installers.

A plain `npm run tauri build` makes an installer without wchisp. For the
complete one, follow the steps of `installers.yml`, which
`src-tauri/tauri.wchisp.conf.json` expects.

The app lists every signed release of the firmware major that it drives,
newest first. So a firmware release stays installable from the app as long
as it lives on the releases page.

## The catalog of plugins

The [Disled-plugins](https://github.com/Oui-Dev/Disled-plugins) repository
publishes the catalog on its own, at every change of its `main`
([sharing](plugins/sharing.md)). It signs its index with the catalog key,
which is not the update key: a leak of the catalog key can sign no app and
no firmware. It can however change the plugins of the catalog that people
have, once they install the update, since one that asks for nothing more keeps
its approval. The app holds the public half of that key, minisign key
`474E5F10EC4C34E3`, in `CATALOG_KEY` of
`app/src-tauri/src/plugins/catalog.rs`, and reads as not signed an index
that another key signed. A new catalog key thus needs a release of the
app, and the earlier apps lose the catalog: keep a backup of the private
key and its password outside the computer.

## A major version

A major version of the firmware and the app that needs it come out
together:

1. The work goes on a long-lived branch, `vN`, in ordinary commits. Its pull
   request into `main` opens with the first push, ready for review and
   never as a draft, since the checks run only on such a pull request. It
   stays open until the release. Meanwhile `main` stays free for a fix of
   the released version and for Dependabot, and `main` is merged into the
   branch after each of them, then once more before the release.
2. One breaking commit per component, in its own paths, raises its major
   version: `feat(firmware)!:` and `feat(app)!:`. No `Release-As` footer is
   needed. Should the release pull request still read another version, force
   it ([Notes](#notes)).
3. The branch goes into `main` with a merge commit, never a squash: with a
   squash, only its title would count for release-please.
   A major that changes the plugin API then merges the catalog: its checks
   read the schema on `main`, and the new app needs its plugins at once.
4. Write the notes of both components in the release pull request (step 3
   of the [flow](#flow)), then merge it.
5. The firmware release is published first, then the app, right after it
   in the same run. The app of the previous major never offers the new
   firmware, since it lists only the firmware major that it drives. It
   offers its own update once the new app is out.

## Notes

- The installers carry no publisher certificate, since the update
  signatures above only serve the updater. Windows SmartScreen and macOS
  Gatekeeper warn on first launch ([user guide](user-guide.md#install-the-app)).
- The macOS app is signed ad hoc (`signingIdentity` `-` in
  `tauri.conf.json`), because Apple Silicon calls a downloaded app without
  any signature "damaged" and offers only to bin it
  ([issue #19](https://github.com/Oui-Dev/Disled/issues/19)).
  `installers.yml` checks that signature, and that `Info.plist` declares no use of
  the microphone or of the camera: the calls come from the microphone
  without any permission, and such a declaration would have macOS ask for
  one.
- The disk image window has a background,
  `app/src-tauri/installer/dmg-background.png`, with an arrow toward
  Applications and the first-launch steps
  ([issue #36](https://github.com/Oui-Dev/Disled/issues/36)). It also
  shows the address of the "Install the app" section of the user guide,
  so keep that heading. Tauri lays the window out with an AppleScript
  that it skips on CI, unless `TAURI_BUNDLER_DMG_IGNORE_CI` is set.
  `installers.yml` sets it and checks the layout.
- The repository must allow the workflow to open pull requests, with
  **Allow GitHub Actions to create and approve pull requests** in Settings,
  Actions, General, Workflow permissions. The default token permissions can
  stay read-only: each job that writes asks for it.
- To force a version, add a `Release-As: X.Y.Z` footer to the body of a
  commit that touches the component.
- Dependabot opens weekly update pull requests (`.github/dependabot.yml`)
  with Conventional Commit messages. `fix(deps)` covers what the app ships
  (npm production dependencies, Rust crates) and releases the app.
  `chore(deps-dev)` (app tooling), `build(deps)` (firmware tools, Rust
  version) and `ci(deps)` (actions) release nothing. An update of the root
  `Cargo.lock` alone belongs to no component and goes out with the next app
  release.
- `protocol/`, `crates/`, `tools/`, `hardware/` and the root `Cargo.*`
  files belong to no component. A change there goes out with the component
  that the same commit touches, and a protocol change touches the firmware,
  the app or both. The production tool has no release and runs from the
  repository ([production.md](production.md)), and the maintainers release
  the hardware by hand (above).
- Both components share one release pull request
  (`separate-pull-requests: false`). With one per component, both edit
  `.release-please-manifest.json`, so merging one leaves the other in
  conflict, and release-please does not rebuild a pull request whose
  content did not change. The cost is that both components are released
  together when both have pending changes.
