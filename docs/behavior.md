# Lamp behavior

This is the reference specification of what the lamp does. The firmware
state machine (`firmware/lib/disled_core/lamp_fsm`) and its unit tests
implement it, and the scenarios at the end verify it on a real board.

## State

| Item | Values |
|---|---|
| Power | `ON`, `OFF` |
| Color | a palette slot: 0 to 3 for the built-in colors, green, orange, red and warm white, 4 to 15 for custom colors that the host defines |
| Brightness mode | `AUTO` (follows the room light) or `MANUAL` (1 to 100 %) |
| Touch mode | `NORMAL` or `POWER_ONLY` |
| Touch cycle | the colors a short press steps through: 1 to 9 slots |
| USB state | `UNCONFIGURED`, `CONFIGURED`, `SUSPENDED` |

At power-up the lamp is `ON`, `GREEN`, `AUTO`, with normal touch, the touch
cycle green, orange, red, no custom color and no correction. The firmware
stores nothing in flash. The desktop app sends its custom colors, its touch
cycle and its settings again at every connection, and the lamp keeps them
until it restarts.

## Touch

| Gesture | Lamp on | Lamp off |
|---|---|---|
| Short press (released before 2 s) | Next color of the touch cycle, and the first one after the last. A color outside the cycle, such as warm white in the default cycle, goes to the first. Ignored in power-only mode. | Ignored |
| Long press (held for 2 s) | Turns off at 2 s, while the finger is still down | Turns on at 2 s, with the last color |
| Contact longer than 10 s | Taken for an object on the lid: no further action, and the baseline recalibrates | Same |

Each contact triggers at most one action. In its first half second it ends
as soon as the signal of the finger has halved, so that quick taps count even
when the finger stays near the lid between them.

The lamp tells the host of every short press, whatever it does with it: in
both modes, on or off, and during an alert. The desktop app hands these
presses to the plugins that read the lamp ([plugins](plugins/lamp.md)), so
that a plugin can use the lid as a button, even while the lamp follows it.
A long press is told by the change it makes.

The power-only mode suits a host that chooses the color, as the desktop app
does while it follows a plugin: a short press changes nothing on the
lamp, and a long press still turns it on or off. The lamp goes back to
normal touch by itself when the USB link leaves the configured state, and
after 10 s without any command, as when the app stopped without a word. The
app keeps the mode with a command every 3 s.

