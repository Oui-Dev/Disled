# Architecture

Disled has three parts that share one protocol:

```
 ┌────────────── lamp (CH32V203) ──────────────┐        ┌──────── desktop app (Tauri) ────────┐
 │ touch ─┐                                    │  USB   │ Rust: USB worker, codec, control,   │
 │ light ─┼─> lamp state ─> LED output (PWM)   │<──────>│ plugins, microphone, updates        │
 │ host ──┘        └─> notifications           │  HID   │ Vue: popup and windows              │
 └─────────────────────────────────────────────┘        └─────────────────────────────────────┘
                      protocol/README.md + protocol/vectors/v3.json
```

The lamp owns its state. The touch changes it locally, the host reads and
changes it, and the lamp notifies every change. [behavior.md](behavior.md)
specifies the behavior itself. The lamp keeps nothing across a restart:
the desktop app sends it the custom colors, the touch cycle and its settings
at every connection. While the lamp follows an integration, and during a
call, the app chooses its color.

## Firmware

### Layers

| Layer | Path | Depends on | Role |
|---|---|---|---|
| Application | `src/app/` | everything below | wiring, scheduling, alerts and auto-off, host protocol, debug commands, tunables; tested on faked hardware |
| Diagnostics | `src/diag/` | usb, core | line console over CDC (debug builds) |
| USB | `src/usb/` | bsp, TinyUSB, core | descriptors, link state, HID queues, CDC stream |
| Drivers | `src/drivers/` | bsp, SDK | LED PWM, TouchKey, I2C, VEML7700 |
| Board support | `src/bsp/` | SDK | pin map, clocks, time base, watchdog, unique ID, faults |
| Core | `lib/disled_core/` | C library only | the logic, without I/O, unit tested: lamp state machine, touch, brightness, color and LED output, the reports of the protocol and the messages the lamp sends on its own, self-test; and the formatter of the debug console |

Only `src/bsp/ch32.h` includes the vendor device header. The core never
includes an SDK header, so it builds natively and runs under Unity in CI.

### Data flow

```
TIM3 CC4 interrupt (1 kHz, fixed PWM phase) ─> TouchKey sample ─> queue
                                                                    │
main loop ── touch task ─> touch_detector
                             ─> short/long press, but during an alert
                                     ─> lamp_fsm: touch cycle, touch mode
                             ─> finger on the lid ─> the auto-off waits again
          ── ALS task ─> VEML7700 count at one range, every 400 ms
                                     ─> lux ─> brightness
          ── output task (10 ms) ─> auto-off, palette ─> led_output:
                                     level, fade, alert breath, power cap,
                                     light tables ─> duties in 1/16 tick ─> led_pwm
          ── usb task ─> TinyUSB, link state (unconfigured/configured/suspended)
          ── host task ─> commands, STATE notifications, telemetry, end of an
                          alert, normal touch again after 10 s without a command
          ── console task (debug) ─> text commands, watch
          └─ watchdog feed, then the next round at once (see Power)

TIM3 update interrupt (20 kHz, every PWM period) ─> dithers the duties
                                     into whole ticks for the next period
```

### Concurrency

The firmware runs bare metal, in one cooperative loop (`app_poll` in
`src/app/app.c`), whose tasks each run to completion. Interrupt handlers
keep their work short:

| Interrupt | Work |
|---|---|
| SysTick, 1 kHz | millisecond counter |
| TIM3 update, 20 kHz | dithers the three LED duties into whole ticks for the next period, arms a TouchKey sample every 20 periods |
| TIM3 channel 4 | one TouchKey measurement (about 5 µs), pushed to a lock-free queue |
| USB (three vectors, one handler) | TinyUSB event capture; during suspend, first restores the full clock (EXTI line 18, USB wake-up) |
| HardFault, NMI | saves `mcause`, `mepc`, `mtval` in backup registers, resets |

All interrupts share one priority, so the QingKe hardware stack never
nests.

### Safety rules

