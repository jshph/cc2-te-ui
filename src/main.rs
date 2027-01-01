//! Entrypoint for cc2-te-ui:
//! - `--features sim` (macOS/desktop): interactive 2x window emulator + `--dump-screenshots <dir>`
//! - `--features fbdev` (CC2 ARMv7 Linux): direct /dev/fb0 mmap + /dev/input/event0 touch + local 127.0.0.1:80 Moonraker

mod gfx;
mod moonraker;
mod state;
mod theme;
mod ui;

use crate::gfx::{Canvas, FontAtlas, HEIGHT, WIDTH};
use crate::moonraker::spawn_moonraker_worker;
use crate::state::PrinterState;
use crate::ui::UiApp;
use std::sync::{Arc, Mutex};

fn main() {
    let args: Vec<String> = std::env::args().collect();

    #[cfg(feature = "sim")]
    {
        if let Some(pos) = args.iter().position(|a| a == "--dump-screenshots") {
            let dir = args.get(pos + 1).map(|s| s.as_str()).unwrap_or("screenshots");
            sim::dump_screenshots(dir);
            return;
        }
        let host = arg_val(&args, "--host");
        let mock = arg_val(&args, "--mock").unwrap_or_else(|| "printing".into());
        let scale: usize = arg_val(&args, "--scale")
            .and_then(|s| s.parse().ok())
            .unwrap_or(2);
        sim::run_window(host, &mock, scale);
    }

    #[cfg(all(feature = "fbdev", not(feature = "sim")))]
    {
        let host = arg_val(&args, "--host").unwrap_or_else(|| "127.0.0.1:80".into());
        fbdev::run_fbdev(host);
    }
}

