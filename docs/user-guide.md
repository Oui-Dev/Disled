# Disled user guide

Disled is a 4 cm cube that glows in the color you choose: to show whether
you can be disturbed, to follow a program, or as a small light. This guide
covers everyday use: the lamp, its desktop app, the plugins and the
calls, the updates, and what to do when something goes wrong.

- [The lamp](#the-lamp)
- [Install the app](#install-the-app)
- [The tray icon](#the-tray-icon)
- [The popup](#the-popup)
- [Settings](#settings)
- [Colors](#colors)
- [Touch](#touch)
- [Plugins](#plugins)
- [Calls](#calls)
- [Updates](#updates)
- [Health and measurements](#health-and-measurements)
- [Troubleshooting](#troubleshooting)
- [Get help](#get-help)

## The lamp

Plug the lamp into your computer with a USB-C cable that carries data. A
charge-only cable lights the lamp, but the app cannot see it. The lamp
starts green, with its brightness following the room light.

**Colors.** The lamp has four colors of its own: green, orange, red and
warm white, named "Available", "Busy", "Do not disturb" and "Soft light"
until you rename them. The app adds up to five colors of yours
([Colors](#colors)).

**Touch.** The lid of the cube is the touch surface:

| Gesture | Lamp on | Lamp off |
|---|---|---|
| Short touch | Next color of the touch cycle: green, orange, red, then green again, unless you chose other colors. From a color outside the cycle, it goes to the first color of the cycle. | Nothing |
| Hold for 2 s | Turns off, while your finger is still down | Turns on, in its last color |

An object laid on the lid acts as one long touch, so the lamp turns off or
on after 2 s, then ignores the object. Take it away and the touch works
again.

While the lamp follows a plugin, a short touch changes nothing on
the lamp, and holding for 2 s still turns it off or on. While it breathes
for an alert, the touch changes nothing on the lamp at all. In both cases,
a plugin that reads the lamp hears of a short touch and may act on it
([Plugins](#plugins)).

**Brightness.** The lamp reads the room light through a small window on
the left side of its base, and dims or brightens within a second or two
when the room changes. In the dark it keeps a faint glow. Leave the window
uncovered.

**Without the app.** The lamp works on its own, with the touch and the
automatic brightness. When you quit the app, the lamp goes back to its four
colors, to the touch cycle green, orange, red, and to its own touch
sensitivity. If the app stops without quitting, as when it crashes, the
lamp keeps your colors and settings until it is unplugged, and its touch
works normally again after about 10 s. On a phone charger, or on a hub
with no computer, the lamp limits its power and is a little less bright at
the top of its range.

**Sleep.** When the computer sleeps, the lamp turns off. It comes back when
the computer wakes up.

**Auto-off.** Without a computer, as on a phone charger or on the hub of a
monitor whose computer was unplugged, the lamp turns itself off after 2 h
without a touch. It breathes for 15 s first: touch the lid during the
breaths to keep it on for 2 h more. Once a computer is connected again, the
lamp turns back on in its last color. With a computer, it never turns
itself off.

**On Windows, keep the app running.** Windows puts a USB device to sleep a
second or two after the last program that uses it lets it go. So when
Disled is not running, as after **Quit**, the lamp turns off and its touch
does nothing, as when the computer sleeps. It comes back as soon as Disled
starts again. The app starts with your session, unless you turned that
setting off. On a phone charger, the lamp keeps working on its own.

## Install the app

Download the installer for your system from the
[latest release](https://github.com/Oui-Dev/Disled/releases/latest):

| System | File |
|---|---|
| Windows 10 and 11 | `Disled_X.Y.Z_x64-setup.exe` |
| macOS 13.3 or later, on Apple Silicon | `Disled_X.Y.Z_aarch64.dmg` |
| Ubuntu 24.04, Debian 13 and later | `Disled_X.Y.Z_amd64.deb` |

The installers carry no publisher certificate, so Windows and macOS warn
once:

- **Windows.** SmartScreen shows "Windows protected your PC". Click **More
  info**, then **Run anyway**.
- **macOS.** Drag Disled into Applications and open it. macOS refuses the
  first time: open System Settings, Privacy & Security, click **Open
  Anyway** next to the message about Disled, and confirm with your
  password.
- **Linux.** The package also installs a rule that lets the app use the
  lamp without root privileges. It applies at once, without unplugging the
  lamp.

From then on the app starts with your session, unless you turn that setting
off. It lives in the notification area on Windows, the menu bar on macOS
and the tray on Linux. Only one copy runs, and starting it again opens the
popup. The app updates itself ([Updates](#updates)).

## The tray icon

The icon is a rounded square in the color of the lamp, an outline when the
lamp is off, and a faint outline when no lamp is connected.

- **Left click** opens or closes the popup.
- **Right click** opens a menu that says what the lamp shows and why. It
  chooses the color, turns the lamp on or off, and has **Open Disled**,
  **Settings** and **Quit Disled**. On Linux the menu is the only way in,
  because the tray gives no clicks to the app.

On Windows the icon may land in the hidden icons, behind the **^** arrow of
the taskbar. Drag it onto the taskbar to keep it in view.

## The popup

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/user-guide/popup-lamp-dark.png">
  <img alt="The popup: the lamp shows Available, a color you chose; below, Manual and Plugin, the colors as tiles, the brightness on Auto and the calls" src="images/user-guide/popup-lamp-light.png" width="360">
</picture>

- **At the top**, what the lamp shows and why: the color you chose, a call,
  or what a plugin says. The switch turns the lamp off and back on.
- **Manual** or **Plugin**, who chooses the color ([Plugins](#plugins)).
- **The colors**, in manual mode: the four of the lamp, then your own. **New**
  creates one, while you have fewer than five ([Colors](#colors)). A click on
  a color also turns on a lamp that is off.
- **Brightness.**
  - With **Auto** on, the lamp follows the room light, and the slider makes
    it darker or brighter than that (−50 to +50 %).
  - With **Auto** off, the slider sets a fixed level, from 1 to 100 %.
- **Calls** ([Calls](#calls)).
- **Settings** opens the main window. On its right, the popup offers the
  updates of the app and of the lamp ([Updates](#updates)).

At the first launch, the popup says where Disled lives, and offers to start
it when you log in and to change the color during a call.

Without a lamp, the popup says what to check. It hides when you click
elsewhere or press Escape, and opens again on the lamp.

## Settings

The **General** page of the Disled window holds the settings of the app:

- **Start Disled when I log in.**
- **Check for updates every day.** The line under it says when the app last
  checked, or why the check failed. **Check now** looks for a new version
  of the app and of the lamp firmware at once.
- **Change color during a call**, with its color ([Calls](#calls)).
- **Appearance.** System, Light or Dark.
- **Language.** System, English or Français.
- **Help.** **User guide** opens this page. **Report a problem** copies a
  report, then opens the page to paste it in ([Get help](#get-help)).

An update of the app on offer shows above them ([Updates](#updates)). The
version of the app is at the bottom left of the window, above **Quit**.

The app keeps your settings on this computer: brightness, touch
sensitivity, your colors and the order of the short touch, the calls and
the plugins. It sends what the lamp needs every time the lamp
connects. The app does not save the color, nor whether the lamp is on, so
the lamp always starts green.

## Colors

The **Colors** page of the window lists the colors on the left. A click on
one shows it on the right:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/user-guide/colors-dark.png">
  <img alt="The Colors page: the four lamp colors and three colors of the user on the left; on the right the name of the one selected, the square of the shades, the suggestions and Try on the lamp" src="images/user-guide/colors-light.png" width="640">
</picture>

- **Lamp colors**, the four of the lamp itself. You can rename them, and
  **Restore** gives the name back. Their shade stays: for another one,
  create a color. The green, orange and red are the LED's own colors,
  deeper than a screen can show, so their swatches only come close.
- **My colors**, up to five. **New color** adds one of the suggestions,
  with its name ready to be typed over. **New** in the popup does the same.

**The name** has up to 16 characters. It is saved when you leave the field
or press Enter.

**The shade** comes from a square with the hues from left to right, vivid
at the top and paler down to white at the bottom, or from the suggestions
under it. A click, a drag or the arrow keys pick it. The square holds only
full colors: the brightness slider of the popup sets how bright the lamp
shines. **Save** keeps the new shade, **Cancel** brings the former one
back, and so does another color or another page.

With **Try on the lamp**, the lamp shows the shade as you change it. It
goes back to its own color once you save or cancel, and when you leave the
window. The lamp shows each color as its true light, so that a pale color
looks like its swatch on a screen that shows colors faithfully, white
included. The square goes further than a screen can: toward the top, the
lamp shows the color deeper than its swatch, up to the lamp's own colors at
the top edge.

**Delete** asks first. Wherever the color was in use, another one takes its
place: the first color of the short touch on the lamp, "Do not disturb" for
the calls, and the color a plugin suggests for its states.

### Share your colors

**Share or receive**, at the top of the page, opens two blocks:

- **Send.** Your names, your colors and the order of the short touch, in a
  code. **Copy the code**, then paste it in a message. The code never
  carries your settings.
- **Receive.** Paste the code you received into the field. A code that the
  app cannot read gives "Cannot read this code." Otherwise **Import these
  colors?** shows what it holds. **Import** replaces your names, your
  colors and the order of the short touch. The calls and the plugins that
  used one of your colors go back to their default.

## Touch

The **Touch** page of the window sets what a touch on the lid does:

- **Short touch.** The colors that a short touch goes through, in their
  order. The arrows move a color up or down, the cross takes it out, and
  **Add a color** puts one at the end. At least one color stays.
- **Sensitivity.** From **Less sensitive** to **More sensitive** (−50 to
  +50 %, in steps of 5 %). The lamp calibrates its touch by itself, and
  this shifts it. At +25 % or more, a hand held just above the lid may
  count as a touch, and can turn the lamp off. **Reset** brings the middle
  back.

## Plugins

A plugin lets a program choose the color of the lamp, such as a tool that
shows whether it is working or waiting for you. People write plugins for
their programs ([how to write one](plugins/README.md)). The catalog of the
Disled project holds those that it reviews, such as the one for Claude Code,
and the **Plugins** page installs them.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/user-guide/integrations-dark.png">
  <img alt="The Plugins page: on the left those installed and those to discover; on the right Claude Code, which the lamp follows, with the color of each of its states and what it can do" src="images/user-guide/integrations-light.png" width="640">
</picture>

**The mode.** In the popup, **Plugin** shows your plugins, with what
each one says at the moment or what stops it. The lamp follows one at a time:
the last one at once, or the only one there is, and otherwise the one you
click. While the lamp follows a plugin:

- A short touch on the lid changes nothing on the lamp, but a plugin that
  reads the lamp hears of it, and may act on it. Holding for 2 s still
  turns the lamp off or on, as does the switch of the popup.
- The calls wait.
- Choose **Manual** to choose the color again: the lamp takes back the one
  you had.

The **Plugins** page of the main window holds them all: on the left
those of this computer and how each one stands, then the catalog, and on the
right the one you choose.

- **To discover.** The catalog, which the page reads on the Internet when it
  opens, and again when you click the arrows beside the title. The app also
  reads it once a day while a plugin that came from it is installed and
  the daily check for updates is on. Each one says what it will be able to
  do, and what it needs, such as Node.js. **See its files** shows its sources
  on GitHub, and **Install** adds it, off until you enable it.
- **Add manually…** takes the .zip file of a plugin sent to you, which no one
  reviewed. **Open the folder** shows where the plugins live, one folder each.
- **Enable.** A new plugin first says what it will be able to do: choose
  the lamp color, show an alert, know the color and brightness of the lamp
  and when you touch it, receive the events of its program, or run a program
  on this computer. Only enable plugins from people you trust. The lamp
  follows a new one at once. If its files change by another way than an
  update of the catalog, Disled turns it off and asks again.
- **Link.** Some plugins need a step of yours, such as a line to type in
  their program, or a block to add to its settings. The page gives the steps,
  copies the text, and waits for the first event. Disled never changes the
  settings of another program. **See the installation again** brings the
  steps back.
- **State.** The page says whether the lamp follows the plugin, with
  **Follow** when it does not, and when its last event came. When something
  stops it, the page says what, with its last error, and what helps: start
  its program again, see its log, or update it.
- **Update.** A plugin with a later version in the catalog says so in
  the list. The update of a plugin that is on asks the question again only
  when the new version can do more than the one you enabled, or runs another
  command. That of a plugin that is off always asks. One made for an earlier
  Disled does nothing until its update, which asks the question again, and the
  popup says so. Choose **Manual** meanwhile to have the short touch and the
  calls back.
- **Its colors.** The color the lamp takes for each of its states: a color of
  yours, one of the lamp, or **Color of the plugin** when it brings its
  own. The lamp changes color at most four times a second, whatever the
  plugin sends.
- **Remove** asks first, then deletes its folder, its data and the colors you
  chose for it, even for one never enabled or that Disled cannot read.

**Alerts.** A plugin allowed to show alerts can ask for one: the lamp breathes
three times, softly, then stops by itself. Nothing else shows in the popup.
There is no alert while the lamp is off, and the touch changes nothing on
the lamp while it breathes, though a plugin that reads the lamp still hears
of a short touch.

## Calls

The lamp can take a color of your choice while you are in a call, in
manual mode. Turn on **Calls** in the popup, or **Change color during a call**
on the **General** page of the Disled window, which also has the color.

An app that uses the microphone for 2 s starts a call, and the call ends
after 5 s with no app on the microphone. During the call, the lamp shows
the color of the calls, and the popup says **In a call · then Available**,
the color the lamp gets back after the call. Choose another color, or touch
the lid, and the lamp keeps your choice, after the call too. A lamp that is
off stays off.

- Any app counts: Disled reads only whether the microphone is in use, never
  what it hears, and shows no app name. Its log, a file that stays on your
  computer, notes the number of the process that starts a call, and on
  macOS the identifier of its app, such as `org.mozilla.firefox`.
- Muting yourself in a browser keeps the call, because the browser keeps
  the microphone open. Some apps release it when you mute, and the lamp
  then gets its color back.
- An app that listens all the time, for a wake word for instance, keeps
  the lamp in a call. Turn **Calls** off, or that feature of the app.
- macOS needs version 14.2 or later. Before it, **Calls** stays off.

## Updates

### The app

Unless you turn off **Check for updates every day**, the app looks for a
new version when it starts, then once a day. When there is one, the popup
and the **General** page of the window offer to install it. The app then
downloads the update, installs it and starts again by itself, its popup
open. If that fails, the page says why, with **Try again**. Updates are
signed, so the app installs only versions published by the Disled project.

On a Mac before macOS 13.3, stay on Disled 3.1: macOS does not open the later
versions.

### The lamp

The app also looks for a newer lamp firmware. When there is one, the page
**Maintenance** of the main window says "Firmware X.Y.Z is available", with
**Update**. If the app has an update too, the page asks you to install the
app first, because a new firmware may need a new app.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/user-guide/lamp-update-dark.png">
  <img alt="The update of the lamp at its second step: two drawings show how to lift the cube off its base, and where the buttons BOOT and RESET are on the board" src="images/user-guide/lamp-update-light.png" width="640">
</picture>

The page then guides the update. It takes about a minute, and you need to
open the lamp, because two buttons on its board, **BOOT** and **RESET**,
start its update mode. Keep the lamp plugged in the whole time.

1. **Download.** The app downloads the firmware and checks its signature.
2. **Open the lamp.** Pinch the cube at its grip stripes, over the clips,
   and lift it off its base. The touch ring inside the cube stays wired to
   the board, so lift gently. Hold **BOOT**, press and release **RESET**,
   then release **BOOT**.

   The first time on Windows, the page then asks for a driver for the
   update mode, once per computer. Download [Zadig](https://zadig.akeo.ie/)
   and run it. In **Options**, choose **List All Devices**, select the
   device whose USB ID is `4348 55E0` or `1A86 55E0`, choose **WinUSB**,
   then **Install Driver** or **Replace Driver**. The update resumes on its
   own once the driver is in place.
3. **Install.** The app erases the old firmware, writes the new one and
   checks it, then the lamp restarts. Do not unplug the lamp, which stays
   off meanwhile.
4. **Close it again.** Once the lamp runs the new version, put the cube back
   on its base.

You may look at another page meanwhile: the update goes on, and the page
**Maintenance** shows where it is. Closing the window cancels an update that
still waits for **BOOT** and **RESET**, never one that writes. **Quit** does
not stop the writing either: it opens the page **Maintenance** instead. If the
update stops, the page keeps the step it stopped at and says what to do: click
**Try again**, or follow the [update guide](flashing.md).

### Update required

A lamp that still runs firmware v2 or earlier cannot work with Disled v3 or
later. The app says "Lamp needs an update", and nothing that talks to the lamp
works until then. **Update** on the page **Maintenance**, which **Update** in
the popup opens, starts the same update as above, and the lamp runs firmware v3
a minute later. The other settings and the app updates stay available.

### Install another version

**Install another version…**, on the page **Maintenance**, lists every
version, newest first: the recommended one is chosen, and the one the lamp runs
is marked as current. **Release notes** opens those of the chosen version. The
page then guides the install as above. Without a lamp, the button says
**Choose a version…**: a lamp that no longer starts gets its firmware back
through its update mode.

**Back to an earlier Disled.** The list holds firmware 3.x only, which suits
the app 3.1 too. To go further back, flash by hand
([flashing guide](flashing.md#flash)) the firmware of the line you want, then
install the app that goes with it:

| Back to | Firmware | App |
|---|---|---|
| Disled v3 | any 3.x | [Disled 3.1.0](https://github.com/Oui-Dev/Disled/releases/tag/app-v3.1.0) |
| Disled v2 | [2.2.1](https://github.com/Oui-Dev/Disled/releases/tag/fw-v2.2.1) | [Disled 2.2.3](https://github.com/Oui-Dev/Disled/releases/tag/app-v2.2.3) |
| Disled v1 | [1.0.0](https://github.com/Oui-Dev/Disled/releases/tag/fw-v1.0.0) | [Disled 1.1.2](https://github.com/Oui-Dev/Disled/releases/tag/app-v1.1.2) |

That app will offer the latest Disled again: turn off **Check for updates
every day** to silence it.

## Health and measurements

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/user-guide/lamp-page-dark.png">
  <img alt="The page Maintenance: the health of the lamp, where every line says OK, then the tools to test it, to measure and to copy a report, then its last restart, its firmware and its serial number" src="images/user-guide/lamp-page-light.png" width="640">
</picture>

The page **Maintenance** says how the lamp does. You will not need it every
day.

- **Health.** Each line says OK, or what is wrong:
  - **Light sensor.** Whether it answers, or the reading errors since the
    lamp started.
  - **Touch lid.** The touch readings lost since the lamp started.
  - **Stability.** The crashes and the freezes of the firmware since the
    lamp was plugged in. A crash comes with its last registers, for the
    developers.
- **Lamp test.** The lamp shows red, green, blue and warm white, which
  you check, then glows blue. Touch the lid within 10 s.
- **Live measurements.** Touch, light, LED current and level, live, for as
  long as they show. **Record**, **Stop**, then **Export as CSV** saves them
  to a file. A recording goes on while you look at another page, but lives
  only in the memory of the window: closing the window, turning off the
  computer or a power cut loses it, so export it first.
- **Report.** What an issue needs: the versions, the counters of the lamp and
  the settings, without its serial number or any name.
- **Last restart.** Its cause, and how long ago. After **Restart**, the lamp
  comes back in a few seconds, green unless it follows a plugin.
- **Firmware.** Its version, and the serial number of the lamp
  ([another version](#install-another-version)).

## Troubleshooting

| Symptom | What to do |
|---|---|
| "Looking for the lamp…" | Right after the app starts, this can take up to a minute on a computer with a USB device that answers slowly, such as some gaming mice. |
| "No lamp" | Use a cable that carries data, and plug the lamp into the computer or a powered hub. |
| "Lamp out of reach" | The computer sees the lamp but does not let Disled open it. Unplug it and plug it back in, and close the other programs that may use it. On Linux, install the package, whose rule gives access to the lamp ([Install the app](#install-the-app)). |
| "Lamp needs an update" | The lamp still runs firmware v2 or earlier: click **Update** ([Update required](#update-required)). |
| "Lamp too new" | The firmware of the lamp is newer than the app knows: update Disled ([Updates](#updates)). |
| The tray icon is missing (Windows) | Look behind the **^** arrow of the taskbar, then drag the icon onto the taskbar. |
| The lamp turns off by itself | An object laid on the lid turns it off after 2 s. At a high touch sensitivity, a hand held above the lid can too. Without a computer, it turns off after 2 h without a touch ([Auto-off](#the-lamp)). |
| The lamp is off and its touch does nothing (Windows) | Disled is not running, so Windows put the lamp to sleep. Start Disled ([On Windows, keep the app running](#the-lamp)). |
| A short touch does nothing | The lamp follows a plugin: hold for 2 s to turn it off or on, or choose **Manual** in the popup. |
| Light or quick taps do not count | Move the sensitivity toward **More sensitive** a step at a time ([Touch](#touch)), for instance on a laptop on battery, where the touch can read weaker. Between quick taps, lift your finger a few centimeters, or tap firmly: a tap counts by how far it rises above the hand. |
| The lamp stays in a call | An app keeps the microphone open, such as a browser tab or an assistant that waits for its wake word. Close it, or turn **Calls** off in the popup. |
| **Calls** stays off | macOS needs version 14.2 or later. |
| A plugin receives nothing | Check that it is enabled and that its installation steps were followed. A program that goes through a proxy must leave `127.0.0.1` out of it ([plugins](plugins/events.md#behind-a-proxy)). |
| Too bright or too dim in automatic mode | Move the slider of the popup to the right or to the left, or turn **Auto** off for a fixed level. |
| The lamp turns off when the computer sleeps | This is expected. It comes back when the computer wakes up. |
| The lamp is dimmer on a phone charger | This is expected. Without a computer, it limits its power. |
| Lamp update: "Waiting for the lamp" never ends | Check the button order (hold **BOOT**, press and release **RESET**, release **BOOT**), the driver on Windows, and a cable that carries data. |
| Lamp update: "The update stopped" | Click **Try again**. To flash by hand, see the [update guide](flashing.md). |
| The lamp stays dark after an update | Press **RESET**, or unplug the lamp and plug it back in. |

## Get help

**Report a problem**, on the **General** page of the window, copies a report
and opens the [issues](https://github.com/Oui-Dev/Disled/issues). Open one
with:

- The report: paste it. It holds the versions of the app and of the lamp
  firmware, the health of the lamp and your settings. It has no serial
  number and no name of yours.
- The version of your system, on the last line of the report.
- What you did, what happened, and what you expected.
- The log of the app, `Disled.log`, in its
  [log folder](plugins/programs.md#log). It says when the app started, found
  or lost the lamp and updated, and what failed. It holds no secret, but an
  error can name a folder of your computer. With **Calls** on, it also says
  when each call began and, on macOS, in which app: delete these lines if you
  prefer to keep them to yourself.
- For a touch or light problem, a recording: on the page **Maintenance**, open
  **Live measurements**, **Record**, reproduce the problem, **Stop**, then
  **Export as CSV** and attach the file.
- For a lamp that shows a call when you are in none, the last line
  `a call begins: process … records` of the log, in the
  [log folder](plugins/programs.md#log), and the app that has this
  number in the Task Manager, in Activity Monitor or in the system monitor.
