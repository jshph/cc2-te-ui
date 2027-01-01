//! Live printer state model + offline mock scenarios for local macOS emulation.

use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrintPhase {
    Connecting,
    Starting,
    Standby,
    Preheating,
    Busy,
    Preparing,
    Printing,
    Paused,
    Complete,
    Cancelled,
    Error,
}

#[derive(Clone, Debug)]
pub struct LaneState {
    pub index: u8,         // 1..=4
    #[allow(dead_code)]
    pub name: String,      // "CANVAS_1"
    pub map: String,       // "T0".."T3"
    pub prep: bool,        // filament at entry sensor
    pub load: bool,        // loaded past entry
    pub tool_loaded: bool, // currently in toolhead
    pub material: String,  // "PETG", "PLA", ""
    pub color: u32,        // 0xRRGGBB
    pub odometer_m: f32,   // meters extruded
}

#[derive(Clone, Debug)]
pub struct GcodeFile {
    pub path: String,
    pub size_bytes: u64,
    pub modified: f64,
}

#[derive(Clone, Debug)]
pub struct PrinterState {
    pub connected: bool,
    pub klippy_state: String,
    pub klippy_message: String,
    pub idle_state: String,
    pub phase: PrintPhase,
    pub filename: String,
    pub display_message: String,
    pub progress: f32,
    pub current_layer: u32,
    pub total_layer: u32,
    pub print_duration_s: f32,
    pub estimated_total_s: f32,

    pub pause_pending: bool,
    pub cancel_pending: bool,

    pub nozzle_temp: f32,
    pub nozzle_target: f32,
    pub nozzle_power: f32,
    pub bed_temp: f32,
    pub bed_target: f32,
    pub bed_power: f32,
    pub chamber_temp: f32,

    pub part_fan: f32, // 0.0..1.0
    pub aux_fan: f32,  // 0.0..1.0
    pub case_fan: f32, // 0.0..1.0
    pub case_led: bool,

    pub homed_axes: String,
    pub pos: [f32; 3],
    pub z_offset: f32,
    pub speed_factor: f32,
    pub flow_factor: f32,
    pub exhaust_open: bool,

    pub exclude_objects: Vec<String>,
    pub excluded_objects: Vec<String>,

    pub afc_state: String,
    pub afc_error: bool,
    pub afc_message: String,
    pub active_lane: Option<u8>,
    pub lanes: [LaneState; 4],
    pub files: Vec<GcodeFile>,

    /// Rolling telemetry history (nozzle, bed, chamber) for oscilloscope trace
    pub temp_history: VecDeque<(f32, f32, f32)>,

    pub brightness: u8,
    pub local_ip: String,
    pub toast: Option<(String, u64)>, // (message, expire_tick_ms)
}

impl Default for PrinterState {
    fn default() -> Self {
        Self::mock_printing()
    }
}

impl PrinterState {
    pub fn empty_disconnected() -> Self {
        Self {
            connected: false,
            klippy_state: "connecting".into(),
            klippy_message: "waiting for local moonraker".into(),
            idle_state: "Idle".into(),
            phase: PrintPhase::Connecting,
            filename: String::new(),
            display_message: String::new(),
            progress: 0.0,
            current_layer: 0,
            total_layer: 0,
            print_duration_s: 0.0,
            estimated_total_s: 0.0,
            pause_pending: false,
            cancel_pending: false,
            nozzle_temp: 24.0,
            nozzle_target: 0.0,
            nozzle_power: 0.0,
            bed_temp: 23.0,
            bed_target: 0.0,
            bed_power: 0.0,
            chamber_temp: 23.0,
            part_fan: 0.0,
            aux_fan: 0.0,
            case_fan: 0.0,
            case_led: false,
            homed_axes: String::new(),
            pos: [0.0, 0.0, 0.0],
            z_offset: 0.0,
            speed_factor: 1.0,
            flow_factor: 1.0,
            exhaust_open: false,
            exclude_objects: Vec::new(),
            excluded_objects: Vec::new(),
            afc_state: "Idle".into(),
            afc_error: false,
            afc_message: String::new(),
            active_lane: None,
            lanes: default_lanes(),
            files: Vec::new(),
            temp_history: VecDeque::with_capacity(120),
            brightness: 100,
            local_ip: "offline / local".into(),
            toast: None,
        }
    }

    pub fn mock_printing() -> Self {
        let mut s = Self::empty_disconnected();
        s.connected = true;
        s.klippy_state = "ready".into();
        s.klippy_message = "Printer is ready".into();
        s.idle_state = "Printing".into();
        s.phase = PrintPhase::Printing;
        s.filename = "ECC2_COSMOS_enclosure_bracket_v4.gcode".into();
        s.display_message = "Printing layer 64/148".into();
        s.progress = 0.432;
        s.current_layer = 64;
        s.total_layer = 148;
        s.print_duration_s = 1942.0;
        s.estimated_total_s = 4495.0;
        s.nozzle_temp = 241.8;
        s.nozzle_target = 242.0;
        s.nozzle_power = 0.46;
        s.bed_temp = 75.1;
        s.bed_target = 75.0;
        s.bed_power = 0.24;
        s.chamber_temp = 31.4;
        s.part_fan = 0.60;
        s.aux_fan = 0.0;
        s.case_fan = 0.70;
        s.case_led = true;
        s.homed_axes = "xyz".into();
        s.pos = [142.4, 98.2, 12.8];
        s.z_offset = -0.020;
        s.active_lane = Some(1);
        s.exclude_objects = vec![
            "BRACKET_LEFT_0".into(),
            "BRACKET_RIGHT_1".into(),
            "CLIP_A_2".into(),
        ];
        s.local_ip = "192.168.10.123".into();
        s.files = mock_files();
        for i in 0..96 {
            let t = i as f32 / 95.0;
            let noz = if t < 0.22 {
                26.0 + (242.0 - 26.0) * (t / 0.22)
            } else {
                242.0 + (i as f32 * 0.4).sin() * 0.7
            };
            let bed = if t < 0.18 {
                24.0 + (75.0 - 24.0) * (t / 0.18)
            } else {
                75.0 + (i as f32 * 0.2).cos() * 0.4
            };
            let chm = 23.0 + 8.4 * t;
            s.temp_history.push_back((noz, bed, chm));
        }
        s
    }

