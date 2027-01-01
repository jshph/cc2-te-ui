//! Minimal pure-Rust HTTP/1.1 Moonraker client (zero OpenSSL / zero tokio / zero Wi-Fi dep).
//! Talks directly to 127.0.0.1:80 on the CC2, or any host:port for remote simulation.

use crate::state::{GcodeFile, LaneState, PrintPhase, PrinterState};
use serde_json::Value;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

#[derive(Clone, Debug)]
pub enum PrinterCmd {
    Gcode(String),
    Pause,
    Resume,
    Cancel,
    StartPrint(String),
    EmergencyStop,
    RefreshFiles,
    RestartKlipper,
    FirmwareRestart,
    SetBrightness(u8),
    SwitchToGrumpyscreen,
    RebootHost,
}

pub fn spawn_moonraker_worker(
    host_port: String,
    state: Arc<Mutex<PrinterState>>,
) -> Sender<PrinterCmd> {
    let (tx, rx): (Sender<PrinterCmd>, Receiver<PrinterCmd>) = mpsc::channel();
    let state_poll = Arc::clone(&state);
    let host_poll = host_port.clone();

    thread::spawn(move || {
        let mut tick: u32 = 0;
        loop {
            // Drain pending commands first so UI feels snappy
            while let Ok(cmd) = rx.try_recv() {
                exec_cmd(&host_poll, &cmd, &state_poll);
            }

            // Poll Klipper objects
            if let Ok(body) = http_request(&host_poll, "GET", QUERY_PATH, None) {
                if let Ok(json) = serde_json::from_str::<Value>(&body) {
                    if let Some(status) = json.pointer("/result/status") {
                        let mut st = state_poll.lock().unwrap();
                        st.connected = true;
                        apply_status(&mut st, status);
                        if tick % 4 == 0 {
                            st.push_temp_sample();
                        }
                    }
                }
            } else {
                let mut st = state_poll.lock().unwrap();
                st.connected = false;
                st.klippy_state = "offline".into();
                st.klippy_message = "waiting for local moonraker".into();
                st.phase = PrintPhase::Connecting;
            }

            // Refresh gcode file list & IP periodically
            if tick % 20 == 0 {
                refresh_files(&host_poll, &state_poll);
                refresh_ip(&host_poll, &state_poll);
            }

            tick = tick.wrapping_add(1);
            thread::sleep(Duration::from_millis(500));
        }
    });

    tx
}

const QUERY_PATH: &str = "/printer/objects/query?print_stats&virtual_sdcard&display_status&idle_timeout&extruder&heater_bed&temperature_sensor%20chamber&fan&fan_generic%20aux_fan&fan_generic%20case_fan&led%20case&gcode_move&toolhead&webhooks&exclude_object&AFC&AFC_stepper%20CANVAS_1&AFC_stepper%20CANVAS_2&AFC_stepper%20CANVAS_3&AFC_stepper%20CANVAS_4";

fn exec_cmd(host: &str, cmd: &PrinterCmd, state: &Arc<Mutex<PrinterState>>) {
    match cmd {
        PrinterCmd::Gcode(script) => {
            let encoded = url_encode(script);
            let _ = http_request(
                host,
                "POST",
                &format!("/printer/gcode/script?script={encoded}"),
                Some(""),
            );
        }
        PrinterCmd::Pause => {
            let _ = http_request(host, "POST", "/printer/print/pause", Some(""));
        }
        PrinterCmd::Resume => {
            let _ = http_request(host, "POST", "/printer/print/resume", Some(""));
        }
        PrinterCmd::Cancel => {
            let _ = http_request(host, "POST", "/printer/print/cancel", Some(""));
        }
        PrinterCmd::StartPrint(filename) => {
            let encoded = url_encode(filename);
            let _ = http_request(
                host,
                "POST",
                &format!("/printer/print/start?filename={encoded}"),
                Some(""),
            );
        }
        PrinterCmd::EmergencyStop => {
            let _ = http_request(host, "POST", "/printer/emergency_stop", Some(""));
        }
        PrinterCmd::RefreshFiles => {
            refresh_files(host, state);
        }
        PrinterCmd::RestartKlipper => {
            let _ = http_request(
                host,
                "POST",
                "/machine/services/restart?service=klipper",
                Some(""),
            );
        }
        PrinterCmd::FirmwareRestart => {
            let _ = http_request(host, "POST", "/printer/firmware_restart", Some(""));
        }
        PrinterCmd::SetBrightness(pct) => {
            let mut st = state.lock().unwrap();
            st.brightness = *pct;
            #[cfg(target_os = "linux")]
            {
                let _ = std::process::Command::new("/usr/bin/brightness")
                    .arg(pct.to_string())
                    .status();
            }
        }
        PrinterCmd::SwitchToGrumpyscreen => {
            #[cfg(target_os = "linux")]
            {
                let _ = std::process::Command::new("/bin/sh")
                    .arg("-c")
                    .arg("sed -i 's/^screen_ui *=.*/screen_ui = grumpyscreen/' /etc/klipper/config/cosmos.conf && /etc/init.d/gui-switcher restart")
                    .spawn();
            }
        }
        PrinterCmd::RebootHost => {
            let _ = http_request(host, "POST", "/machine/reboot", Some(""));
        }
    }
}

