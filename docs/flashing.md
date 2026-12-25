# Flashing the firmware

You flash Disled over USB, through the bootloader in the ROM of the
CH32V203. That bootloader stays in place whatever firmware you write, so a
bad firmware never bricks a board: the BOOT button always brings it back.
Write the `.hex` or the `.bin` of a build, never the `.elf`, which is for
the debugger. The buttons sit on the board, so the enclosure has to be
open. The CH32V203 starts its bootloader only from a reset with BOOT held,
never from software.

## From the desktop app

The desktop app offers a new firmware when the connected lamp runs an older
one: **Update**, on the page **Maintenance** of its main window, guides the
update, the Windows driver included ([user guide](user-guide.md#updates)). A
lamp on firmware v2 or earlier gets the same button. A lamp that should run
another version gets it from **Install another version…** on the same page, and
one that no longer starts from **Choose a version…**, which takes its place
without a lamp. The app empties the whole flash before it writes the firmware.

The rest of this page is for development and for flashing by hand, as for
a firmware 2.x or 1.0.0, which takes a lamp back to Disled v2 or v1
([user guide](user-guide.md#install-another-version)).

## Enter the bootloader

1. Plug the board into the computer, directly or through a hub.
2. Hold **BOOT**, press and release **RESET**, then release **BOOT**.
   Holding BOOT while plugging the cable in works too.
3. The chip now shows up as a WCH device instead of Disled. Flash it
   right away.

## First time on Windows: install the WinUSB driver

PlatformIO and the desktop app flash with
[`wchisp`](https://github.com/ch32-rs/wchisp), which talks to the
bootloader through WinUSB.

1. Enter the bootloader (above).
2. Run [Zadig](https://zadig.akeo.ie/), then **Options**, **List All
   Devices**.
3. Select the WCH device, whose USB ID is `4348:55E0` or `1A86:55E0`.
4. Choose **WinUSB** and click **Replace Driver** or **Install Driver**.

This replaces the official WCH driver for that device, so WCH's own
WCHISPTool no longer sees it. That is expected.

macOS needs no driver.

## Flash

From `firmware/`:

```sh
pio run -e debug -t upload     # development firmware: HID + CDC console
pio run -e release -t upload   # production firmware: HID only
```

To flash a published build instead, download `disled-fw-X.Y.Z.hex`, or
`disled-fw-X.Y.Z-debug.hex`, from the
[releases page](https://github.com/Oui-Dev/Disled/releases) and run
[wchisp](https://github.com/ch32-rs/wchisp) directly. PlatformIO installs
it in `~/.platformio/packages/tool-wchisp`:

```sh
wchisp erase                   # the whole flash, as the desktop app does
wchisp flash disled-fw-X.Y.Z.hex
```

`wchisp flash` erases only the sectors the new firmware covers: after a
larger firmware, such as a debug build, the rest of the old one would stay
behind it. `wchisp erase` first empties the whole flash.

The same two commands flash a local build
(`firmware/.pio/build/<env>/firmware.hex`) or a CI artifact. WCH's own
tools work too: WCHISPStudio on macOS, and WCHISPTool on Windows, which
needs WCH's driver in place of WinUSB
([above](#first-time-on-windows-install-the-winusb-driver)).

After flashing, press **RESET**, or unplug the board and plug it back in.
The lamp starts green and shows up as:

| Build | USB ID | Interfaces |
|---|---|---|
| debug | `1209:0002` | HID "Disled control" + serial port "Disled console" |
| release | `1209:0001` | HID "Disled control" |

For a batch of boards, `disled-factory` flashes and tests them one after
the other ([production.md](production.md)).

## Debug console

A debug build adds a serial port. Open it with any terminal, at any baud
rate:

```sh
pio device monitor          # PlatformIO picks the port
```

Type `help` for the list of commands:

| Command | Use |
|---|---|
| `state` | lamp, USB link and LED output, the duties to 1/16 tick |
| `set on\|off\|auto\|color <0-15>\|level <1-100>\|bias <-50..50>\|sensitivity <-50..50>` | change the lamp as the host does; a color slot must hold a color, so 4 to 15 need a host that set them |
| `watch <ms>\|off` | stream touch, light (lux, count, level) and current (`watch 20`: every touch window) |
| `cap <mA>\|off` | override the LED current cap, for the heat test of [bringup.md](bringup.md#8-heat) only |
| `alert [breaths] [period ms]` | breathe as for an alert from the host, 3 breaths of 1.5 s by default; `alert 0` stops it |
| `autooff <s>` | make the [auto-off](behavior.md#auto-off) come after s seconds without a host, 1 to 7200, instead of 2 h, until the lamp restarts |
| `raw <r> <g> <b>\|off` | set the three LED duties in sub-ticks, scaled down to the current cap, for the [LED calibration](bringup.md#led-calibration) |
| `pat <i> <r> <g> <b>\|on <n>\|off` | set entry i (0 to 31) of a pattern of PWM periods in whole ticks, then cycle its first n entries, for the LED calibration; a pattern over the current cap is refused, and a USB suspend ends it |

The page **Maintenance** of the desktop app shows the rest: the health of the
lamp, its test, and every counter in the **Report**.

## Troubleshooting

| Symptom | Check |
|---|---|
| `wchisp` finds no device | The board is in its bootloader, Zadig installed WinUSB for the WCH device on Windows, and the cable carries data. |
| The lamp stays dark after flashing | Press RESET. The bootloader keeps running until a reset. |
| Windows shows an old interface set | Uninstall the device in Device Manager. Windows caches the interfaces per USB ID, which is why debug and release builds use different PIDs. |
| The console port does not appear | Only debug builds have it. |