    #[allow(dead_code)]
    pub fn mock_idle() -> Self {
        let mut s = Self::mock_printing();
        s.idle_state = "Idle".into();
        s.phase = PrintPhase::Standby;
        s.filename.clear();
        s.display_message.clear();
        s.progress = 0.0;
        s.current_layer = 0;
        s.total_layer = 0;
        s.print_duration_s = 0.0;
        s.nozzle_temp = 26.4;
        s.nozzle_target = 0.0;
        s.nozzle_power = 0.0;
        s.bed_temp = 25.1;
        s.bed_target = 0.0;
        s.bed_power = 0.0;
        s.chamber_temp = 24.2;
        s.part_fan = 0.0;
        s.case_fan = 0.0;
        s.temp_history.clear();
        for i in 0..96 {
            let t = i as f32 / 95.0;
            s.temp_history.push_back((
                55.0 - 28.6 * t,
                42.0 - 16.9 * t,
                25.5 - 1.3 * t,
            ));
        }
        s
    }

    #[allow(dead_code)]
    pub fn mock_preparing() -> Self {
        let mut s = Self::mock_printing();
        s.phase = PrintPhase::Preparing;
        s.progress = 0.01;
        s.current_layer = 0;
        s.print_duration_s = 0.0;
        s.nozzle_temp = 178.4;
        s.nozzle_target = 242.0;
        s.bed_temp = 74.8;
        s.bed_target = 75.0;
        s.display_message = "Heating nozzle & probing bed mesh".into();
        s
    }

    #[allow(dead_code)]
    pub fn mock_paused() -> Self {
        let mut s = Self::mock_printing();
        s.phase = PrintPhase::Paused;
        s.display_message = "Paused".into();
        s.part_fan = 0.0;
        s
    }

    #[allow(dead_code)]
    pub fn mock_shutdown() -> Self {
        let mut s = Self::mock_paused();
        s.klippy_state = "shutdown".into();
        s.klippy_message = "Shutdown due to webhooks request. Once the underlying issue is corrected, use FIRMWARE_RESTART.".into();
        s.phase = PrintPhase::Error;
        s.nozzle_target = 0.0;
        s.bed_target = 0.0;
        s
    }

    pub fn push_temp_sample(&mut self) {
        if self.temp_history.len() >= 120 {
            self.temp_history.pop_front();
        }
        self.temp_history
            .push_back((self.nozzle_temp, self.bed_temp, self.chamber_temp));
    }
}

fn default_lanes() -> [LaneState; 4] {
    [
        LaneState {
            index: 1,
            name: "CANVAS_1".into(),
            map: "T0".into(),
            prep: true,
            load: true,
            tool_loaded: true,
            material: "PETG".into(),
            color: 0x222226,
            odometer_m: 116.8,
        },
        LaneState {
            index: 2,
            name: "CANVAS_2".into(),
            map: "T1".into(),
            prep: true,
            load: false,
            tool_loaded: false,
            material: "PLA".into(),
            color: 0x9E9E9E,
            odometer_m: 42.1,
        },
        LaneState {
            index: 3,
            name: "CANVAS_3".into(),
            map: "T2".into(),
            prep: true,
            load: false,
            tool_loaded: false,
            material: "PETG".into(),
            color: 0xFF5500,
            odometer_m: 8.4,
        },
        LaneState {
            index: 4,
            name: "CANVAS_4".into(),
            map: "T3".into(),
            prep: false,
            load: false,
            tool_loaded: false,
            material: "".into(),
            color: 0x3A3A44,
            odometer_m: 0.0,
        },
    ]
}

fn mock_files() -> Vec<GcodeFile> {
    vec![
        GcodeFile {
            path: "ECC2_COSMOS_enclosure_bracket_v4.gcode".into(),
            size_bytes: 4_820_112,
            modified: 1798509000.0,
        },
        GcodeFile {
            path: "ECC2_COSMOS_swap_tower_20x20_C1PETG_C4PLA.gcode".into(),
            size_bytes: 83_504,
            modified: 1798508000.0,
        },
        GcodeFile {
            path: "gridfinity_2x3_bin_petg_020.gcode".into(),
            size_bytes: 7_310_420,
            modified: 1798490000.0,
        },
        GcodeFile {
            path: "cal_06_final_3mm_coupon_petg.gcode".into(),
            size_bytes: 412_900,
            modified: 1798440000.0,
        },
        GcodeFile {
            path: "desk_cable_clip_x6_pla_matte.gcode".into(),
            size_bytes: 1_940_220,
            modified: 1798400000.0,
        },
    ]
}