During an alert the touch does nothing, in both modes: no color change and
no power change, though the host still hears of a short press. A press
still held when the alert ends does nothing either, not even at its
release, and the host does not hear of it. During the breaths that warn of
the [auto-off](#auto-off), a touch only keeps the lamp on.

## Host control (USB HID)

- The host reads the state and can set any subset of: power, color (a slot
  that holds a color), brightness mode, manual level (1 to 100 %) and touch
  mode.
- It defines the custom colors of slots 4 to 15, as CIE 1931
  chromaticities, which the lamp shows through its LED calibration as the
  light of that very color, those beyond the triangle of its LEDs brought
  inside, and empties them. An emptied slot leaves the touch cycle, and a
  lamp that shows it takes the first color of the cycle.
- It reads the triangle of the colors that the LEDs show (`GAMUT`).
- It sets the touch cycle: 1 to 9 slots that hold a color, none twice.
  Setting the cycle does not change the color shown.
- It starts an alert, 1 to 10 breaths over the lamp color
  ([Transitions](#transitions)).
- Every change, whatever its source (touch, host, automatic brightness, USB
  or the silence of the host), produces a state notification with an
  increasing sequence number.
- Every short press produces a press notification, before the state
  notification of the color it changed, if any. A press notification that
  cannot leave within 500 ms, as when no program reads the lamp, is
  dropped.
- In `AUTO` mode the notification carries the level currently applied, so
  that a fixed level can start from it.
- The host can shift the automatic curve ("brighter" or "darker", −50 to
  +50 %). Manual mode ignores it.
- The host can correct the touch sensitivity, from −50 % to +50 %: a positive
  value asks for a lighter touch. A change during a press waits for its
  release.
- The host can read diagnostics (resets, faults, stack margin, error
  counters, both corrections) and run the self-test below.

## Transitions

Color and power changes fade over about 300 ms. In `AUTO` mode the level
follows the room light on a logarithmic scale. The lamp follows a light
switched on or off in about 1.5 s, ignores a hand or a shadow passing in
front of the sensor, and follows small changes slowly, without ever
hunting.

Levels are perceived brightness, from 1 to 100 %, and the lamp spreads
them over 3 to 100 %: level 1 % shows 3 %. Dimmer, the pulses of a
channel would last only a few timer ticks, where the LED barely lights
and its colors drift. Hosts see and send the levels unchanged.

An alert breathes over the lamp color, up from a dim lamp and down from a
bright one, for the number of breaths and the period the host asks, then
ends by itself and tells the host. The desktop app always asks for three
breaths of 1.5 s. The lamp must be on: an alert never waits for it. Turning
the lamp off, a USB suspend, the self-test and the departure of the host end
it.

## USB states and LED power limits

| USB state | When | Lamp | Touch | LED current cap |
|---|---|---|---|---|
| `UNCONFIGURED` | Power-up, plain charger, hub without a host | Works locally, off after 2 h without a touch ([auto-off](#auto-off)) | Active | 70 mA |
| `CONFIGURED` | Enumerated by a host | Normal | Active | 125 mA |
| `SUSPENDED` | Host asleep, or on Windows no program holds the lamp open | Off at once | Ignored | 0 |

Suspend turns the LED off without a fade, because a suspended USB device
must drop its current within a few milliseconds. The touch and the light
sensor stop, and the chip slows down to 1 MHz. On resume, the lamp fades
back to its previous state, with normal touch.

Windows 11 also suspends a release lamp that no program holds open, 1 to
2 s after the last one closes it (selective suspend), and wakes it when a
program opens it again. The debug build, whose serial console Windows does
not suspend, stays lit.

The caps use the worst-case LED currents at 100 % duty: 86 mA for red,
63 mA for green and 125 mA for blue. When a color would exceed the cap,
the firmware scales the three channels down together, which keeps the hue.
A pure color fits within 125 mA. Warm white would draw about 150 mA at
100 %: it keeps about 80 % of its power with a host, and less than half
without one.

## Auto-off

A lamp that no host drives, its USB link unconfigured, as on a phone
charger or on the hub of a monitor whose computer left, turns itself off
after 2 h without a touch. It warns first: for 15 s it breathes over its
color as during an alert, 10 breaths of 1.5 s. A finger on the lid stops
the breaths at once and keeps the lamp on, and does nothing else: no color
change and no power change, not even at its release. Otherwise the lamp
turns off at the end of the breaths.

The 2 h start again at every touch, even one that changes nothing, and
whenever the USB link changes, as when the computer leaves. A lamp with a
host never turns itself off, since the sleep of the host turns it off, and
a host that comes back during the breaths stops them.

A lamp that turned itself off turns on again in its last color as soon as
a host configures it, as when the computer is plugged into the monitor
again. A lamp turned off by a long press stays off, as does one turned on
and off again since the auto-off.

## Self-test (production)

On request from the host, the lamp shows red, green, blue and warm white
for 1.5 s each, checks that the light sensor answers and that the idle
touch reading is plausible, then glows blue and waits up to 10 s for a
touch on the lid; a finger already on the lid must lift first. It then
restores its state and reports the results. A person checks the colors,
and the touch that ends the test does not change the lamp. During the
test the touch does nothing, and the lamp refuses the host's changes
("busy"). A USB suspend cuts the test short, and the lamp reports it
when the host wakes up. The departure of the host ends the test without a
report.

## Out of scope

Plugins and calls run in the desktop app, which chooses the lamp color
through the same commands as any host.

## Test scenarios

Run them on a board connected to a computer, with the desktop app open. On
Windows, run 17 and 21 with the debug build: Windows suspends a release
lamp that no program holds open
([USB states](#usb-states-and-led-power-limits)).

1. Plug in: the lamp shows green; the app shows it on, green, in automatic
   brightness.
2. Short press three times: orange, red, green.
3. Set warm white from the app, then short press: green.
4. Long press while on: the lamp turns off at 2 s with the finger still
   down. Releasing does nothing more.
5. Short press while off: nothing happens.
6. Long press while off: the lamp turns on at 2 s with the last color.
7. Leave a phone on the lid for 15 s: one action at 2 s, then the lamp
   ignores the contact. Removing the phone does nothing, and the touch
   works again afterwards.
8. In the popup, turn **Auto** off and set 30 %: the lamp dims. Turn it on
   again: the lamp follows the room light, and the slider sets the correction
   again.
9. Put the computer to sleep: the lamp turns off and the touch does
   nothing. Wake it up: the previous state comes back.
10. Plug the lamp into a phone charger: it works on its own and the LED
    current stays at or below 70 mA.
11. Every change, from the touch or from the app, shows up in the app at
    once, in the popup and in the icon.
12. In auto mode, set the brightness correction to +30 % then −30 %: the
    level of **Live measurements** rises then falls by about that much.
13. Run the self-test: four colors, then blue; touch the lid. The result
    shows every check passed, and the lamp is back in its previous state.
14. In the app, create a custom color and choose it: the lamp shows it.
    Short press: the lamp goes to the first color of the touch cycle.
15. Set the touch cycle to red, then the custom color: short presses
    alternate between them.
16. Delete the custom color while the lamp shows it: the lamp fades to the
    first color of the cycle.
17. In the app, follow a plugin that does not read the lamp,
    such as Claude Code: short presses do nothing, and a long press still
    turns the lamp off and on. End the app's process without quitting:
    after about 10 s, a short press changes the color again.
18. Start an alert from a plugin: three breaths, then the lamp stops by
    itself. Short and long presses during the breaths do nothing, and a
    press held past the end of the alert does nothing at its release.
19. Turn the lamp off and ask for an alert: nothing happens.
20. Set the touch sensitivity to +50 %: a light tap is enough, and a hand
    held 1 cm above the lid can count as a long press. At −50 %, light taps
    often miss.
21. Quit the app from its tray icon while the lamp shows a custom color: the
    lamp fades to green, short presses step through green, orange and red
    again, and the touch has no sensitivity correction. Quit during a call,
    or while the lamp follows a plugin: it takes the color it had
    before. An update that restarts the app does the same: the app then
    shows the call or the plugin again, and still gives that color back
    after it.
22. Install [the first plugin](plugins/README.md#a-first-plugin) of the
    plugin docs, which reads the presses on the lid, and follow it: each
    short press switches it between Available and Busy, though the lamp
    itself ignores short presses in this mode. During an alert, such as one
    of Claude Code, a short press still switches it, and the breaths go on.
23. With the debug build, plug the lamp into a powered hub, such as that of
    a monitor, with the computer on the hub, and type `autooff 60` in the
    console. Unplug the computer from the hub: a minute later the lamp
    breathes for 15 s, then turns off. Plug the computer back in: the lamp
    turns on in its last color. Unplug it again, and touch the lid during
    the breaths: they stop, the color stays, and the lamp stays on.
24. Follow a plugin, then go back to manual mode: the lamp takes the
    color it had before. Turn the plugin off while the lamp follows it,
    then on: the lamp takes that color, then follows the plugin again.
25. During a call, hold the lid until the lamp turns off, end the call, wait
    5 s and hold the lid again: the lamp comes back in its color from before
    the call.