fn arg_val(args: &[String], flag: &str) -> Option<String> {
    args.iter()
        .position(|a| a == flag)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

#[cfg(feature = "sim")]
mod sim {
    use super::*;
    use crate::moonraker::PrinterCmd;
    use crate::ui::Screen;
    use minifb::{Key, MouseButton, MouseMode, Window, WindowOptions};
    use std::fs::{self, File};
    use std::io::BufWriter;
    use std::path::Path;
    use std::sync::mpsc::Sender;
    use std::time::Duration;

    pub fn dump_screenshots(dir: &str) {
        fs::create_dir_all(dir).expect("create screenshot dir");
        let mut canvas = Canvas::new();
        let mut fonts = FontAtlas::new();
        let mut app = UiApp::new();

        let printing = PrinterState::mock_printing();
        let idle = PrinterState::mock_idle();
        let preparing = PrinterState::mock_preparing();
        let shutdown = PrinterState::mock_shutdown();

        let shots: [(&str, Screen, &PrinterState); 9] = [
            ("01_home_printing.png", Screen::Home, &printing),
            ("02_home_idle.png", Screen::Home, &idle),
            ("03_temp_mixer.png", Screen::Temp, &printing),
            ("04_canvas_afc.png", Screen::Canvas, &printing),
            ("05_move_macros.png", Screen::Move, &printing),
            ("06_files_local.png", Screen::Files, &printing),
            ("07_sys_local.png", Screen::Sys, &printing),
            ("08_home_preparing.png", Screen::Home, &preparing),
            ("09_home_shutdown.png", Screen::Home, &shutdown),
        ];

        for (name, screen, st) in shots {
            app.screen = screen;
            app.frame = 12;
            app.render(&mut canvas, &mut fonts, st);
            save_png(Path::new(dir).join(name), &canvas.pixels);
            println!("Saved {dir}/{name}");
        }
    }

    fn save_png<P: AsRef<Path>>(path: P, pixels: &[u32]) {
        let file = File::create(path).expect("create png");
        let w = BufWriter::new(file);
        let mut enc = png::Encoder::new(w, WIDTH as u32, HEIGHT as u32);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().expect("png header");
        let mut rgb = Vec::with_capacity(WIDTH * HEIGHT * 3);
        for &p in pixels {
            rgb.push(((p >> 16) & 0xFF) as u8);
            rgb.push(((p >> 8) & 0xFF) as u8);
            rgb.push((p & 0xFF) as u8);
        }
        writer.write_image_data(&rgb).expect("png data");
    }

    pub fn run_window(host: Option<String>, mock: &str, scale: usize) {
        let initial = if host.is_some() {
            PrinterState::empty_disconnected()
        } else {
            match mock {
                "idle" => PrinterState::mock_idle(),
                "paused" => PrinterState::mock_paused(),
                _ => PrinterState::mock_printing(),
            }
        };
        let state = Arc::new(Mutex::new(initial));
        let tx: Option<Sender<PrinterCmd>> = host.map(|h| spawn_moonraker_worker(h, Arc::clone(&state)));

        let win_w = WIDTH * scale;
        let win_h = HEIGHT * scale;
        let mut window = Window::new(
            "CC2 // TE-UI Emulator (532x300) — [1-6] Screens, [M] Mock State, [ESC] Quit",
            win_w,
            win_h,
            WindowOptions::default(),
        )
        .expect("create minifb window");
        window.set_target_fps(30);

        let mut canvas = Canvas::new();
        let mut fonts = FontAtlas::new();
        let mut app = UiApp::new();
        let mut scaled = vec![0u32; win_w * win_h];
        let mut was_down = false;
        let mut mock_idx = 0u8;

        while window.is_open() && !window.is_key_down(Key::Escape) {
            if window.is_key_pressed(Key::Key1, minifb::KeyRepeat::No) { app.screen = Screen::Home; }
            if window.is_key_pressed(Key::Key2, minifb::KeyRepeat::No) { app.screen = Screen::Temp; }
            if window.is_key_pressed(Key::Key3, minifb::KeyRepeat::No) { app.screen = Screen::Canvas; }
            if window.is_key_pressed(Key::Key4, minifb::KeyRepeat::No) { app.screen = Screen::Move; }
            if window.is_key_pressed(Key::Key5, minifb::KeyRepeat::No) { app.screen = Screen::Files; }
            if window.is_key_pressed(Key::Key6, minifb::KeyRepeat::No) { app.screen = Screen::Sys; }

            if tx.is_none() && window.is_key_pressed(Key::M, minifb::KeyRepeat::No) {
                mock_idx = (mock_idx + 1) % 5;
                let mut st = state.lock().unwrap();
                *st = match mock_idx {
                    0 => PrinterState::mock_printing(),
                    1 => PrinterState::mock_idle(),
                    2 => PrinterState::mock_preparing(),
                    3 => PrinterState::mock_paused(),
                    _ => PrinterState::mock_shutdown(),
                };
            }

            let is_down = window.get_mouse_down(MouseButton::Left);
            if let Some((mx, my)) = window.get_mouse_pos(MouseMode::Clamp) {
                let x = (mx as usize / scale) as i32;
                let y = (my as usize / scale) as i32;
                if is_down {
                    app.handle_touch_down(x, y);
                } else if was_down {
                    let mut st = state.lock().unwrap();
                    if let Some(cmd) = app.handle_touch_up(x, y, &mut st) {
                        if let Some(ref sender) = tx {
                            let _ = sender.send(cmd);
                        }
                    }
                }
            }
            was_down = is_down;

            {
                let st = state.lock().unwrap();
                app.render(&mut canvas, &mut fonts, &st);
            }

            if scale == 1 {
                window.update_with_buffer(&canvas.pixels, WIDTH, HEIGHT).unwrap();
            } else {
                for y in 0..HEIGHT {
                    for x in 0..WIDTH {
                        let px = canvas.pixels[y * WIDTH + x];
                        for sy in 0..scale {
                            let row = (y * scale + sy) * win_w + x * scale;
                            for sx in 0..scale {
                                scaled[row + sx] = px;
                            }
                        }
                    }
                }
                window.update_with_buffer(&scaled, win_w, win_h).unwrap();
            }
            std::thread::sleep(Duration::from_millis(16));
        }
    }
}

#[cfg(all(feature = "fbdev", not(feature = "sim")))]
mod fbdev {
    use super::*;
    use std::fs::OpenOptions;
    use std::io::Read;
    use std::os::unix::fs::{FileExt, OpenOptionsExt};
    use std::os::unix::io::AsRawFd;
    use std::time::{Duration, Instant};

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct InputEvent {
        tv_sec: libc::c_long,
        tv_usec: libc::c_long,
        ev_type: u16,
        code: u16,
        value: i32,
    }

    const EV_KEY: u16 = 0x01;
    const EV_ABS: u16 = 0x03;
    const BTN_TOUCH: u16 = 0x14a;
    const ABS_X: u16 = 0x00;
    const ABS_Y: u16 = 0x01;
    const ABS_MT_POSITION_X: u16 = 0x35;
    const ABS_MT_POSITION_Y: u16 = 0x36;

    const FBIOGET_VSCREENINFO: libc::c_ulong = 0x4600;
    const FBIOPAN_DISPLAY: libc::c_ulong = 0x4606;
    const FBIOBLANK: libc::c_ulong = 0x4611;

    pub fn run_fbdev(host: String) {
        let state = Arc::new(Mutex::new(PrinterState::empty_disconnected()));
        let tx = spawn_moonraker_worker(host, Arc::clone(&state));

        let fb_file = OpenOptions::new()
            .read(true)
            .write(true)
            .open("/dev/fb0")
            .expect("open /dev/fb0");
        let fb_fd = fb_file.as_raw_fd();

        // Ensure framebuffer is unblanked and backlight is on
        unsafe {
            libc::ioctl(fb_fd, FBIOBLANK as _, 0 as libc::c_int);
        }
        let _ = std::process::Command::new("/usr/bin/brightness")
            .arg("100")
            .status();

        // Fetch fb_var_screeninfo (160 bytes on 32-bit Linux) for FBIOPAN_DISPLAY
        let mut vinfo = [0u8; 160];
        let have_vinfo = unsafe { libc::ioctl(fb_fd, FBIOGET_VSCREENINFO as _, vinfo.as_mut_ptr()) == 0 };

        let mut touch = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK)
            .open("/dev/input/event0")
            .ok();

        let mut canvas = Canvas::new();
        let mut fonts = FontAtlas::new();
        let mut app = UiApp::new();
        let mut fb_bytes = vec![0u8; WIDTH * HEIGHT * 4];

        let mut cur_x: i32 = 0;
        let mut cur_y: i32 = 0;
        let mut touching = false;
        let mut last_input = Instant::now();
        let mut sleeping = false;

        let ev_size = std::mem::size_of::<InputEvent>();
        let mut buf = vec![0u8; ev_size * 16];

        loop {
            if let Some(ref mut f) = touch {
                while let Ok(n) = f.read(&mut buf) {
                    if n < ev_size {
                        break;
                    }
                    for chunk in buf[..n].chunks_exact(ev_size) {
                        let ev: InputEvent = unsafe { std::ptr::read_unaligned(chunk.as_ptr() as *const InputEvent) };
                        match (ev.ev_type, ev.code) {
                            (EV_ABS, ABS_X) | (EV_ABS, ABS_MT_POSITION_X) => {
                                cur_x = ev.value.clamp(0, WIDTH as i32 - 1);
                            }
                            (EV_ABS, ABS_Y) | (EV_ABS, ABS_MT_POSITION_Y) => {
                                cur_y = ev.value.clamp(0, HEIGHT as i32 - 1);
                            }
                            (EV_KEY, BTN_TOUCH) => {
                                last_input = Instant::now();
                                if sleeping {
                                    sleeping = false;
                                    unsafe {
                                        libc::ioctl(fb_fd, FBIOBLANK as _, 0 as libc::c_int);
                                    }
                                    let b = state.lock().unwrap().brightness;
                                    let _ = std::process::Command::new("/usr/bin/brightness")
                                        .arg(b.to_string())
                                        .status();
                                    continue;
                                }
                                if ev.value == 1 {
                                    touching = true;
                                    app.handle_touch_down(cur_x, cur_y);
                                } else if ev.value == 0 && touching {
                                    touching = false;
                                    let mut st = state.lock().unwrap();
                                    if let Some(cmd) = app.handle_touch_up(cur_x, cur_y, &mut st) {
                                        let _ = tx.send(cmd);
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }

            if !sleeping && last_input.elapsed() > Duration::from_secs(600) {
                sleeping = true;
                let _ = std::process::Command::new("/usr/bin/brightness").arg("0").status();
            }

            if !sleeping {
                {
                    let st = state.lock().unwrap();
                    app.render(&mut canvas, &mut fonts, &st);
                }
                // Pack 0xFFRRGGBB (opaque alpha) and write via pwrite so DRM fbdev flushes damage!
                for (i, &px) in canvas.pixels.iter().enumerate() {
                    let argb = (px | 0xFF00_0000).to_le_bytes();
                    let off = i * 4;
                    fb_bytes[off..off + 4].copy_from_slice(&argb);
                }
                let _ = fb_file.write_all_at(&fb_bytes, 0);
                if have_vinfo {
                    unsafe {
                        libc::ioctl(fb_fd, FBIOPAN_DISPLAY as _, vinfo.as_mut_ptr());
                    }
                }
                std::thread::sleep(Duration::from_millis(50)); // 20 FPS -> ultra-low CPU on ARMv7
            } else {
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    }
}