- **One path to the LED.** Only `led_output` computes duties, and it
  always applies the current cap of the USB state
  ([behavior.md](behavior.md#usb-states-and-led-power-limits)). The cap
  uses worst-case currents and scales the three channels together, which
  keeps the hue. Custom colors and alert breaths go through it like the
  built-in colors.
- **Shared pins.** The firmware never configures PA10, bonded to USB D−,
  nor PB8, bonded to BOOT0. A static assertion guards the unused-pin masks.
- **No dynamic allocation, no floating point, no 64-bit division.** The
  code uses fixed point everywhere, with static assertions on the
  intermediate ranges. The 64-bit division of libgcc alone would cost
  2 KB of flash.
- **Every wait is bounded.** I2C waits time out after 3 ms. A missing light
  sensor leaves a fixed brightness, and the firmware probes it again every
  5 s. A TouchKey conversion gives up after about 100 µs.
- **Watchdog.** The loop feeds the independent watchdog (1 s) only after
  every task has run. The longest task took 0.5 ms when measured during
  development, 1.7 ms on the suspend clock: well within that second.
- **Faults are reported.** A crash leaves its cause in the backup registers,
  then the chip resets. The next boot reports the fault in `INFO` and in
  `DIAGNOSTICS`. `DIAGNOSTICS` also counts boots, watchdog resets and faults
  since power-up, and gives the smallest stack margin (the boot fills the
  stack with a pattern) and error counters.
- **Crystal failure.** When the crystal does not start, the PLL takes the
  internal oscillator, at the same 144 MHz: the lamp works as usual, touch and
  colors included, but USB stays off, since this clock is out of its
  tolerance. A crystal that fails as the host wakes up gets a second try.
- **The host may vanish.** HID does not tell the lamp when a host stops.
  A lamp left in power-only mode falls back to normal touch on its own
  ([behavior.md](behavior.md#touch)).

### Power

The core never sleeps, because WFI in the main loop hangs on this chip.
While the host sleeps (USB suspend), the firmware stops the LED timer, the
touch and the light sensor, and runs the core at 1 MHz from the internal
oscillator, with the crystal and the PLL off. The USB wake-up interrupt
restores the full clock before TinyUSB handles the resume.

### Memory

32 KB flash, 10 KB RAM. The firmware starts at 0x0 and may use the whole
flash: the ROM bootloader of WCH, which writes it, lives outside it.
PlatformIO prints the flash and RAM use after each build, the 2 KB stack
included, and fails when the flash overflows; the linker refuses a RAM
overflow. Link-time optimization is on. The debug build, with its console,
leaves under 3 KB of flash.

### Configuration

Every tunable lives in `src/app/app_config.h` or `src/app/app_config.c`,
with the reason for its value. [bringup.md](bringup.md) checks them on a
new board.

### LED output

The PWM runs at 20 kHz with 3600 ticks of 14 ns. Duties are in sixteenths
of a tick: at the bottom of the range a channel lasts only a few ticks, and
whole ticks would make dim fades step and the color drift. The TIM3 update
interrupt spreads the fraction over 16 periods (`pwm_dither`).

The output chain (`led_output`) works on the light of each channel, a
fraction of its light at 100 % duty, and turns it into a duty at the end.
The slow gate edges (note N4 of
[hardware/README.md](../hardware/README.md#found-after-production)) make
short pulses give more light per tick than long ones, and the shortest
none, so a measured table per channel (`led_cal`) turns light into duty.
The table holds the measured light of every pulse length up to 128 ticks,
and a straight line beyond. The dithering mixes two neighbouring lengths
linearly, so the table inverts exactly. The fade mixes light, the alert
breath scales it, and the current cap scales the three channels alike until
the current of the duties fits.

The palette (`palette`) holds the LED drive and the chromaticity of the four
built-in colors and of the custom ones that the host sets, all at full
brightness; the level then scales their light, level 1 % showing 3 % of
perceived brightness (`color_level_shown`). The built-in colors are given
with both. A custom color comes as a CIE 1931 chromaticity, x and y, and a 3x3
matrix (`led_cal_drive`) turns x, y and 1 − x − y into the light of the
three LEDs that has that very chromaticity, without a division: the scale
of the product drops out when the largest channel goes back to full light.
A chromaticity outside the triangle of the LED primaries (`app_led_gamut`,
which `GAMUT` tells the host) takes the least white that brings it inside,
which keeps its hue. The matrix and the tables come from a measured calibration
([bringup.md](bringup.md#led-calibration)). An alert (`alert`) moves the
perceived brightness of the lamp color along a smoothstep, after the fade,
up from a dim lamp and down from a bright one. The warning of the auto-off
is such an alert, which the application starts by itself and whose last
breath turns the lamp off.

### Touch detection

`touch_detector` averages the TouchKey samples over 20 ms, one mains
period, and measures the drop below a slow baseline, in per mille. A press
must reach an absolute threshold **and** rise above the floor, the lowest
value of the last 320 ms. It ends halfway back down, or under the absolute
release threshold. A hand resting near the lid lifts the signal to the
level of a light touch, and only this rise separates the taps on top of it.
The baseline freezes while a hand is near, so that it cannot drift under the
hand and blunt the next touch. It takes the hand for an object only once it
stays the object time without a tap: a rise of half a press, even one too
light to fire, starts the wait again. It follows the signal again once the
last 320 ms are clear of the hand, so that a finger leaving after each tap
does not pull it down.

The sensitivity correction of the host multiplies the press, release and
rise thresholds by `(100 − percent) / 100`; a change during a press waits
for its release. During an alert, the warning of the auto-off included, the
touch task keeps feeding the detector but drops its gestures, and the
release of a press that outlived the breaths.

### Testing

- `pio test -e native` runs one Unity suite per core module but the formatter
  (`firmware/test/test_<module>`), the touch detector on synthetic signals
  (mains hum, drift, objects, finger at power-up, hand resting near the
  lid, sensitivity).
- `test_app_config` checks the shipped configuration (`app_config.c`) the
  same way: the light tables and the color matrix hold what the code relies
  on without a check at boot, the dimmest level lights every channel of a
  built-in color, each built-in color is the drive of its chromaticity, the
  corners of the gamut light each LED alone, and the touch settings behave on
  the measured board.
- `pio test -e native_app` runs the application itself, `app.c` and
  `app_host.c`, on faked hardware (`firmware/test/test_app`): scenarios of
  [behavior.md](behavior.md), seen from the host, the lid and the LED.
- The structs of `protocol.h` are the bytes of the wire. The protocol tests
  check them byte for byte against `protocol/vectors/v3.json`, the same file
  the app tests use.
- `pio check` runs cppcheck on `src/` and the core, in both builds, at every
  severity.
- [bringup.md](bringup.md) lists the checks on a real board.

## Desktop app

The backend, in Rust (`app/src-tauri/src`), owns the lamp, the settings,
the [plugins](plugins/README.md) and the updates. The windows, in Vue
(`app/src`), show what it tells them and send what the user asks. USB
stays in Rust because the macOS web view has no WebHID, and because a
connection owned by the backend keeps working while every window is
hidden. [app/README.md](../app/README.md#layout) lists the modules.

### Threads

Tauri runs the windows (`windows.rs`), the tray (`tray.rs`) and the
commands of the windows (`main.rs`) on its main thread, or on its async
runtime for the async commands. The app adds:

| Thread | Module | Owns |
|---|---|---|
| `disled-usb` | `device.rs` | the lamp through hidapi: discovery, reconnection, a queue of commands, the heartbeat, the messages decoded by `crates/disled-protocol`, and after the INFO of a version 3 lamp its settings, colors and touch cycle again ([connection](../protocol/README.md#connection)) |
| `disled-mic` | `calls/` | the reading of the microphone in use, while the control wants it |
| `disled-updates` | `updates.rs` | the checks of the app and of the firmware, at start-up then daily |
| `disled-firmware` | `firmware.rs` | a lamp install: download, signature check, then wchisp (`crates/disled-flash`) |
| `disled-plugin-<id>` | `plugins/process.rs` | the program of a plugin, its pipes and its restarts |
| tasks on the async runtime | `plugins/http.rs`, `plugins/mod.rs` | the local server of the plugins, and the states whose time runs out |

What they share lives in the objects that Tauri manages, each behind a
lock of its own: the settings, the palette, the control, the host of the
plugins, the status of the updates. The USB worker takes its commands
through a queue.

### Events

The backend tells every window of a change through Tauri events:
`device-connection`, `device-message` (the telemetry to the Diagnostics
window only), `device-protocol-error`, `settings-changed`,
`colors-changed`, `locale-changed`, `control-changed`, `plugins-changed`
(with no token), `update-status` and `firmware-status`. A window that opens
reads each value once, then follows its event (`follow` in
`src/ipc/events.ts`). A window that shows the lamp also asks it for its
INFO, its GAMUT and its STATE (`src/stores/lamp.ts`).

### Control

`control.rs` decides what the app sets on the lamp beyond the choices of
the user: the source the lamp follows, the user or one integration; the
power-only touch while an integration drives the lamp, kept by a command
every 3 s; the color of its state, as often as
[states](plugins/states.md#states) allows, and shown in slot 14 when it is
a chromaticity of the plugin itself; the color of a call; the alerts of the
plugins; and the lamp handed back to its own colors, cycle and sensitivity
when the app quits.
Its core, `Control::step`, is pure: it turns an `Input`, such as a STATE of
the lamp, a choice in the popup, the state of a plugin or the start of a
call, into effects. `control::input` runs it under a lock, from whatever
thread, then carries out the effects: commands for the USB worker, the
heartbeat, the microphone monitor. The host of the plugins works the same
way: a change leaves what the app must do in an outbox (`plugins/host.rs`),
which `plugins/mod.rs` carries out.

### Front end

Every window loads the same page, `src/App.vue`, which picks the view of
its window label and starts the Pinia stores of that view (`src/stores`).
The stores reach the backend through `src/ipc`, typed commands and events,
with the types that ts-rs writes from the Rust ones (`src/bindings`). The
components only render the stores and send intentions, such as "choose
this color" or "follow this integration". The messages of both languages
live in `src/locales`, which the backend also reads for the tray and the
window titles (`i18n.rs`).

## Production tool

`tools/disled-factory` is a command-line program for batches of lamps
([production.md](production.md)). Board after board, it waits for the ROM
bootloader, flashes the signed release build with wchisp, checks the
`INFO` of the restarted lamp, runs `SELF_TEST` while the operator watches
the colors and touches the lid, and appends a row to a CSV log. It shares
two crates with the app: the protocol codec and the USB IDs
(`crates/disled-protocol`), and the flashing code, wchisp and the firmware
signatures (`crates/disled-flash`).
