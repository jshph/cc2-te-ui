//! Teenage Engineering OP-1 Field / OP-XY inspired 532x300 UI.
//! Pure black OLED canvas, lowercase Swiss neo-grotesk (Inter Light/Regular/Medium),
//! zero dashboard card clutter, and live mechanical vector animations.

use crate::gfx::{Canvas, FontAtlas, FontId, Rect, HEIGHT, WIDTH};
use crate::moonraker::PrinterCmd;
use crate::state::{PrintPhase, PrinterState};
use crate::theme::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Home,
    Temp,
    Canvas,
    Move,
    Files,
    Sys,
}

impl Screen {
    pub const ALL: [Screen; 6] = [
        Screen::Home,
        Screen::Temp,
        Screen::Canvas,
        Screen::Move,
        Screen::Files,
        Screen::Sys,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Screen::Home => "home",
            Screen::Temp => "temp",
            Screen::Canvas => "canvas",
            Screen::Move => "move",
            Screen::Files => "files",
            Screen::Sys => "sys",
        }
    }
}

#[derive(Clone, Debug)]
pub enum Action {
    Nav(Screen),
    ToggleLed,
    PromptEstop,
    PromptCancel,
    PromptPrint(String),
    PromptGrumpyscreen,
    PromptReboot,
    PromptExclude(String),
    ToggleTune,
    AdjustSpeed(i32),
    AdjustFlow(i32),
    Extrude(bool), // true = extrude, false = retract
    ToggleExhaust,
    FirmwareRestart,
    ConfirmModal,
    AltModal,
    DismissModal,
    PauseResume,
    AdjustNozzle(i32),
    AdjustBed(i32),
    AdjustPartFan(i32),
    AdjustCaseFan(i32),
    SetAuxFan(u8),
    Preset(u16, u16),
    Cooldown,
    LoadLane(u8),
    UnloadFilament,
    RunGcode(String, String),
    SetJogStep(f32),
    Jog(&'static str, f32),
    ZOffset(f32),
    SelectFile(usize),
    ScrollFiles(i32),
    RefreshFiles,
    SetBrightness(u8),
    RestartKlipper,
}

#[derive(Clone, Debug)]
pub struct Modal {
    pub title: String,
    pub body: String,
    pub confirm_label: String,
    pub accent: u32,
    pub on_confirm: Box<Action>,
    pub alt_label: Option<String>,
    pub alt_accent: u32,
    pub on_alt: Option<Box<Action>>,
}

pub struct HitBox {
    pub rect: Rect,
    pub action: Action,
}

pub struct UiApp {
    pub screen: Screen,
    pub jog_step: f32,
    pub file_scroll: usize,
    pub selected_file: usize,
    pub show_tune: bool,
    pub modal: Option<Modal>,
    pub hitboxes: Vec<HitBox>,
    pub pressed_pos: Option<(i32, i32)>,
    pub frame: u64,
    // Smooth mechanical animation accumulators
    pub spool_angle: f32,
    pub part_fan_angle: f32,
    pub case_fan_angle: f32,
    pub flow_phase: f32,
}

impl UiApp {
    pub fn new() -> Self {
        Self {
            screen: Screen::Home,
            jog_step: 10.0,
            file_scroll: 0,
            selected_file: 0,
            show_tune: false,
            modal: None,
            hitboxes: Vec::with_capacity(64),
            pressed_pos: None,
            frame: 0,
            spool_angle: 0.35,
            part_fan_angle: 0.0,
            case_fan_angle: 0.5,
            flow_phase: 0.0,
        }
    }

    pub fn handle_touch_down(&mut self, x: i32, y: i32) {
        self.pressed_pos = Some((x, y));
    }

    pub fn handle_touch_up(
        &mut self,
        x: i32,
        y: i32,
        state: &mut PrinterState,
    ) -> Option<PrinterCmd> {
        self.pressed_pos = None;
        let hit = self
            .hitboxes
            .iter()
            .rev()
            .find(|h| h.rect.contains(x, y))
            .map(|h| h.action.clone());
        let Some(action) = hit else {
            return None;
        };
        self.apply_action(action, state)
    }