fn refresh_files(host: &str, state: &Arc<Mutex<PrinterState>>) {
    if let Ok(body) = http_request(host, "GET", "/server/files/list?root=gcodes", None) {
        if let Ok(json) = serde_json::from_str::<Value>(&body) {
            if let Some(arr) = json.get("result").and_then(|v| v.as_array()) {
                let mut files: Vec<GcodeFile> = arr
                    .iter()
                    .filter_map(|v| {
                        let path = v.get("path")?.as_str()?.to_string();
                        if !path.to_ascii_lowercase().ends_with(".gcode") {
                            return None;
                        }
                        let size_bytes = v.get("size").and_then(|x| x.as_u64()).unwrap_or(0);
                        let modified = v.get("modified").and_then(|x| x.as_f64()).unwrap_or(0.0);
                        Some(GcodeFile {
                            path,
                            size_bytes,
                            modified,
                        })
                    })
                    .collect();
                files.sort_by(|a, b| {
                    b.modified
                        .partial_cmp(&a.modified)
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                let mut st = state.lock().unwrap();
                st.files = files;
            }
        }
    }
}

fn refresh_ip(host: &str, state: &Arc<Mutex<PrinterState>>) {
    if let Ok(body) = http_request(host, "GET", "/machine/system_info", None) {
        if let Ok(json) = serde_json::from_str::<Value>(&body) {
            if let Some(addrs) = json.pointer("/result/system_info/network/wlan0/ip_addresses").and_then(|v| v.as_array()) {
                for a in addrs {
                    if a.get("family").and_then(|v| v.as_str()) == Some("ipv4") {
                        if let Some(ip) = a.get("address").and_then(|v| v.as_str()) {
                            let mut st = state.lock().unwrap();
                            st.local_ip = ip.to_string();
                            return;
                        }
                    }
                }
            }
        }
    }
}

fn apply_status(st: &mut PrinterState, v: &Value) {
    if let Some(ks) = v.pointer("/webhooks/state").and_then(|x| x.as_str()) {
        st.klippy_state = ks.to_string();
    }
    if let Some(km) = v.pointer("/webhooks/state_message").and_then(|x| x.as_str()) {
        st.klippy_message = km.to_string();
    }
    if let Some(is) = v.pointer("/idle_timeout/state").and_then(|x| x.as_str()) {
        st.idle_state = is.to_string();
    }
    if let Some(afc) = v.get("AFC") {
        if let Some(cs) = afc.get("current_state").and_then(|x| x.as_str()) {
            st.afc_state = cs.to_string();
        }
        st.afc_error = afc.get("error_state").and_then(|x| x.as_bool()).unwrap_or(false);
        st.afc_message = afc
            .pointer("/message/message")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
    }

    let mut raw_print_state = "standby";
    if let Some(ps) = v.get("print_stats") {
        raw_print_state = ps.get("state").and_then(|x| x.as_str()).unwrap_or("standby");
        st.filename = ps
            .get("filename")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        st.print_duration_s = ps
            .get("print_duration")
            .and_then(|x| x.as_f64())
            .unwrap_or(0.0) as f32;
        st.current_layer = ps
            .pointer("/info/current_layer")
            .and_then(|x| x.as_u64())
            .unwrap_or(0) as u32;
        st.total_layer = ps
            .pointer("/info/total_layer")
            .and_then(|x| x.as_u64())
            .unwrap_or(0) as u32;
    }

    let ext_target = v
        .pointer("/extruder/target")
        .and_then(|x| x.as_f64())
        .unwrap_or(0.0) as f32;
    let bed_target = v
        .pointer("/heater_bed/target")
        .and_then(|x| x.as_f64())
        .unwrap_or(0.0) as f32;

    // 1. Host / Klipper health ALWAYS overrides print_stats.state!
    st.phase = if st.klippy_state == "shutdown" || st.klippy_state == "error" {
        st.pause_pending = false;
        st.cancel_pending = false;
        PrintPhase::Error
    } else if st.klippy_state == "startup" {
        st.pause_pending = false;
        st.cancel_pending = false;
        PrintPhase::Starting
    } else {
        // 2. Job / Macro state when Klipper is ready
        match raw_print_state {
            "printing" => {
                if st.print_duration_s < 1.0 {
                    PrintPhase::Preparing
                } else {
                    PrintPhase::Printing
                }
            }
            "paused" => {
                st.pause_pending = false;
                PrintPhase::Paused
            }
            "complete" => {
                st.pause_pending = false;
                st.cancel_pending = false;
                PrintPhase::Complete
            }
            "cancelled" => {
                st.pause_pending = false;
                st.cancel_pending = false;
                PrintPhase::Cancelled
            }
            "error" => {
                st.pause_pending = false;
                st.cancel_pending = false;
                PrintPhase::Error
            }
            _ => {
                st.pause_pending = false;
                st.cancel_pending = false;
                if st.idle_state == "Printing" {
                    PrintPhase::Busy
                } else if ext_target > 1.0 || bed_target > 1.0 {
                    PrintPhase::Preheating
                } else {
                    PrintPhase::Standby
                }
            }
        }
    };

    if let Some(p) = v.pointer("/virtual_sdcard/progress").and_then(|x| x.as_f64()) {
        st.progress = p as f32;
        if st.progress > 0.02 && st.print_duration_s > 5.0 {
            st.estimated_total_s = st.print_duration_s / st.progress;
        }
    }
    if let Some(m) = v.pointer("/display_status/message").and_then(|x| x.as_str()) {
        if !m.is_empty() {
            st.display_message = m.to_string();
        }
    }

    if let Some(e) = v.get("extruder") {
        st.nozzle_temp = f32_field(e, "temperature", st.nozzle_temp);
        st.nozzle_target = f32_field(e, "target", st.nozzle_target);
        st.nozzle_power = f32_field(e, "power", st.nozzle_power);
    }
    if let Some(b) = v.get("heater_bed") {
        st.bed_temp = f32_field(b, "temperature", st.bed_temp);
        st.bed_target = f32_field(b, "target", st.bed_target);
        st.bed_power = f32_field(b, "power", st.bed_power);
    }
    if let Some(c) = v.get("temperature_sensor chamber") {
        st.chamber_temp = f32_field(c, "temperature", st.chamber_temp);
    }

    st.part_fan = v.pointer("/fan/speed").and_then(|x| x.as_f64()).unwrap_or(st.part_fan as f64) as f32;
    st.aux_fan = v.pointer("/fan_generic aux_fan/speed").and_then(|x| x.as_f64()).unwrap_or(st.aux_fan as f64) as f32;
    st.case_fan = v.pointer("/fan_generic case_fan/speed").and_then(|x| x.as_f64()).unwrap_or(st.case_fan as f64) as f32;

    if let Some(arr) = v.pointer("/led case/color_data/0").and_then(|x| x.as_array()) {
        let white = arr.get(3).and_then(|x| x.as_f64()).unwrap_or(0.0);
        let red = arr.first().and_then(|x| x.as_f64()).unwrap_or(0.0);
        st.case_led = white > 0.05 || red > 0.05;
    }

    if let Some(th) = v.get("toolhead") {
        if let Some(h) = th.get("homed_axes").and_then(|x| x.as_str()) {
            st.homed_axes = h.to_string();
        }
        if let Some(pos) = th.get("position").and_then(|x| x.as_array()) {
            for i in 0..3 {
                if let Some(val) = pos.get(i).and_then(|x| x.as_f64()) {
                    st.pos[i] = val as f32;
                }
            }
        }
    }
    if let Some(gm) = v.get("gcode_move") {
        st.speed_factor = f32_field(gm, "speed_factor", st.speed_factor);
        st.flow_factor = f32_field(gm, "extrude_factor", st.flow_factor);
        if let Some(z) = gm.pointer("/homing_origin/2").and_then(|x| x.as_f64()) {
            st.z_offset = z as f32;
        }
    }

    if let Some(eo) = v.get("exclude_object") {
        if let Some(objs) = eo.get("objects").and_then(|x| x.as_array()) {
            st.exclude_objects = objs
                .iter()
                .filter_map(|o| o.get("name").and_then(|n| n.as_str()).map(|s| s.to_string()))
                .collect();
        }
        if let Some(ex) = eo.get("excluded_objects").and_then(|x| x.as_array()) {
            st.excluded_objects = ex
                .iter()
                .filter_map(|n| n.as_str().map(|s| s.to_string()))
                .collect();
        }
    }

    st.active_lane = None;
    for idx in 1..=4u8 {
        let key = format!("AFC_stepper CANVAS_{idx}");
        if let Some(l) = v.get(&key) {
            let lane: &mut LaneState = &mut st.lanes[(idx - 1) as usize];
            lane.prep = l.get("prep").and_then(|x| x.as_bool()).unwrap_or(false);
            lane.load = l.get("load").and_then(|x| x.as_bool()).unwrap_or(false);
            lane.tool_loaded = l.get("tool_loaded").and_then(|x| x.as_bool()).unwrap_or(false);
            if lane.tool_loaded {
                st.active_lane = Some(idx);
            }
            if let Some(m) = l.get("current_map").and_then(|x| x.as_str()) {
                lane.map = m.to_string();
            }
            if let Some(mat) = l.get("material").and_then(|x| x.as_str()) {
                lane.material = mat.to_string();
            }
            if let Some(hex) = l.get("color").and_then(|x| x.as_str()) {
                if let Some(c) = parse_hex_color(hex) {
                    lane.color = c;
                }
            }
            lane.odometer_m = f32_field(l, "odometer_distance", lane.odometer_m);
        }
    }
}

fn f32_field(obj: &Value, key: &str, fallback: f32) -> f32 {
    obj.get(key)
        .and_then(|x| x.as_f64())
        .map(|x| x as f32)
        .unwrap_or(fallback)
}

fn parse_hex_color(s: &str) -> Option<u32> {
    let trimmed = s.trim().trim_start_matches('#');
    if trimmed.len() == 6 {
        u32::from_str_radix(trimmed, 16).ok()
    } else {
        None
    }
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => {
                out.push_str(&format!("%{:02X}", b));
            }
        }
    }
    out
}

