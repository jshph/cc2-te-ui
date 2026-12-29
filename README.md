# cc2-te-ui

A Teenage Engineering-inspired touchscreen interface for the **Elegoo Centauri Carbon 2** running **OpenCentauri COSMOS**.

Designed for the CC2's built-in display with pure black OLED contrast, quiet Swiss typography, and playful mechanical animations—spinning filament spools, live filament feed, gliding toolhead, and rotating fan blades. Runs entirely on the printer with no Wi-Fi required.

| Printing | Idle |
|---|---|
| ![Printing](docs/01_home_printing.png) | ![Idle](docs/02_home_idle.png) |

| Temps & Fans | Canvas 4-Spool Deck |
|---|---|
| ![Temps](docs/03_temp_mixer.png) | ![Canvas](docs/04_canvas_afc.png) |

| Move & Macros | System |
|---|---|
| ![Move](docs/05_move_macros.png) | ![System](docs/07_sys_local.png) |

## What's Included

- **Live print view** — animated spool, toolhead, layer progress, ETA, pause/cancel, and a live tune overlay (speed, flow, Z-offset, and mid-print object exclusion).
- **Temps & fans** — rotary dials for nozzle, bed, part fan, and exhaust with PLA/PETG presets and Aux fan controls.
- **Canvas (4-lane AFC)** — live spool colors, tool mapping, tap-to-load, extrude/retract, unload, cut, and nozzle clean.
- **Move & macros** — XY/Z jogging, live Z-offset, bed tramming, calibration checks, exhaust flap, and motors off.
- **Local files** — browse and start prints stored on the printer with a confirmation prompt.
- **Safe rollback** — switch back to Grumpyscreen anytime right from the **sys** tab.

## Install

Requires an Elegoo Centauri Carbon 2 running [OpenCentauri COSMOS](https://github.com/OpenCentauri).

```sh
./deploy/install.sh <PRINTER_IP>
```

Prebuilt binaries are also available on the [Releases](https://github.com/jshph/cc2-te-ui/releases) page.

To switch back to Grumpyscreen at any time, tap **sys → switch to grumpyscreen** on the printer or run:

```sh
./deploy/install.sh <PRINTER_IP> --rollback
```

## Preview on Desktop

Try the interactive emulator on macOS or Linux without a printer:

```sh
cargo run --release
```

Press `1`–`6` to switch screens and `M` to cycle between printing, idle, and paused states. To connect the emulator to a live printer on your network:

```sh
cargo run --release -- --host <PRINTER_IP>:80
```

## License

MIT. Uses the [Inter](https://rsms.me/inter/) typeface (SIL Open Font License 1.1).