    fn apply_action(&mut self, action: Action, state: &mut PrinterState) -> Option<PrinterCmd> {
        let now_tick = self.frame;
        let mut toast = |msg: &str| {
            state.toast = Some((msg.to_string(), now_tick + 75));
        };

        match action {
            Action::Nav(s) => {
                self.screen = s;
                self.show_tune = false;
                if s == Screen::Files {
                    return Some(PrinterCmd::RefreshFiles);
                }
                None
            }
            Action::ToggleLed => {
                let next = !state.case_led;
                state.case_led = next;
                let w = if next { "1.0" } else { "0.0" };
                toast(if next { "light on" } else { "light off" });
                Some(PrinterCmd::Gcode(format!("SET_LED LED=case WHITE={w}")))
            }
            Action::PromptEstop => {
                self.modal = Some(Modal {
                    title: "emergency stop".into(),
                    body: "halt heaters and motion now?".into(),
                    confirm_label: "stop now".into(),
                    accent: RED,
                    on_confirm: Box::new(Action::RunGcode("__ESTOP__".into(), "e-stop sent".into())),
                    alt_label: None,
                    alt_accent: RED,
                    on_alt: None,
                });
                None
            }
            Action::PromptCancel => {
                if state.phase == PrintPhase::Preparing {
                    self.modal = Some(Modal {
                        title: "cancel print".into(),
                        body: "prep is running — queue cancel or abort now?".into(),
                        confirm_label: "after prep".into(),
                        accent: AMBER,
                        on_confirm: Box::new(Action::RunGcode("__CANCEL__".into(), "cancel queued".into())),
                        alt_label: Some("abort now".into()),
                        alt_accent: RED,
                        on_alt: Some(Box::new(Action::RunGcode("__ESTOP__".into(), "aborted (e-stop)".into()))),
                    });
                } else {
                    self.modal = Some(Modal {
                        title: "cancel print".into(),
                        body: format!("stop {}?", truncate(&state.filename, 28)),
                        confirm_label: "cancel".into(),
                        accent: RED,
                        on_confirm: Box::new(Action::RunGcode("__CANCEL__".into(), "cancelling…".into())),
                        alt_label: None,
                        alt_accent: RED,
                        on_alt: None,
                    });
                }
                None
            }
            Action::PromptPrint(file) => {
                self.modal = Some(Modal {
                    title: "start print".into(),
                    body: format!("plate clear? {}", truncate(&file, 26)),
                    confirm_label: "print".into(),
                    accent: ORANGE,
                    on_confirm: Box::new(Action::RunGcode(
                        format!("__START__:{file}"),
                        "starting print".into(),
                    )),
                    alt_label: None,
                    alt_accent: ORANGE,
                    on_alt: None,
                });
                None
            }
            Action::PromptGrumpyscreen => {
                self.modal = Some(Modal {
                    title: "switch ui".into(),
                    body: "switch back to grumpyscreen?".into(),
                    confirm_label: "switch".into(),
                    accent: AMBER,
                    on_confirm: Box::new(Action::RunGcode("__GRUMPY__".into(), "switching ui".into())),
                    alt_label: None,
                    alt_accent: AMBER,
                    on_alt: None,
                });
                None
            }
            Action::PromptReboot => {
                self.modal = Some(Modal {
                    title: "reboot".into(),
                    body: "reboot cosmos host now?".into(),
                    confirm_label: "reboot".into(),
                    accent: RED,
                    on_confirm: Box::new(Action::RunGcode("__REBOOT__".into(), "rebooting".into())),
                    alt_label: None,
                    alt_accent: RED,
                    on_alt: None,
                });
                None
            }
            Action::PromptExclude(obj) => {
                self.modal = Some(Modal {
                    title: "exclude object".into(),
                    body: format!("skip {} for rest of print?", truncate(&obj, 22)),
                    confirm_label: "exclude".into(),
                    accent: AMBER,
                    on_confirm: Box::new(Action::RunGcode(
                        format!("EXCLUDE_OBJECT NAME={obj}"),
                        format!("excluded {}", truncate(&obj, 16)),
                    )),
                    alt_label: None,
                    alt_accent: AMBER,
                    on_alt: None,
                });
                None
            }
            Action::ToggleTune => {
                self.show_tune = !self.show_tune;
                None
            }
            Action::AdjustSpeed(delta) => {
                let pct = ((state.speed_factor * 100.0).round() as i32 + delta).clamp(20, 200);
                state.speed_factor = pct as f32 / 100.0;
                toast(&format!("speed {pct}%"));
                Some(PrinterCmd::Gcode(format!("M220 S{pct}")))
            }
            Action::AdjustFlow(delta) => {
                let pct = ((state.flow_factor * 100.0).round() as i32 + delta).clamp(50, 150);
                state.flow_factor = pct as f32 / 100.0;
                toast(&format!("flow {pct}%"));
                Some(PrinterCmd::Gcode(format!("M221 S{pct}")))
            }
            Action::Extrude(forward) => {
                let temp = (state.nozzle_target as i32).max(220);
                if forward {
                    toast("extrude +10mm");
                    Some(PrinterCmd::Gcode(format!(
                        "_GUPPYSCREEN_EXTRUDE EXTRUDER_TEMP={temp} EXTRUDE_LEN=10 SPEED=5"
                    )))
                } else {
                    toast("retract -10mm");
                    Some(PrinterCmd::Gcode(format!(
                        "_GUPPYSCREEN_RETRACT EXTRUDER_TEMP={temp} EXTRUDE_LEN=10 SPEED=5"
                    )))
                }
            }
            Action::ToggleExhaust => {
                state.exhaust_open = !state.exhaust_open;
                if state.exhaust_open {
                    toast("exhaust open");
                    Some(PrinterCmd::Gcode("EXHAUST_OPEN".into()))
                } else {
                    toast("exhaust closed");
                    Some(PrinterCmd::Gcode("EXHAUST_CLOSE".into()))
                }
            }
            Action::FirmwareRestart => {
                toast("firmware restart");
                Some(PrinterCmd::FirmwareRestart)
            }
            Action::DismissModal => {
                self.modal = None;
                None
            }
            Action::ConfirmModal => {
                if let Some(m) = self.modal.take() {
                    return self.apply_action(*m.on_confirm, state);
                }
                None
            }
            Action::AltModal => {
                if let Some(m) = self.modal.take() {
                    if let Some(alt) = m.on_alt {
                        return self.apply_action(*alt, state);
                    }
                }
                None
            }
            Action::PauseResume => {
                if state.phase == PrintPhase::Paused {
                    toast("resuming…");
                    Some(PrinterCmd::Resume)
                } else {
                    state.pause_pending = true;
                    if state.phase == PrintPhase::Preparing {
                        toast("pause queued (after prep)");
                    } else {
                        toast("pausing…");
                    }
                    Some(PrinterCmd::Pause)
                }
            }
            Action::AdjustNozzle(delta) => {
                let next = (state.nozzle_target as i32 + delta).clamp(0, 300) as f32;
                state.nozzle_target = next;
                toast(&format!("nozzle {}°", next as i32));
                Some(PrinterCmd::Gcode(format!("M104 S{}", next as i32)))
            }
            Action::AdjustBed(delta) => {
                let next = (state.bed_target as i32 + delta).clamp(0, 110) as f32;
                state.bed_target = next;
                toast(&format!("bed {}°", next as i32));
                Some(PrinterCmd::Gcode(format!("M140 S{}", next as i32)))
            }
            Action::AdjustPartFan(delta) => {
                let pct = ((state.part_fan * 100.0).round() as i32 + delta).clamp(0, 100);
                state.part_fan = pct as f32 / 100.0;
                let s = (pct as f32 * 2.55).round() as u8;
                toast(&format!("part fan {pct}%"));
                Some(PrinterCmd::Gcode(format!("M106 S{s}")))
            }
            Action::AdjustCaseFan(delta) => {
                let pct = ((state.case_fan * 100.0).round() as i32 + delta).clamp(0, 100);
                state.case_fan = pct as f32 / 100.0;
                toast(&format!("exhaust {pct}%"));
                Some(PrinterCmd::Gcode(format!(
                    "SET_FAN_SPEED FAN=case_fan SPEED={:.2}",
                    state.case_fan
                )))
            }
            Action::SetAuxFan(pct) => {
                state.aux_fan = pct as f32 / 100.0;
                toast(&format!("aux fan {pct}%"));
                Some(PrinterCmd::Gcode(format!(
                    "SET_FAN_SPEED FAN=aux_fan SPEED={:.2}",
                    state.aux_fan
                )))
            }
            Action::Preset(noz, bed) => {
                state.nozzle_target = noz as f32;
                state.bed_target = bed as f32;
                toast(&format!("preheat {noz}° / {bed}°"));
                Some(PrinterCmd::Gcode(format!("M140 S{bed}\nM104 S{noz}")))
            }
            Action::Cooldown => {
                state.nozzle_target = 0.0;
                state.bed_target = 0.0;
                toast("heaters off");
                Some(PrinterCmd::Gcode("TURN_OFF_HEATERS".into()))
            }
            Action::LoadLane(idx) => {
                let map = state.lanes[(idx - 1) as usize].map.clone();
                toast(&format!("loading c{idx} ({})", map.to_ascii_lowercase()));
                Some(PrinterCmd::Gcode(map))
            }
            Action::UnloadFilament => {
                toast("unloading filament");
                Some(PrinterCmd::Gcode("UNLOAD_FILAMENT".into()))
            }
            Action::RunGcode(gc, msg) => {
                toast(&msg);
                if gc == "__ESTOP__" {
                    return Some(PrinterCmd::EmergencyStop);
                }
                if gc == "__CANCEL__" {
                    state.cancel_pending = true;
                    return Some(PrinterCmd::Cancel);
                }
                if let Some(file) = gc.strip_prefix("__START__:") {
                    self.screen = Screen::Home;
                    return Some(PrinterCmd::StartPrint(file.to_string()));
                }
                if gc == "__GRUMPY__" {
                    return Some(PrinterCmd::SwitchToGrumpyscreen);
                }
                if gc == "__REBOOT__" {
                    return Some(PrinterCmd::RebootHost);
                }
                Some(PrinterCmd::Gcode(gc))
            }
            Action::SetJogStep(step) => {
                self.jog_step = step;
                None
            }
            Action::Jog(axis, dir) => {
                let d = dir * self.jog_step;
                let feed = if axis == "Z" { 600 } else { 6000 };
                toast(&format!("{} {:+.1}mm", axis.to_ascii_lowercase(), d));
                Some(PrinterCmd::Gcode(format!("G91\nG0 {axis}{d:.2} F{feed}\nG90")))
            }
            Action::ZOffset(delta) => {
                state.z_offset += delta;
                toast(&format!("z offset {:+.3}", state.z_offset));
                Some(PrinterCmd::Gcode(format!(
                    "SET_GCODE_OFFSET Z_ADJUST={delta:+.3} MOVE=1"
                )))
            }
            Action::SelectFile(idx) => {
                self.selected_file = idx;
                None
            }
            Action::ScrollFiles(delta) => {
                let max_scroll = state.files.len().saturating_sub(5);
                if delta < 0 {
                    self.file_scroll = self.file_scroll.saturating_sub((-delta) as usize);
                } else {
                    self.file_scroll = (self.file_scroll + delta as usize).min(max_scroll);
                }
                None
            }
            Action::RefreshFiles => {
                toast("refreshing");
                Some(PrinterCmd::RefreshFiles)
            }
            Action::SetBrightness(pct) => {
                state.brightness = pct;
                toast(&format!("brightness {pct}%"));
                Some(PrinterCmd::SetBrightness(pct))
            }
            Action::RestartKlipper => {
                toast("restarting klipper");
                Some(PrinterCmd::RestartKlipper)
            }
        }
    }