fn http_request(host_port: &str, method: &str, path: &str, body: Option<&str>) -> Result<String, String> {
    let addr = host_port
        .to_socket_addrs()
        .map_err(|e| e.to_string())?
        .next()
        .ok_or_else(|| "no addr".to_string())?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(1200))
        .map_err(|e| e.to_string())?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(2000)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(1200)));

    let payload = body.unwrap_or("");
    let req = format!(
        "{method} {path} HTTP/1.1\r\nHost: {host_port}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{payload}",
        payload.len()
    );
    stream.write_all(req.as_bytes()).map_err(|e| e.to_string())?;

    let mut raw = Vec::with_capacity(8192);
    stream.read_to_end(&mut raw).map_err(|e| e.to_string())?;
    let sep = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| "bad http response".to_string())?;
    let headers = String::from_utf8_lossy(&raw[..sep]).to_ascii_lowercase();
    let body_bytes = &raw[sep + 4..];

    if headers.contains("transfer-encoding: chunked") {
        Ok(decode_chunked(body_bytes))
    } else {
        Ok(String::from_utf8_lossy(body_bytes).into_owned())
    }
}

fn decode_chunked(mut data: &[u8]) -> String {
    let mut out = Vec::with_capacity(data.len());
    loop {
        let Some(pos) = data.windows(2).position(|w| w == b"\r\n") else {
            break;
        };
        let len_str = String::from_utf8_lossy(&data[..pos]);
        let size = usize::from_str_radix(len_str.split(';').next().unwrap_or("").trim(), 16)
            .unwrap_or(0);
        data = &data[pos + 2..];
        if size == 0 || data.len() < size {
            break;
        }
        out.extend_from_slice(&data[..size]);
        data = if data.len() >= size + 2 {
            &data[size + 2..]
        } else {
            &[]
        };
    }
    String::from_utf8_lossy(&out).into_owned()
}
