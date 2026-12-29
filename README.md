# cc2-te-ui

A **100% local**, lightweight, Teenage Engineering (OP-1 Field / OP-XY inspired) touchscreen UI written in pure Rust for the **Elegoo Centauri Carbon 2 (CC2)** running **OpenCentauri COSMOS**.

- **Zero Wi-Fi dependency:** Runs natively on the printer's ARMv7 CPU and talks directly to local Moonraker (`127.0.0.1:80`).
- **Tiny footprint:** Single `1.7 MB` statically linked `armv7-unknown-linux-musleabihf` binary (with embedded Inter fonts, zero runtime shared library dependencies) rendering directly to `/dev/fb0` (`532×300`, 32bpp) and reading `/dev/input/event0`.
- **Live mechanical animations:** Rotating OP-1 tape-reel filament spools, animated curved PTFE filament flow pulses, gliding CoreXY toolhead with growing print layers, and 3-blade fan rotors spinning at live fan speed.
- **Built-in desktop emulator:** Run and test the exact same `532×300` renderer on macOS/Linux against offline mock states or a live Moonraker host.

## Screenshots (`532×300`)

| Home (Printing) | Home (Idle) |
|---|---|
| ![Home Printing](docs/01_home_printing.png) | ![Home Idle](docs/02_home_idle.png) |

| Temp & Fans Mixer | Canvas 4-Spool AFC Deck |
|---|---|
| ![Temp Mixer](docs/03_temp_mixer.png) | ![Canvas AFC](docs/04_canvas_afc.png) |

| Move & COSMOS Macros | Local G-codes & System |
|---|---|
| ![Move & Macros](docs/05_move_macros.png) | ![System](docs/07_sys_local.png) |

## Screens & Features

- **`home`** — Animated spool + PTFE feed + gliding toolhead while printing; 3-trace thermal oscilloscope while idle; 4-channel OP-1 color-coded telemetry (`nozzle`, `bed`, `chamber`, `fan`); live `tune` overlay (`speed %`, `flow %`, `z offset`, `save z offset`, mid-print **`exclude object`**); 1-tap `firmware restart` recovery banner on Klipper shutdown/error.
- **`temp`** — 4 OP-1 rotary dials (`nozzle`, `bed`, `part fan`, `exhaust`) with live spinning fan rotors, `all off`, `pla 210/60`, `petg 242/75`, and `aux 0 / 50 / 100`.
- **`canvas`** — 4-lane AFC spool deck (`c1`–`c4`, `t0`–`t3`) with live filament colors, odometer, converging 4-way hub, tap-to-load, plus `retract`, `extrude`, `unload`, `cut`, and `clean noz`.
- **`move`** — XY jog pad (`0.1 / 1 / 10 / 50 mm`), Z jog, live Z-offset, and COSMOS macros (`check cal`, `tram bed`, `move tray`, `z calibrate`, `exhaust open/close`, `motors off`).
- **`files`** — Local `/user-resource/gcodes` browser with 2-step print confirmation.
- **`sys`** — Screen brightness (`20–100%`), `firmware restart`, `restart klipper`, 1-tap **`switch to grumpyscreen`** rollback, and `reboot`.

## Install on Elegoo CC2 (OpenCentauri COSMOS)

### Option A: Prebuilt Release Binary
Download `cc2-te-ui-armv7-musl` from the [Releases](https://github.com/jshph/cc2-te-ui/releases) page, or build from source and run:

```sh
./deploy/install.sh <CC2_IP>
```

The installer:
1. Places the static binary in persistent `/user-resource/cc2-te-ui/cc2-te-ui`.
2. Installs `/etc/init.d/atomscreen` (backing up any existing init script to `.orig`).
3. Sets `screen_ui = atomscreen` in `/etc/klipper/config/cosmos.conf` (an officially validated `config-manager` option) and restarts `/etc/init.d/gui-switcher`.

### Rollback to Grumpyscreen
Tap **`sys` → `switch to grumpyscreen`** on the printer touchscreen, or run:

```sh
./deploy/install.sh <CC2_IP> --rollback
```

## Local Emulation & Building from Source

```sh
# 1. Interactive 2x desktop emulator (offline mock — keys 1-6 switch tabs, M cycles printing/idle/paused)
cargo run --release

# 2. Interactive emulator connected to a live CC2 over LAN
cargo run --release -- --host 192.168.10.123:80

# 3. Headless PNG screenshot dump of all screens
cargo run --release -- --dump-screenshots ./shots

# 4. Cross-compile static ARMv7 musl binary for CC2 (uses rust-lld via .cargo/config.toml)
rustup target add armv7-unknown-linux-musleabihf
cargo build --release --no-default-features --features fbdev --target armv7-unknown-linux-musleabihf
```

## License

MIT. Embedded **Inter** font files are licensed under the SIL Open Font License 1.1.