    pub fn render(&mut self, c: &mut Canvas, f: &mut FontAtlas, state: &PrinterState) {
        self.frame = self.frame.wrapping_add(1);

        // Advance mechanical animations smoothly
        if state.phase == PrintPhase::Printing {
            self.spool_angle = (self.spool_angle + 0.045) % std::f32::consts::TAU;
            self.flow_phase = (self.flow_phase + 0.03) % 1.0;
        }
        if state.part_fan > 0.01 {
            self.part_fan_angle =
                (self.part_fan_angle + 0.04 + state.part_fan * 0.22) % std::f32::consts::TAU;
        }
        if state.case_fan > 0.01 {
            self.case_fan_angle =
                (self.case_fan_angle + 0.04 + state.case_fan * 0.22) % std::f32::consts::TAU;
        }

        self.hitboxes.clear();
        c.clear(BG);

        self.draw_top_bar(c, f, state);

        match self.screen {
            Screen::Home => self.draw_home(c, f, state),
            Screen::Temp => self.draw_temp(c, f, state),
            Screen::Canvas => self.draw_canvas(c, f, state),
            Screen::Move => self.draw_move(c, f, state),
            Screen::Files => self.draw_files(c, f, state),
            Screen::Sys => self.draw_sys(c, f, state),
        }

        self.draw_nav_bar(c, f);

        if let Some((msg, expire)) = &state.toast {
            if self.frame < *expire {
                let r = Rect::new(176, TOP_BAR_H + 6, 180, 22);
                c.pill(r, Some(INK), None);
                c.text_centered(f, FontId::Medium, 11, r.x + r.w / 2, r.y + 15, BG, 0.0, msg);
            }
        }

        if let Some(modal) = self.modal.clone() {
            self.draw_modal(c, f, &modal);
        } else if self.show_tune {
            self.draw_tune_overlay(c, f, state);
        }
    }

    fn is_pressed(&self, r: Rect) -> bool {
        self.pressed_pos.map(|(x, y)| r.contains(x, y)).unwrap_or(false)
    }

    /// Minimalist TE floating pill button (quiet hairline or inverted solid fill).
    fn key(
        &mut self,
        c: &mut Canvas,
        f: &mut FontAtlas,
        r: Rect,
        label: &str,
        accent: u32,
        solid: bool,
        action: Action,
    ) {
        let pressed = self.is_pressed(r);
        let (fill, border, fg) = if pressed {
            (Some(INK), None, BG)
        } else if solid {
            (Some(accent), None, BG)
        } else {
            (Some(PILL_BG), Some(HAIRLINE_HI), accent)
        };
        c.pill(r, fill, border);
        let px = if r.h >= 34 { 12 } else { 11 };
        c.text_centered(
            f,
            FontId::Medium,
            px,
            r.x + r.w / 2,
            r.y + r.h / 2 + (px as i32 / 3),
            fg,
            0.0,
            label,
        );
        self.hitboxes.push(HitBox { rect: r, action });
    }

    fn draw_top_bar(&mut self, c: &mut Canvas, f: &mut FontAtlas, state: &PrinterState) {
        // Pure black top bar — ultra-minimal, just quiet status + light + stop
        c.text(f, FontId::Medium, 12, 12, 16, INK, -0.2, "cc2");

        let (phase_txt, phase_col) = if !state.connected {
            ("connecting", AMBER)
        } else {
            match state.phase {
                PrintPhase::Connecting => ("connecting", AMBER),
                PrintPhase::Starting => ("starting", AMBER),
                PrintPhase::Preparing => ("preparing", AMBER),
                PrintPhase::Printing => ("printing", ORANGE),
                PrintPhase::Paused => ("paused", AMBER),
                PrintPhase::Complete => ("done", GREEN),
                PrintPhase::Cancelled => ("cancelled", INK_DIM),
                PrintPhase::Busy => ("busy", BLUE),
                PrintPhase::Preheating => ("heating", ORANGE),
                PrintPhase::Error => (
                    if state.klippy_state == "shutdown" { "shutdown" } else { "error" },
                    RED,
                ),
                PrintPhase::Standby => ("ready", GREEN),
            }
        };
        let pulse = state.phase == PrintPhase::Printing && (self.frame / 16) % 2 == 1;
        c.fill_circle(48.0, 12.0, 3.0, if pulse { ORANGE_DIM } else { phase_col });
        c.text(f, FontId::Regular, 11, 56, 16, phase_col, 0.0, phase_txt);

        // Active spool indicator (quiet floating pill)
        if let Some(idx) = state.active_lane {
            let l = &state.lanes[(idx - 1) as usize];
            let lr = Rect::new(310, 4, 86, 17);
            let dot_col = if l.color < 0x242428 { 0x5A5A64 } else { l.color };
            c.fill_circle((lr.x + 8) as f32, 12.5, 3.5, dot_col);
            let mat = if l.material.is_empty() {
                format!("c{}", l.index)
            } else {
                format!("c{} {}", l.index, l.material.to_ascii_lowercase())
            };
            c.text(f, FontId::Regular, 11, lr.x + 17, 16, INK_DIM, 0.0, &mat);
            self.hitboxes.push(HitBox {
                rect: lr,
                action: Action::Nav(Screen::Canvas),
            });
        }

        // Light toggle (clean text + dot, no loud yellow box)
        let led_r = Rect::new(404, 3, 56, 18);
        c.fill_circle(
            (led_r.x + 10) as f32,
            12.0,
            3.0,
            if state.case_led { AMBER } else { INK_MUTE },
        );
        c.text(
            f,
            FontId::Regular,
            11,
            led_r.x + 18,
            16,
            if state.case_led { INK } else { INK_DIM },
            0.0,
            "light",
        );
        self.hitboxes.push(HitBox {
            rect: led_r,
            action: Action::ToggleLed,
        });

        // Quiet red stop button
        let estop_r = Rect::new(468, 3, 52, 18);
        let estop_pressed = self.is_pressed(estop_r);
        c.pill(
            estop_r,
            if estop_pressed { Some(RED) } else { None },
            Some(RED),
        );
        c.text_centered(
            f,
            FontId::Medium,
            10,
            estop_r.x + estop_r.w / 2,
            15,
            if estop_pressed { BG } else { RED },
            0.0,
            "stop",
        );
        self.hitboxes.push(HitBox {
            rect: estop_r,
            action: Action::PromptEstop,
        });

        c.hline(12, TOP_BAR_H - 1, WIDTH as i32 - 24, HAIRLINE);
    }

    fn draw_nav_bar(&mut self, c: &mut Canvas, f: &mut FontAtlas) {
        let y = HEIGHT as i32 - NAV_BAR_H;
        c.hline(12, y, WIDTH as i32 - 24, HAIRLINE);

        let tab_w = WIDTH as i32 / 6;
        for (i, scr) in Screen::ALL.iter().enumerate() {
            let x = i as i32 * tab_w;
            let w = if i == 5 { WIDTH as i32 - x } else { tab_w };
            let r = Rect::new(x, y, w, NAV_BAR_H);
            let active = self.screen == *scr;
            let pressed = self.is_pressed(r);

            let fg = if active || pressed { INK } else { INK_DIM };
            c.text_centered(
                f,
                if active { FontId::Medium } else { FontId::Regular },
                12,
                x + w / 2,
                y + 19,
                fg,
                0.0,
                scr.label(),
            );
            if active {
                c.fill_circle((x + w / 2) as f32, (y + 27) as f32, 2.2, ORANGE);
            }
            self.hitboxes.push(HitBox {
                rect: r,
                action: Action::Nav(*scr),
            });
        }
    }

    fn draw_home(&mut self, c: &mut Canvas, f: &mut FontAtlas, state: &PrinterState) {
        if matches!(
            state.phase,
            PrintPhase::Error | PrintPhase::Starting | PrintPhase::Connecting
        ) {
            self.draw_home_recovery(c, f, state);
        } else if matches!(
            state.phase,
            PrintPhase::Preparing | PrintPhase::Printing | PrintPhase::Paused
        ) {
            self.draw_home_printing(c, f, state);
        } else {
            self.draw_home_idle(c, f, state);
        }

        // Subtle vertical divider between instrument view and 4-channel telemetry
        c.vline(366, CONTENT_Y + 12, CONTENT_H - 24, HAIRLINE);

        // Right 4 OP-1 floating parameter channels (NO card boxes!)
        let rx = 382;
        let rw = 138;
        let y0 = CONTENT_Y + 18;
        let step = 54;

        self.draw_op_channel(
            c,
            f,
            Rect::new(rx, y0, rw, 46),
            "nozzle",
            ORANGE,
            ORANGE_DIM,
            &format!("{:.0}°", state.nozzle_temp),
            &format!("{:.0}°", state.nozzle_target),
            (state.nozzle_temp / 280.0).clamp(0.0, 1.0),
            Action::Nav(Screen::Temp),
        );
        self.draw_op_channel(
            c,
            f,
            Rect::new(rx, y0 + step, rw, 46),
            "bed",
            BLUE,
            BLUE_DIM,
            &format!("{:.0}°", state.bed_temp),
            &format!("{:.0}°", state.bed_target),
            (state.bed_temp / 100.0).clamp(0.0, 1.0),
            Action::Nav(Screen::Temp),
        );

        let (chm_col, chm_dim) = if state.chamber_temp >= 40.0 {
            (RED, ORANGE_DIM)
        } else if state.chamber_temp >= 37.0 {
            (AMBER, ORANGE_DIM)
        } else {
            (GREEN, GREEN_DIM)
        };
        self.draw_op_channel(
            c,
            f,
            Rect::new(rx, y0 + 2 * step, rw, 46),
            "chamber",
            chm_col,
            chm_dim,
            &format!("{:.1}°", state.chamber_temp),
            "40°",
            ((state.chamber_temp - 15.0) / 30.0).clamp(0.0, 1.0),
            Action::Nav(Screen::Temp),
        );
        self.draw_op_channel(
            c,
            f,
            Rect::new(rx, y0 + 3 * step, rw, 46),
            "fan",
            WHITE,
            WHITE_DIM,
            &format!("{}%", (state.part_fan * 100.0).round() as i32),
            &format!("ex {}", (state.case_fan * 100.0).round() as i32),
            state.part_fan,
            Action::Nav(Screen::Temp),
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_op_channel(
        &mut self,
        c: &mut Canvas,
        f: &mut FontAtlas,
        r: Rect,
        label: &str,
        accent: u32,
        dim: u32,
        val: &str,
        target: &str,
        frac: f32,
        action: Action,
    ) {
        if self.is_pressed(r) {
            c.pill(r, Some(PRESSED_BG), None);
        }
        c.fill_circle((r.x + 3) as f32, (r.y + 7) as f32, 3.0, accent);
        c.text(f, FontId::Regular, 11, r.x + 12, r.y + 11, INK_DIM, 0.0, label);
        c.text_right(f, FontId::Regular, 11, r.x + r.w, r.y + 11, INK_MUTE, 0.0, target);
        c.text(f, FontId::Light, 23, r.x + 10, r.y + 35, INK, -0.5, val);
        c.thin_bar_h(r.x, r.y + 42, r.w, 2, frac, accent, dim);

        self.hitboxes.push(HitBox { rect: r, action });
    }

    fn draw_home_printing(&mut self, c: &mut Canvas, f: &mut FontAtlas, state: &PrinterState) {
        // Quiet lowercase filename at top-left
        let name = if state.filename.is_empty() {
            "active print"
        } else {
            &state.filename
        };
        c.text(
            f,
            FontId::Regular,
            11,
            14,
            CONTENT_Y + 18,
            INK_DIM,
            0.0,
            &truncate(name, 42),
        );

        // === OP-1 MECHANICAL PRINT DECK ANIMATION ===
        // Left: Rotating filament spool
        let scx = 68.0f32;
        let scy = (CONTENT_Y + 86) as f32;
        let spool_col = state
            .active_lane
            .map(|i| state.lanes[(i - 1) as usize].color)
            .unwrap_or(ORANGE);
        c.draw_spool(scx, scy, 40.0, self.spool_angle, spool_col, ORANGE, true, true);

        // Curved PTFE filament path from spool -> gliding toolhead
        let head_osc = if state.phase == PrintPhase::Printing {
            ((self.frame as f32) * 0.055).sin() * 28.0
        } else {
            0.0
        };
        let hx = 198.0 + head_osc;
        let hy = (CONTENT_Y + 72) as f32;
        c.cubic_bezier_aa(
            (scx + 34.0, scy - 22.0),
            (scx + 68.0, scy - 54.0),
            (hx - 24.0, hy - 34.0),
            (hx, hy - 14.0),
            28,
            HAIRLINE_HI,
            None,
        );
        // Animated orange filament pulse flowing down tube
        if state.phase == PrintPhase::Printing {
            c.cubic_bezier_aa(
                (scx + 34.0, scy - 22.0),
                (scx + 68.0, scy - 54.0),
                (hx - 24.0, hy - 34.0),
                (hx, hy - 14.0),
                28,
                ORANGE,
                Some(self.flow_phase),
            );
        }

        // Minimalist CoreXY gantry rail + gliding toolhead + glowing nozzle + build plate
        let bed_x0 = 148;
        let bed_w = 100;
        let rail_y = (hy - 4.0) as i32;
        c.hline(bed_x0, rail_y, bed_w, HAIRLINE_HI);
        // Toolhead carriage (clean 14x16 geometric silhouette)
        let tx = (hx - 7.0).round() as i32;
        let ty = (hy - 12.0).round() as i32;
        c.fill_rect(Rect::new(tx, ty, 14, 14), BG);
        c.stroke_rect(Rect::new(tx, ty, 14, 14), INK);
        // Nozzle cone + heat glow dot
        c.line_aa(hx - 4.0, hy + 2.0, hx, hy + 9.0, INK);
        c.line_aa(hx + 4.0, hy + 2.0, hx, hy + 9.0, INK);
        c.fill_circle(hx, hy + 10.0, 2.2, ORANGE);

        // Printed object silhouette growing with progress on build plate
        let bed_y = (CONTENT_Y + 114) as i32;
        c.hline(bed_x0, bed_y, bed_w, BLUE);
        let obj_h = ((state.progress.clamp(0.05, 1.0)) * 28.0).round() as i32;
        let obj_r = Rect::new(bed_x0 + 18, bed_y - obj_h, bed_w - 36, obj_h);
        c.stroke_rect(obj_r, HAIRLINE_HI);
        // Subtle horizontal printed layer lines
        let mut ly = bed_y - 3;
        while ly > bed_y - obj_h {
            c.hline(obj_r.x + 2, ly, obj_r.w - 4, ORANGE_DIM);
            ly -= 4;
        }
        // Active top molten layer line
        c.hline(obj_r.x + 1, bed_y - obj_h, obj_r.w - 2, ORANGE);

        // Big clean Swiss Light percentage to the right of the toolhead
        let pct_str = format!("{:.1}%", state.progress * 100.0);
        c.text_right(f, FontId::Light, 32, 352, CONTENT_Y + 76, INK, -1.2, &pct_str);

        let layer_s = if state.total_layer > 0 {
            format!("layer {} / {}", state.current_layer, state.total_layer)
        } else {
            "layer --".into()
        };
        c.text_right(f, FontId::Regular, 11, 352, CONTENT_Y + 98, INK_DIM, 0.0, &layer_s);

        let rem_s = (state.estimated_total_s - state.print_duration_s).max(0.0);
        let eta_s = format!(
            "{}  ·  -{}",
            fmt_duration(state.print_duration_s),
            fmt_duration(rem_s)
        );
        c.text_right(f, FontId::Regular, 11, 352, CONTENT_Y + 115, INK_MUTE, 0.0, &eta_s);

        // Full-width whisper-thin progress bar
        c.thin_bar_h(14, CONTENT_Y + 144, 338, 2, state.progress, ORANGE, HAIRLINE);

        // Status / AFC / Z-offset whisper readout
        let status_line = if state.afc_error && !state.afc_message.is_empty() {
            (format!("canvas: {}", truncate(&state.afc_message, 42)), AMBER)
        } else if state.phase == PrintPhase::Preparing && !state.display_message.is_empty() {
            (truncate(&state.display_message, 48).to_ascii_lowercase(), AMBER)
        } else if state.afc_state != "Idle" && !state.afc_state.is_empty() {
            (format!("canvas: {}", state.afc_state.to_ascii_lowercase()), ORANGE)
        } else {
            (format!("z offset {:+.3} mm", state.z_offset), INK_MUTE)
        };
        c.text(
            f,
            FontId::Regular,
            10,
            14,
            CONTENT_Y + 162,
            status_line.1,
            0.0,
            &status_line.0,
        );

        // Bottom 3 spacious floating tactile controls
        let by = CONTENT_Y + 186;
        let bh = 38;
        let (pause_lbl, pause_col) = if state.phase == PrintPhase::Paused {
            ("resume", GREEN)
        } else if state.pause_pending {
            ("pausing…", AMBER)
        } else if state.phase == PrintPhase::Preparing {
            ("pause after prep", AMBER)
        } else {
            ("pause", INK)
        };
        let cancel_lbl = if state.cancel_pending { "cancelling…" } else { "cancel" };
        self.key(
            c,
            f,
            Rect::new(14, by, 130, bh),
            pause_lbl,
            pause_col,
            false,
            Action::PauseResume,
        );
        self.key(c, f, Rect::new(152, by, 98, bh), cancel_lbl, RED, false, Action::PromptCancel);
        self.key(c, f, Rect::new(258, by, 94, bh), "tune", ORANGE, false, Action::ToggleTune);
    }

    fn draw_home_recovery(&mut self, c: &mut Canvas, f: &mut FontAtlas, state: &PrinterState) {
        let (title, accent) = match state.phase {
            PrintPhase::Connecting => ("connecting to moonraker", AMBER),
            PrintPhase::Starting => ("klipper starting", AMBER),
            _ => (
                if state.klippy_state == "shutdown" {
                    "klipper shutdown"
                } else {
                    "klipper error"
                },
                RED,
            ),
        };

        c.fill_circle(20.0, (CONTENT_Y + 24) as f32, 4.0, accent);
        c.text(f, FontId::Medium, 16, 32, CONTENT_Y + 30, accent, 0.0, title);

        // Wrap state_message cleanly across up to 4 lines
        let msg = if state.klippy_message.is_empty() {
            "printer halted — restart firmware to recover".to_string()
        } else {
            state.klippy_message.to_ascii_lowercase()
        };
        for (i, line) in wrap_text(&msg, 44).into_iter().take(4).enumerate() {
            c.text(
                f,
                FontId::Regular,
                11,
                14,
                CONTENT_Y + 62 + i as i32 * 18,
                INK_DIM,
                0.0,
                &line,
            );
        }

        if !state.filename.is_empty() {
            c.text(
                f,
                FontId::Regular,
                10,
                14,
                CONTENT_Y + 154,
                INK_MUTE,
                0.0,
                &format!("last job: {}", truncate(&state.filename, 36)),
            );
        }

        let by = CONTENT_Y + 186;
        let bh = 38;
        self.key(
            c,
            f,
            Rect::new(14, by, 174, bh),
            "firmware restart",
            GREEN,
            true,
            Action::FirmwareRestart,
        );
        self.key(
            c,
            f,
            Rect::new(196, by, 156, bh),
            "restart klipper",
            BLUE,
            false,
            Action::RestartKlipper,
        );
    }

    fn draw_home_idle(&mut self, c: &mut Canvas, f: &mut FontAtlas, state: &PrinterState) {
        // Minimalist thermal oscilloscope directly on pure black
        c.text(f, FontId::Regular, 11, 14, CONTENT_Y + 18, INK_DIM, 0.0, "thermal");
        let pos_s = format!("x {:.0}  y {:.0}  z {:.1}", state.pos[0], state.pos[1], state.pos[2]);
        c.text_right(f, FontId::Regular, 11, 352, CONTENT_Y + 18, INK_MUTE, 0.0, &pos_s);

        let scope = Rect::new(14, CONTENT_Y + 28, 338, 134);
        c.dotted_grid(scope, 18, DOT_GRID);
        c.hline(scope.x, scope.y + scope.h, scope.w, HAIRLINE);

        for temp in [100.0f32, 200.0] {
            let gy = scope.y + scope.h - ((temp / 280.0) * (scope.h - 10) as f32) as i32 - 4;
            c.hline(scope.x, gy, scope.w, 0x121216);
            c.text(f, FontId::Regular, 9, scope.x + 2, gy - 3, INK_MUTE, 0.0, &format!("{}°", temp as i32));
        }

        let n = state.temp_history.len();
        if n >= 2 {
            let dx = (scope.w - 4) as f32 / (n - 1) as f32;
            let map_y = |t: f32| -> f32 {
                (scope.y + scope.h - 4) as f32 - (t.clamp(0.0, 280.0) / 280.0) * (scope.h - 12) as f32
            };
            for i in 1..n {
                let x0 = (scope.x + 2) as f32 + (i - 1) as f32 * dx;
                let x1 = (scope.x + 2) as f32 + i as f32 * dx;
                let (n0, b0, c0) = state.temp_history[i - 1];
                let (n1, b1, c1) = state.temp_history[i];
                c.line_aa(x0, map_y(c0), x1, map_y(c1), GREEN);
                c.line_aa(x0, map_y(b0), x1, map_y(b1), BLUE);
                c.line_aa(x0, map_y(n0), x1, map_y(n1), ORANGE);
            }
        }

        // Bottom 4 quick-action pills
        let by = CONTENT_Y + 186;
        let bh = 38;
        self.key(c, f, Rect::new(14, by, 78, bh), "petg", ORANGE, false, Action::Preset(242, 75));
        self.key(c, f, Rect::new(100, by, 78, bh), "pla", BLUE, false, Action::Preset(210, 60));
        self.key(
            c,
            f,
            Rect::new(186, by, 78, bh),
            "home",
            GREEN,
            false,
            Action::RunGcode("G28".into(), "homing".into()),
        );
        self.key(c, f, Rect::new(272, by, 80, bh), "cool", INK_DIM, false, Action::Cooldown);
    }

    fn draw_temp(&mut self, c: &mut Canvas, f: &mut FontAtlas, state: &PrinterState) {
        // OP-1 Field 4-Encoder Rotary Instrument (pure black, no card boxes!)
        let col_w = 128;
        let x0 = 10;
        let cy = (CONTENT_Y + 74) as f32;

        let cols: [(&str, u32, u32, String, String, f32, Option<f32>, Action, Action); 4] = [
            (
                "nozzle",
                ORANGE,
                ORANGE_DIM,
                format!("{:.0}°", state.nozzle_temp),
                format!("set {:.0}°", state.nozzle_target),
                (state.nozzle_temp / 280.0).clamp(0.0, 1.0),
                None,
                Action::AdjustNozzle(-10),
                Action::AdjustNozzle(10),
            ),
            (
                "bed",
                BLUE,
                BLUE_DIM,
                format!("{:.0}°", state.bed_temp),
                format!("set {:.0}°", state.bed_target),
                (state.bed_temp / 100.0).clamp(0.0, 1.0),
                None,
                Action::AdjustBed(-5),
                Action::AdjustBed(5),
            ),
            (
                "part fan",
                WHITE,
                WHITE_DIM,
                format!("{}%", (state.part_fan * 100.0).round() as i32),
                "cooling".into(),
                state.part_fan,
                Some(self.part_fan_angle),
                Action::AdjustPartFan(-20),
                Action::AdjustPartFan(20),
            ),
            (
                "exhaust",
                GREEN,
                GREEN_DIM,
                format!("{}%", (state.case_fan * 100.0).round() as i32),
                format!("chm {:.0}°", state.chamber_temp),
                state.case_fan,
                Some(self.case_fan_angle),
                Action::AdjustCaseFan(-25),
                Action::AdjustCaseFan(25),
            ),
        ];

        for (i, (label, accent, dim, val, sub, frac, fan_angle, act_m, act_p)) in
            cols.into_iter().enumerate()
        {
            let x = x0 + i as i32 * col_w;
            let cx = (x + col_w / 2) as f32;
            if i > 0 {
                c.vline(x, CONTENT_Y + 14, 164, HAIRLINE);
            }

            c.text_centered(f, FontId::Regular, 11, cx as i32, CONTENT_Y + 20, accent, 0.0, label);
            c.draw_dial(cx, cy, 34.0, frac, accent, dim);

            if let Some(ang) = fan_angle {
                c.draw_fan_rotor(cx, cy, 16.0, ang, if frac > 0.01 { accent } else { INK_MUTE });
            } else {
                c.text_centered(f, FontId::Light, 20, cx as i32, cy as i32 + 7, INK, -0.5, &val);
            }

            let readout = if fan_angle.is_some() { &val } else { &sub };
            c.text_centered(f, FontId::Regular, 11, cx as i32, CONTENT_Y + 128, INK_DIM, 0.0, readout);

            let by = CONTENT_Y + 142;
            self.key(c, f, Rect::new(x + 12, by, 48, 32), "−", accent, false, act_m);
            self.key(c, f, Rect::new(x + 68, by, 48, 32), "+", accent, false, act_p);
        }

        c.hline(14, CONTENT_Y + 186, WIDTH as i32 - 28, HAIRLINE);

        let py = CONTENT_Y + 196;
        let ph = 34;
        let aux_pct = (state.aux_fan * 100.0).round() as i32;
        self.key(c, f, Rect::new(14, py, 74, ph), "all off", RED, false, Action::Cooldown);
        self.key(c, f, Rect::new(94, py, 94, ph), "pla 210/60", BLUE, false, Action::Preset(210, 60));
        self.key(c, f, Rect::new(194, py, 102, ph), "petg 242/75", ORANGE, false, Action::Preset(242, 75));
        self.key(c, f, Rect::new(302, py, 68, ph), "aux 0", if aux_pct == 0 { WHITE } else { INK_DIM }, aux_pct == 0, Action::SetAuxFan(0));
        self.key(c, f, Rect::new(376, py, 68, ph), "aux 50", if aux_pct == 50 { WHITE } else { INK_DIM }, aux_pct == 50, Action::SetAuxFan(50));
        self.key(c, f, Rect::new(450, py, 68, ph), "aux 100", if aux_pct >= 95 { WHITE } else { INK_DIM }, aux_pct >= 95, Action::SetAuxFan(100));
    }

    fn draw_canvas(&mut self, c: &mut Canvas, f: &mut FontAtlas, state: &PrinterState) {
        // OP-1 4-Track Tape Deck -> 4-Spool Filament Deck converging into 4-way hub!
        let col_w = 128;
        let x0 = 10;
        let spool_y = (CONTENT_Y + 60) as f32;
        let hub_x = (WIDTH / 2) as f32;
        let hub_y = (CONTENT_Y + 174) as f32;

        // Draw converging 4-way PTFE guide tubes below the spool labels (unobstructed!)
        for (i, lane) in state.lanes.iter().enumerate() {
            let cx = (x0 + i as i32 * col_w + col_w / 2) as f32;
            let start = (cx, (CONTENT_Y + 126) as f32);
            let target_x = hub_x + (i as f32 - 1.5) * 9.0;
            let end = (target_x, hub_y - 8.0);
            let tube_col = if lane.tool_loaded {
                ORANGE
            } else if lane.prep {
                HAIRLINE_HI
            } else {
                HAIRLINE
            };
            c.cubic_bezier_aa(
                start,
                (cx, (CONTENT_Y + 150) as f32),
                (target_x, hub_y - 26.0),
                end,
                24,
                tube_col,
                None,
            );
            if lane.tool_loaded && state.phase == PrintPhase::Printing {
                c.cubic_bezier_aa(
                    start,
                    (cx, (CONTENT_Y + 150) as f32),
                    (target_x, hub_y - 26.0),
                    end,
                    24,
                    INK,
                    Some(self.flow_phase),
                );
            }
        }

        // Central 4-way hub pill
        let hub_r = Rect::new(hub_x as i32 - 28, hub_y as i32 - 8, 56, 16);
        c.pill(hub_r, Some(BG), Some(HAIRLINE_HI));
        c.text_centered(f, FontId::Regular, 10, hub_x as i32, hub_y as i32 + 3, INK_DIM, 0.0, "4-way");

        // 4 Spools (tap any spool to load!)
        for (i, lane) in state.lanes.iter().enumerate() {
            let x = x0 + i as i32 * col_w;
            let cx = (x + col_w / 2) as f32;
            let ang = if lane.tool_loaded {
                self.spool_angle
            } else {
                0.35 + i as f32 * 0.7
            };
            let rim = if lane.tool_loaded {
                ORANGE
            } else if lane.prep {
                HAIRLINE_HI
            } else {
                HAIRLINE
            };

            // Lane index + tool map
            c.text(
                f,
                FontId::Medium,
                12,
                x + 16,
                CONTENT_Y + 20,
                if lane.tool_loaded { ORANGE } else { INK },
                0.0,
                &format!("c{}", lane.index),
            );
            c.text_right(
                f,
                FontId::Regular,
                11,
                x + col_w - 16,
                CONTENT_Y + 20,
                INK_MUTE,
                0.0,
                &lane.map.to_ascii_lowercase(),
            );

            c.draw_spool(cx, spool_y, 32.0, ang, lane.color, rim, lane.tool_loaded, lane.prep);

            let mat = if !lane.prep {
                "empty".into()
            } else if lane.material.is_empty() {
                "loaded".into()
            } else {
                lane.material.to_ascii_lowercase()
            };
            c.text_centered(
                f,
                if lane.tool_loaded { FontId::Medium } else { FontId::Regular },
                11,
                cx as i32,
                CONTENT_Y + 106,
                if lane.tool_loaded { INK } else { INK_DIM },
                0.0,
                &mat,
            );
            c.text_centered(
                f,
                FontId::Regular,
                10,
                cx as i32,
                CONTENT_Y + 119,
                INK_MUTE,
                0.0,
                &format!("{:.0}m", lane.odometer_m),
            );

            // Make entire spool column tappable to load
            self.hitboxes.push(HitBox {
                rect: Rect::new(x + 6, CONTENT_Y + 8, col_w - 12, 130),
                action: Action::LoadLane(lane.index),
            });
        }

        // Bottom clean actions (extrude/retract + AFC)
        let py = CONTENT_Y + 196;
        let ph = 34;
        self.key(c, f, Rect::new(14, py, 94, ph), "retract", INK_DIM, false, Action::Extrude(false));
        self.key(c, f, Rect::new(114, py, 94, ph), "extrude", ORANGE, false, Action::Extrude(true));
        self.key(c, f, Rect::new(214, py, 96, ph), "unload", AMBER, false, Action::UnloadFilament);
        self.key(
            c,
            f,
            Rect::new(316, py, 94, ph),
            "cut",
            INK,
            false,
            Action::RunGcode("CUT_FILAMENT".into(), "cutting".into()),
        );
        self.key(
            c,
            f,
            Rect::new(416, py, 102, ph),
            "clean noz",
            BLUE,
            false,
            Action::RunGcode("CLEAN_NOZZLE".into(), "cleaning".into()),
        );
    }

    fn draw_move(&mut self, c: &mut Canvas, f: &mut FontAtlas, state: &PrinterState) {
        // Left: XY Jog pad + live mini bed coordinate dot
        c.text(f, FontId::Regular, 11, 14, CONTENT_Y + 18, ORANGE, 0.0, "xy gantry");
        c.text_right(
            f,
            FontId::Regular,
            11,
            216,
            CONTENT_Y + 18,
            INK_DIM,
            0.0,
            &format!("{:.0}, {:.0}", state.pos[0], state.pos[1]),
        );

        let cx = 86;
        let cy = CONTENT_Y + 86;
        self.key(c, f, Rect::new(cx, cy - 48, 58, 42), "y+", INK, false, Action::Jog("Y", 1.0));
        self.key(c, f, Rect::new(cx - 64, cy, 58, 42), "x−", INK, false, Action::Jog("X", -1.0));
        self.key(
            c,
            f,
            Rect::new(cx, cy, 58, 42),
            "home",
            ORANGE,
            false,
            Action::RunGcode("G28".into(), "homing".into()),
        );
        self.key(c, f, Rect::new(cx + 64, cy, 58, 42), "x+", INK, false, Action::Jog("X", 1.0));
        self.key(c, f, Rect::new(cx, cy + 48, 58, 42), "y−", INK, false, Action::Jog("Y", -1.0));

        // Step selector
        let steps = [0.1f32, 1.0, 10.0, 50.0];
        let sy = CONTENT_Y + 196;
        for (i, st) in steps.iter().enumerate() {
            let sr = Rect::new(14 + i as i32 * 52, sy, 46, 32);
            let active = (self.jog_step - *st).abs() < 0.01;
            let lbl = if *st < 1.0 { "0.1" } else { match *st as i32 { 1 => "1", 10 => "10", _ => "50" } };
            self.key(c, f, sr, lbl, if active { ORANGE } else { INK_DIM }, active, Action::SetJogStep(*st));
        }

        c.vline(228, CONTENT_Y + 12, CONTENT_H - 24, HAIRLINE);

        // Middle: Z axis & live Z-offset
        c.text(f, FontId::Regular, 11, 242, CONTENT_Y + 18, BLUE, 0.0, "z axis");
        c.text_right(f, FontId::Regular, 11, 368, CONTENT_Y + 18, INK_DIM, 0.0, &format!("{:.1} mm", state.pos[2]));

        self.key(c, f, Rect::new(242, CONTENT_Y + 34, 126, 38), "bed down (z+)", BLUE, false, Action::Jog("Z", 1.0));
        self.key(c, f, Rect::new(242, CONTENT_Y + 80, 126, 38), "bed up (z−)", BLUE, false, Action::Jog("Z", -1.0));

        c.text(f, FontId::Regular, 10, 242, CONTENT_Y + 144, INK_MUTE, 0.0, "z offset");
        c.text(f, FontId::Light, 20, 242, CONTENT_Y + 172, INK, -0.4, &format!("{:+.3} mm", state.z_offset));
        self.key(c, f, Rect::new(242, CONTENT_Y + 190, 60, 38), "−0.02", BLUE, false, Action::ZOffset(-0.02));
        self.key(c, f, Rect::new(308, CONTENT_Y + 190, 60, 38), "+0.02", BLUE, false, Action::ZOffset(0.02));

        c.vline(380, CONTENT_Y + 12, CONTENT_H - 24, HAIRLINE);

        // Right: Full COSMOS Macros
        c.text(f, FontId::Regular, 11, 394, CONTENT_Y + 18, GREEN, 0.0, "macros");
        let macros: [(&str, Action, u32); 6] = [
            ("check cal", Action::RunGcode("CHECK_CALIBRATION".into(), "checking cal".into()), GREEN),
            ("tram bed", Action::RunGcode("MANUAL_LEVELING".into(), "tram bed".into()), INK),
            ("move tray", Action::RunGcode("MOVE_TO_TRAY".into(), "move to tray".into()), INK),
            ("z calibrate", Action::RunGcode("CALIBRATE_Z_OFFSET".into(), "z calibrate".into()), BLUE),
            (
                if state.exhaust_open { "exhaust close" } else { "exhaust open" },
                Action::ToggleExhaust,
                BLUE,
            ),
            ("motors off", Action::RunGcode("M84".into(), "motors off".into()), AMBER),
        ];
        for (i, (lbl, act, col)) in macros.into_iter().enumerate() {
            self.key(
                c,
                f,
                Rect::new(394, CONTENT_Y + 28 + i as i32 * 33, 124, 28),
                lbl,
                col,
                false,
                act,
            );
        }
    }

    fn draw_files(&mut self, c: &mut Canvas, f: &mut FontAtlas, state: &PrinterState) {
        c.text(f, FontId::Regular, 11, 14, CONTENT_Y + 18, ORANGE, 0.0, "local files");
        c.text_right(
            f,
            FontId::Regular,
            10,
            408,
            CONTENT_Y + 18,
            INK_MUTE,
            0.0,
            &format!("{} gcodes", state.files.len()),
        );

        if state.files.is_empty() {
            c.text_centered(f, FontId::Regular, 12, 210, CONTENT_Y + 120, INK_DIM, 0.0, "no local gcode files");
        } else {
            for row in 0..5 {
                let idx = self.file_scroll + row;
                if idx >= state.files.len() {
                    break;
                }
                let file = &state.files[idx];
                let rr = Rect::new(14, CONTENT_Y + 30 + row as i32 * 40, 394, 34);
                let sel = idx == self.selected_file;
                if sel {
                    c.pill(rr, Some(PILL_BG), Some(ORANGE));
                } else {
                    c.hline(rr.x, rr.y + rr.h, rr.w, HAIRLINE);
                }
                c.text(
                    f,
                    if sel { FontId::Medium } else { FontId::Regular },
                    12,
                    rr.x + 10,
                    rr.y + 21,
                    if sel { INK } else { INK_DIM },
                    0.0,
                    &truncate(&file.path, 40),
                );
                let sz = if file.size_bytes >= 1_000_000 {
                    format!("{:.1}m", file.size_bytes as f64 / 1_000_000.0)
                } else {
                    format!("{}k", file.size_bytes / 1024)
                };
                c.text_right(f, FontId::Regular, 10, rr.x + rr.w - 10, rr.y + 21, INK_MUTE, 0.0, &sz);
                self.hitboxes.push(HitBox {
                    rect: rr,
                    action: Action::SelectFile(idx),
                });
            }
        }

        let rx = 422;
        let rw = 96;
        self.key(c, f, Rect::new(rx, CONTENT_Y + 30, rw, 38), "up", INK, false, Action::ScrollFiles(-1));
        self.key(c, f, Rect::new(rx, CONTENT_Y + 76, rw, 38), "down", INK, false, Action::ScrollFiles(1));
        self.key(c, f, Rect::new(rx, CONTENT_Y + 122, rw, 38), "refresh", BLUE, false, Action::RefreshFiles);

        if let Some(sel) = state.files.get(self.selected_file) {
            self.key(
                c,
                f,
                Rect::new(rx, CONTENT_Y + 170, rw, 56),
                "print",
                ORANGE,
                true,
                Action::PromptPrint(sel.path.clone()),
            );
        }
    }

    fn draw_sys(&mut self, c: &mut Canvas, f: &mut FontAtlas, state: &PrinterState) {
        c.text(f, FontId::Regular, 11, 14, CONTENT_Y + 18, ORANGE, 0.0, "system");
        let rows = [
            ("firmware", "cosmos 26.11.0"),
            ("backend", "127.0.0.1:80 (local)"),
            ("klipper", &state.klippy_state.to_ascii_lowercase()),
            ("network", &state.local_ip.to_ascii_lowercase()),
            ("display", "532x300 fb0"),
        ];
        for (i, (k, v)) in rows.into_iter().enumerate() {
            let ry = CONTENT_Y + 48 + i as i32 * 34;
            c.text(f, FontId::Regular, 11, 14, ry, INK_DIM, 0.0, k);
            c.text_right(f, FontId::Medium, 11, 250, ry, INK, 0.0, v);
            c.hline(14, ry + 11, 236, HAIRLINE);
        }

        c.vline(268, CONTENT_Y + 12, CONTENT_H - 24, HAIRLINE);

        c.text(f, FontId::Regular, 11, 284, CONTENT_Y + 18, INK_DIM, 0.0, "brightness");
        let levels = [20u8, 40, 60, 80, 100];
        for (i, lvl) in levels.iter().enumerate() {
            let br = Rect::new(284 + i as i32 * 47, CONTENT_Y + 32, 42, 34);
            let active = state.brightness == *lvl;
            self.key(
                c,
                f,
                br,
                &format!("{lvl}"),
                if active { ORANGE } else { INK_DIM },
                active,
                Action::SetBrightness(*lvl),
            );
        }

        self.key(
            c,
            f,
            Rect::new(284, CONTENT_Y + 78, 232, 32),
            "firmware restart",
            GREEN,
            false,
            Action::FirmwareRestart,
        );
        self.key(
            c,
            f,
            Rect::new(284, CONTENT_Y + 116, 232, 32),
            "restart klipper",
            BLUE,
            false,
            Action::RestartKlipper,
        );
        self.key(
            c,
            f,
            Rect::new(284, CONTENT_Y + 154, 232, 32),
            "switch to grumpyscreen",
            AMBER,
            false,
            Action::PromptGrumpyscreen,
        );
        self.key(
            c,
            f,
            Rect::new(284, CONTENT_Y + 192, 232, 32),
            "reboot printer",
            RED,
            false,
            Action::PromptReboot,
        );
    }

    fn draw_tune_overlay(&mut self, c: &mut Canvas, f: &mut FontAtlas, state: &PrinterState) {
        self.hitboxes.clear();
        c.fill_rect_alpha(Rect::new(0, 0, WIDTH as i32, HEIGHT as i32), 0x000000, 225);
        let box_r = Rect::new(26, 30, 480, 240);
        c.pill(box_r, Some(BG), Some(HAIRLINE_HI));

        c.text(f, FontId::Medium, 13, box_r.x + 16, box_r.y + 24, ORANGE, 0.0, "live print tune");
        self.key(c, f, Rect::new(box_r.x + box_r.w - 76, box_r.y + 8, 64, 24), "done", INK, false, Action::ToggleTune);
        c.hline(box_r.x + 12, box_r.y + 38, box_r.w - 24, HAIRLINE);

        // Left: Speed, Flow, Z-offset
        let lx = box_r.x + 16;
        // Speed
        c.text(f, FontId::Regular, 11, lx, box_r.y + 62, INK_DIM, 0.0, "speed");
        c.text(
            f,
            FontId::Light,
            20,
            lx + 62,
            box_r.y + 66,
            INK,
            -0.3,
            &format!("{}%", (state.speed_factor * 100.0).round() as i32),
        );
        self.key(c, f, Rect::new(lx + 124, box_r.y + 46, 42, 28), "−10", INK, false, Action::AdjustSpeed(-10));
        self.key(c, f, Rect::new(lx + 172, box_r.y + 46, 42, 28), "+10", INK, false, Action::AdjustSpeed(10));

        // Flow
        c.text(f, FontId::Regular, 11, lx, box_r.y + 104, INK_DIM, 0.0, "flow");
        c.text(
            f,
            FontId::Light,
            20,
            lx + 62,
            box_r.y + 108,
            INK,
            -0.3,
            &format!("{}%", (state.flow_factor * 100.0).round() as i32),
        );
        self.key(c, f, Rect::new(lx + 124, box_r.y + 88, 42, 28), "−5", INK, false, Action::AdjustFlow(-5));
        self.key(c, f, Rect::new(lx + 172, box_r.y + 88, 42, 28), "+5", INK, false, Action::AdjustFlow(5));

        // Z-offset
        c.text(f, FontId::Regular, 11, lx, box_r.y + 146, BLUE, 0.0, "z offset");
        c.text(
            f,
            FontId::Light,
            18,
            lx + 62,
            box_r.y + 149,
            INK,
            -0.3,
            &format!("{:+.3}", state.z_offset),
        );
        self.key(c, f, Rect::new(lx + 124, box_r.y + 130, 42, 28), "−.02", BLUE, false, Action::ZOffset(-0.02));
        self.key(c, f, Rect::new(lx + 172, box_r.y + 130, 42, 28), "+.02", BLUE, false, Action::ZOffset(0.02));

        // Save Z-offset
        self.key(
            c,
            f,
            Rect::new(lx, box_r.y + 178, 214, 34),
            "save z offset",
            BLUE,
            false,
            Action::RunGcode("Z_OFFSET_APPLY_PROBE".into(), "z offset applied".into()),
        );

        // Right: Exclude Object list
        let rx = box_r.x + 248;
        c.vline(rx - 10, box_r.y + 46, box_r.h - 58, HAIRLINE);
        c.text(f, FontId::Regular, 11, rx, box_r.y + 58, AMBER, 0.0, "exclude object");

        if state.exclude_objects.is_empty() {
            c.text(f, FontId::Regular, 11, rx, box_r.y + 94, INK_MUTE, 0.0, "no objects defined");
        } else {
            for (i, obj) in state.exclude_objects.iter().take(4).enumerate() {
                let already = state.excluded_objects.contains(obj);
                let or = Rect::new(rx, box_r.y + 70 + i as i32 * 36, 216, 30);
                if already {
                    c.pill(or, Some(BG), Some(HAIRLINE));
                    c.text(f, FontId::Regular, 11, or.x + 10, or.y + 19, INK_MUTE, 0.0, &format!("skipped · {}", truncate(obj, 18)));
                } else {
                    self.key(
                        c,
                        f,
                        or,
                        &truncate(obj, 24),
                        AMBER,
                        false,
                        Action::PromptExclude(obj.clone()),
                    );
                }
            }
        }
    }

    fn draw_modal(&mut self, c: &mut Canvas, f: &mut FontAtlas, modal: &Modal) {
        self.hitboxes.clear();
        c.fill_rect_alpha(Rect::new(0, 0, WIDTH as i32, HEIGHT as i32), 0x000000, 210);
        let box_r = Rect::new(86, 72, 360, 156);
        c.pill(box_r, Some(BG), Some(modal.accent));

        c.text_centered(f, FontId::Medium, 16, box_r.x + box_r.w / 2, box_r.y + 38, modal.accent, 0.0, &modal.title);
        c.text_centered(f, FontId::Regular, 12, box_r.x + box_r.w / 2, box_r.y + 72, INK, 0.0, &modal.body);

        if let Some(ref alt_lbl) = modal.alt_label {
            self.key(c, f, Rect::new(box_r.x + 14, box_r.y + 100, 96, 40), "back", INK_DIM, false, Action::DismissModal);
            self.key(c, f, Rect::new(box_r.x + 118, box_r.y + 100, 110, 40), &modal.confirm_label, modal.accent, false, Action::ConfirmModal);
            self.key(c, f, Rect::new(box_r.x + 236, box_r.y + 100, 110, 40), alt_lbl, modal.alt_accent, true, Action::AltModal);
        } else {
            self.key(c, f, Rect::new(box_r.x + 18, box_r.y + 100, 154, 40), "back", INK_DIM, false, Action::DismissModal);
            self.key(c, f, Rect::new(box_r.x + 188, box_r.y + 100, 154, 40), &modal.confirm_label, modal.accent, true, Action::ConfirmModal);
        }
    }
}

fn wrap_text(s: &str, max_chars: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in s.split_whitespace() {
        if !cur.is_empty() && cur.len() + 1 + word.len() > max_chars {
            lines.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(word);
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

fn truncate(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

fn fmt_duration(secs: f32) -> String {
    let s = secs.max(0.0) as u32;
    let h = s / 3600;
    let m = (s % 3600) / 60;
    if h > 0 {
        format!("{h}h {m:02}m")
    } else {
        format!("{m}m")
    }
}
