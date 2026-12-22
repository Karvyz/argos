use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use synapse::{
    CalibrationCommand, CalibrationPose, CalibrationResult, ControlInput, ControlMode, SERVO_COUNT,
    SomaCommand, SomaLogEntry, SomaLogLevel, SomaState,
};

/// Forward velocity increment per `W` / `S` key press (m/s), matching `rsim-viewer`.
pub const VX_STEP: f32 = 0.05;
/// Lateral velocity increment per `A` / `D` key press (m/s), matching `rsim-viewer`.
pub const VY_STEP: f32 = 0.05;
/// Yaw rate increment per `Q` / `E` key press (rad/s), matching `rsim-viewer`.
pub const YAW_STEP: f32 = 0.20;

/// Clamped forward velocity command limits `[min, max]` (m/s), matching `rsim-viewer`.
pub const VX_LIMITS: (f32, f32) = (-0.8, 0.8);
/// Clamped lateral velocity command limits `[min, max]` (m/s), matching `rsim-viewer`.
pub const VY_LIMITS: (f32, f32) = (-0.5, 0.5);
/// Clamped yaw angular rate command limits `[min, max]` (rad/s), matching `rsim-viewer`.
pub const YAW_LIMITS: (f32, f32) = (-2.5, 2.5);

/// Periodic `ControlInput` publish period while in `ControlMode::Control` (20 Hz = 50 ms).
/// Keeps `soma`'s 500 ms input watchdog continuously refreshed.
pub const CONTROL_PUBLISH_PERIOD: Duration = Duration::from_millis(50);

/// Duration without a `SomaState` sample before telemetry is considered stale (`soma` publishes at 10 Hz).
pub const STATE_STALE_TIMEOUT: Duration = Duration::from_millis(500);

/// Number of leg servos (slots `0..12`).
pub const LEG_SERVO_COUNT: usize = 12;

/// Maximum buffered log lines kept in memory.
const MAX_LOG_ENTRIES: usize = 1000;

/// Static metadata for a single XGO-lite SCS009 servo matching `soma/src/servo/mod.rs::SERVO_IDS`.
#[derive(Debug, Clone, Copy)]
pub struct ServoMeta {
    pub slot: usize,
    pub id: u8,
    pub group: &'static str,
    pub joint: &'static str,
}

pub const SERVO_META: [ServoMeta; SERVO_COUNT] = [
    ServoMeta { slot: 0, id: 11, group: "FL", joint: "Lower" },
    ServoMeta { slot: 1, id: 12, group: "FL", joint: "Upper" },
    ServoMeta { slot: 2, id: 13, group: "FL", joint: "Shldr" },
    ServoMeta { slot: 3, id: 21, group: "FR", joint: "Lower" },
    ServoMeta { slot: 4, id: 22, group: "FR", joint: "Upper" },
    ServoMeta { slot: 5, id: 23, group: "FR", joint: "Shldr" },
    ServoMeta { slot: 6, id: 31, group: "BR", joint: "Lower" },
    ServoMeta { slot: 7, id: 32, group: "BR", joint: "Upper" },
    ServoMeta { slot: 8, id: 33, group: "BR", joint: "Shldr" },
    ServoMeta { slot: 9, id: 41, group: "BL", joint: "Lower" },
    ServoMeta { slot: 10, id: 42, group: "BL", joint: "Upper" },
    ServoMeta { slot: 11, id: 43, group: "BL", joint: "Shldr" },
    ServoMeta { slot: 12, id: 51, group: "ARM", joint: "Claw" },
    ServoMeta { slot: 13, id: 52, group: "ARM", joint: "Lower" },
    ServoMeta { slot: 14, id: 53, group: "ARM", joint: "Upper" },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogSource {
    Soma(SomaLogLevel),
    Tether,
}

#[derive(Debug, Clone)]
pub struct LogLine {
    pub elapsed: Duration,
    pub source: LogSource,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkHealth {
    Waiting,
    Connected(Duration),
    Stale(Duration),
}

/// Side effect requested by [`App::handle_key`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AppAction {
    None,
    SendCommand(SomaCommand),
    SendControlInput(ControlInput),
    SendCommandAndZeroVel(SomaCommand),
    Quit,
}

pub struct App {
    pub started_at: Instant,
    pub soma_state: Option<SomaState>,
    pub last_state_at: Option<Instant>,
    pub state_rx_count: u64,

    pub control_input: ControlInput,
    pub control_tx_count: u64,
    pub last_control_tx_at: Option<Instant>,

    pub calibration_pose: CalibrationPose,
    pub require_all_legs_online: bool,
    pub confirm_calibration_finish: bool,

    pub logs: VecDeque<LogLine>,
    pub show_debug_logs: bool,
    pub log_scroll_from_bottom: usize,

    pub last_notice: Option<String>,
    pub should_quit: bool,
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl App {
    pub fn new() -> Self {
        Self {
            started_at: Instant::now(),
            soma_state: None,
            last_state_at: None,
            state_rx_count: 0,
            control_input: ControlInput::default(),
            control_tx_count: 0,
            last_control_tx_at: None,
            calibration_pose: CalibrationPose::XgoJig,
            require_all_legs_online: true,
            confirm_calibration_finish: false,
            logs: VecDeque::with_capacity(MAX_LOG_ENTRIES),
            show_debug_logs: false,
            log_scroll_from_bottom: 0,
            last_notice: None,
            should_quit: false,
        }
    }

    pub fn current_mode(&self) -> Option<ControlMode> {
        self.soma_state.map(|s| s.mode)
    }

    pub fn is_in_control_mode(&self) -> bool {
        self.current_mode() == Some(ControlMode::Control)
    }

    pub fn is_in_calibration_mode(&self) -> bool {
        self.current_mode() == Some(ControlMode::Calibration)
    }

    pub fn link_health(&self, now: Instant) -> LinkHealth {
        match self.last_state_at {
            None => LinkHealth::Waiting,
            Some(ts) => {
                let age = now.saturating_duration_since(ts);
                if age <= STATE_STALE_TIMEOUT {
                    LinkHealth::Connected(age)
                } else {
                    LinkHealth::Stale(age)
                }
            }
        }
    }

    /// Returns `(online_legs, online_arm)` counts from the latest `SomaState`.
    pub fn online_servo_counts(&self) -> (usize, usize) {
        let Some(state) = self.soma_state else {
            return (0, 0);
        };
        let legs = (0..LEG_SERVO_COUNT)
            .filter(|&i| (state.online_mask & (1u16 << i)) != 0)
            .count();
        let arm = (LEG_SERVO_COUNT..SERVO_COUNT)
            .filter(|&i| (state.online_mask & (1u16 << i)) != 0)
            .count();
        (legs, arm)
    }

    pub fn on_soma_state(&mut self, state: SomaState, now: Instant) {
        let prev_mode = self.soma_state.map(|s| s.mode);
        let prev_cal = self.soma_state.and_then(|s| s.last_calibration);

        if prev_mode == Some(ControlMode::Control) && state.mode != ControlMode::Control {
            self.control_input = ControlInput::default();
        }
        if state.mode != ControlMode::Calibration {
            self.confirm_calibration_finish = false;
        }
        if state.last_calibration != prev_cal
            && let Some(result) = state.last_calibration
        {
            self.push_tether_log(format!(
                "Calibration result: {}",
                format_calibration_result(result)
            ));
        }

        self.soma_state = Some(state);
        self.last_state_at = Some(now);
        self.state_rx_count = self.state_rx_count.wrapping_add(1);
    }

    pub fn on_soma_log(&mut self, entry: SomaLogEntry, now: Instant) {
        self.push_log_line(LogLine {
            elapsed: now.saturating_duration_since(self.started_at),
            source: LogSource::Soma(entry.level),
            message: entry.message,
        });
    }

    pub fn push_tether_log(&mut self, message: impl Into<String>) {
        let message = message.into();
        self.last_notice = Some(message.clone());
        self.push_log_line(LogLine {
            elapsed: self.started_at.elapsed(),
            source: LogSource::Tether,
            message,
        });
    }

    fn push_log_line(&mut self, line: LogLine) {
        let visible_addition = match line.source {
            LogSource::Soma(SomaLogLevel::Debug) => self.show_debug_logs,
            _ => true,
        };
        if self.logs.len() == MAX_LOG_ENTRIES {
            self.logs.pop_front();
        }
        self.logs.push_back(line);
        if visible_addition && self.log_scroll_from_bottom > 0 {
            self.log_scroll_from_bottom = self.log_scroll_from_bottom.saturating_add(1);
        }
    }

    pub fn record_control_tx(&mut self, now: Instant) {
        self.control_tx_count = self.control_tx_count.wrapping_add(1);
        self.last_control_tx_at = Some(now);
    }

    pub fn visible_logs(&self) -> Vec<&LogLine> {
        self.logs
            .iter()
            .filter(|line| match line.source {
                LogSource::Soma(SomaLogLevel::Debug) => self.show_debug_logs,
                _ => true,
            })
            .collect()
    }

    pub fn adjust_vx(&mut self, delta: f32) {
        self.control_input.vx =
            snap_near_zero((self.control_input.vx + delta).clamp(VX_LIMITS.0, VX_LIMITS.1));
    }

    pub fn adjust_vy(&mut self, delta: f32) {
        self.control_input.vy =
            snap_near_zero((self.control_input.vy + delta).clamp(VY_LIMITS.0, VY_LIMITS.1));
    }

    pub fn adjust_yaw(&mut self, delta: f32) {
        self.control_input.yaw =
            snap_near_zero((self.control_input.yaw + delta).clamp(YAW_LIMITS.0, YAW_LIMITS.1));
    }

    pub fn zero_velocity(&mut self) {
        self.control_input = ControlInput::default();
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> AppAction {
        if key.kind == KeyEventKind::Release {
            return AppAction::None;
        }

        // Ctrl+C / Ctrl+Q always quit cleanly (send zero velocity, keep current soma mode).
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            match key.code {
                KeyCode::Char('c') | KeyCode::Char('C') | KeyCode::Char('q') | KeyCode::Char('Q') => {
                    self.zero_velocity();
                    self.should_quit = true;
                    return AppAction::Quit;
                }
                KeyCode::Char('l') | KeyCode::Char('L') => {
                    self.logs.clear();
                    self.log_scroll_from_bottom = 0;
                    self.last_notice = Some("Cleared logs".to_string());
                    return AppAction::None;
                }
                _ => return AppAction::None,
            }
        }

        // Confirmation modal intercepts keys before normal shortcuts.
        if self.confirm_calibration_finish {
            return match key.code {
                KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                    self.confirm_calibration_finish = false;
                    let cmd = SomaCommand::Calibration(CalibrationCommand::Finish {
                        pose: self.calibration_pose,
                        require_all_legs_online: self.require_all_legs_online,
                    });
                    self.push_tether_log(format!(
                        "Sent Calibration::Finish (pose={:?}, require_all_legs_online={})",
                        self.calibration_pose, self.require_all_legs_online
                    ));
                    AppAction::SendCommand(cmd)
                }
                KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                    self.confirm_calibration_finish = false;
                    self.last_notice = Some("Flash save confirmation dismissed".to_string());
                    AppAction::None
                }
                _ => AppAction::None,
            };
        }

        match key.code {
            // E-Stop: immediately zero velocity and send SetIdle.
            KeyCode::Esc => {
                self.zero_velocity();
                self.push_tether_log("E-STOP -> Sent SetIdle (torque off)");
                AppAction::SendCommandAndZeroVel(SomaCommand::SetIdle)
            }
            // Mode selection
            KeyCode::Char('1') => {
                self.zero_velocity();
                self.push_tether_log("Sent SetIdle");
                AppAction::SendCommandAndZeroVel(SomaCommand::SetIdle)
            }
            KeyCode::Char('2') => {
                self.zero_velocity();
                self.push_tether_log("Sent SetControl");
                AppAction::SendCommandAndZeroVel(SomaCommand::SetControl)
            }
            KeyCode::Char('3') => {
                self.zero_velocity();
                self.push_tether_log("Sent Calibration::Start");
                AppAction::SendCommandAndZeroVel(SomaCommand::Calibration(
                    CalibrationCommand::Start,
                ))
            }

            // Velocity controls matching rsim-viewer
            KeyCode::Char('w') | KeyCode::Char('W') => {
                self.adjust_vx(VX_STEP);
                self.velocity_action()
            }
            KeyCode::Char('s') | KeyCode::Char('S') => {
                self.adjust_vx(-VX_STEP);
                self.velocity_action()
            }
            KeyCode::Char('a') | KeyCode::Char('A') => {
                self.adjust_vy(VY_STEP);
                self.velocity_action()
            }
            KeyCode::Char('d') | KeyCode::Char('D') => {
                self.adjust_vy(-VY_STEP);
                self.velocity_action()
            }
            KeyCode::Char('q') | KeyCode::Char('Q') => {
                self.adjust_yaw(YAW_STEP);
                self.velocity_action()
            }
            KeyCode::Char('e') | KeyCode::Char('E') => {
                self.adjust_yaw(-YAW_STEP);
                self.velocity_action()
            }
            KeyCode::Char(' ') | KeyCode::Char('0') => {
                self.zero_velocity();
                self.last_notice = Some("Velocity zeroed [0, 0, 0]".to_string());
                self.velocity_action()
            }

            // Calibration options & actions
            KeyCode::Char('p') | KeyCode::Char('P') => {
                self.calibration_pose = match self.calibration_pose {
                    CalibrationPose::XgoJig => CalibrationPose::NeutralZero,
                    CalibrationPose::NeutralZero => CalibrationPose::XgoJig,
                };
                self.last_notice = Some(format!(
                    "Calibration pose -> {}",
                    calibration_pose_label(self.calibration_pose)
                ));
                AppAction::None
            }
            KeyCode::Char('l') | KeyCode::Char('L') => {
                self.require_all_legs_online = !self.require_all_legs_online;
                self.last_notice = Some(format!(
                    "Require all legs online -> {}",
                    if self.require_all_legs_online {
                        "YES"
                    } else {
                        "NO"
                    }
                ));
                AppAction::None
            }
            KeyCode::Char('f') | KeyCode::Char('F') => {
                if self.is_in_calibration_mode() {
                    self.confirm_calibration_finish = true;
                } else {
                    self.last_notice =
                        Some("Enter Calibration mode [3] before saving calibration".to_string());
                }
                AppAction::None
            }
            KeyCode::Char('c') | KeyCode::Char('C') => {
                if self.is_in_calibration_mode() {
                    self.push_tether_log("Sent Calibration::Cancel");
                    AppAction::SendCommand(SomaCommand::Calibration(CalibrationCommand::Cancel))
                } else {
                    AppAction::None
                }
            }

            // Log pane controls
            KeyCode::Char('v') | KeyCode::Char('V') => {
                self.show_debug_logs = !self.show_debug_logs;
                self.log_scroll_from_bottom = 0;
                self.last_notice = Some(format!(
                    "Debug logs -> {}",
                    if self.show_debug_logs { "ON" } else { "OFF" }
                ));
                AppAction::None
            }
            KeyCode::Up => {
                self.log_scroll_from_bottom = self.log_scroll_from_bottom.saturating_add(1);
                AppAction::None
            }
            KeyCode::Down => {
                self.log_scroll_from_bottom = self.log_scroll_from_bottom.saturating_sub(1);
                AppAction::None
            }
            KeyCode::PageUp => {
                self.log_scroll_from_bottom = self.log_scroll_from_bottom.saturating_add(10);
                AppAction::None
            }
            KeyCode::PageDown => {
                self.log_scroll_from_bottom = self.log_scroll_from_bottom.saturating_sub(10);
                AppAction::None
            }
            KeyCode::End => {
                self.log_scroll_from_bottom = 0;
                AppAction::None
            }
            _ => AppAction::None,
        }
    }

    fn velocity_action(&self) -> AppAction {
        if self.is_in_control_mode() {
            AppAction::SendControlInput(self.control_input)
        } else {
            AppAction::None
        }
    }
}

#[inline]
fn snap_near_zero(v: f32) -> f32 {
    if v.abs() < 1e-4 { 0.0 } else { v }
}

pub const fn calibration_pose_label(pose: CalibrationPose) -> &'static str {
    match pose {
        CalibrationPose::XgoJig => "XgoJig (fold-flat jig)",
        CalibrationPose::NeutralZero => "NeutralZero (0 deg kinematic)",
    }
}

pub fn format_offline_servos(mask: u16) -> String {
    let ids: Vec<String> = SERVO_META
        .iter()
        .filter(|m| (mask & (1u16 << m.slot)) != 0)
        .map(|m| format!("{}({})", m.id, m.group))
        .collect();
    if ids.is_empty() {
        format!("0x{mask:04X}")
    } else {
        ids.join(", ")
    }
}

pub fn format_calibration_result(result: CalibrationResult) -> String {
    match result {
        CalibrationResult::Ok => "OK (saved to flash)".to_string(),
        CalibrationResult::NotInCalibration => "Not in calibration mode".to_string(),
        CalibrationResult::OfflineServos(mask) => {
            format!("Offline servos: {}", format_offline_servos(mask))
        }
        CalibrationResult::FlashNotInitialized => "Flash not initialized".to_string(),
        CalibrationResult::FlashBusy => "Flash busy".to_string(),
        CalibrationResult::FlashError => "Flash erase/write error".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn ctrl(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::CONTROL)
    }

    fn sample_state(mode: ControlMode) -> SomaState {
        SomaState {
            mode,
            online_mask: 0x7FFF,
            positions: [511; SERVO_COUNT],
            angles_deg: [0.0; SERVO_COUNT],
            zero_positions: [511; SERVO_COUNT],
            last_calibration: None,
        }
    }

    #[test]
    fn velocity_controls_match_rsim_steps_and_limits() {
        let mut app = App::new();
        app.on_soma_state(sample_state(ControlMode::Control), Instant::now());

        let act = app.handle_key(press(KeyCode::Char('w')));
        assert_eq!(
            act,
            AppAction::SendControlInput(ControlInput {
                vx: 0.05,
                vy: 0.0,
                yaw: 0.0
            })
        );
        app.handle_key(press(KeyCode::Char('s')));
        assert_eq!(app.control_input.vx, 0.0);

        for _ in 0..40 {
            app.handle_key(press(KeyCode::Char('w')));
        }
        assert!((app.control_input.vx - VX_LIMITS.1).abs() < 1e-6);
        for _ in 0..80 {
            app.handle_key(press(KeyCode::Char('s')));
        }
        assert!((app.control_input.vx - VX_LIMITS.0).abs() < 1e-6);

        for _ in 0..30 {
            app.handle_key(press(KeyCode::Char('a')));
        }
        assert!((app.control_input.vy - VY_LIMITS.1).abs() < 1e-6);
        for _ in 0..60 {
            app.handle_key(press(KeyCode::Char('d')));
        }
        assert!((app.control_input.vy - VY_LIMITS.0).abs() < 1e-6);

        for _ in 0..30 {
            app.handle_key(press(KeyCode::Char('q')));
        }
        assert!((app.control_input.yaw - YAW_LIMITS.1).abs() < 1e-6);
        for _ in 0..60 {
            app.handle_key(press(KeyCode::Char('e')));
        }
        assert!((app.control_input.yaw - YAW_LIMITS.0).abs() < 1e-6);

        let stand = app.handle_key(press(KeyCode::Char(' ')));
        assert_eq!(stand, AppAction::SendControlInput(ControlInput::default()));
        assert_eq!(app.control_input, ControlInput::default());
    }

    #[test]
    fn estop_and_mode_keys_zero_velocity_and_send_commands() {
        let mut app = App::new();
        app.on_soma_state(sample_state(ControlMode::Control), Instant::now());
        app.handle_key(press(KeyCode::Char('w')));
        assert!(app.control_input.vx > 0.0);

        let estop = app.handle_key(press(KeyCode::Esc));
        assert_eq!(estop, AppAction::SendCommandAndZeroVel(SomaCommand::SetIdle));
        assert_eq!(app.control_input, ControlInput::default());

        assert_eq!(
            app.handle_key(press(KeyCode::Char('2'))),
            AppAction::SendCommandAndZeroVel(SomaCommand::SetControl)
        );
        assert_eq!(
            app.handle_key(press(KeyCode::Char('3'))),
            AppAction::SendCommandAndZeroVel(SomaCommand::Calibration(CalibrationCommand::Start))
        );
    }

    #[test]
    fn calibration_options_confirm_modal_and_cancel() {
        let mut app = App::new();
        app.on_soma_state(sample_state(ControlMode::Calibration), Instant::now());

        // Toggle pose and leg requirement
        app.handle_key(press(KeyCode::Char('p')));
        assert_eq!(app.calibration_pose, CalibrationPose::NeutralZero);
        app.handle_key(press(KeyCode::Char('l')));
        assert!(!app.require_all_legs_online);

        // Open confirm modal, dismiss with n
        assert_eq!(app.handle_key(press(KeyCode::Char('f'))), AppAction::None);
        assert!(app.confirm_calibration_finish);
        assert_eq!(app.handle_key(press(KeyCode::Char('n'))), AppAction::None);
        assert!(!app.confirm_calibration_finish);

        // Open confirm modal and confirm with y
        app.handle_key(press(KeyCode::Char('f')));
        assert!(app.confirm_calibration_finish);
        let finish = app.handle_key(press(KeyCode::Char('y')));
        assert!(!app.confirm_calibration_finish);
        assert_eq!(
            finish,
            AppAction::SendCommand(SomaCommand::Calibration(CalibrationCommand::Finish {
                pose: CalibrationPose::NeutralZero,
                require_all_legs_online: false,
            }))
        );

        // Cancel calibration
        let cancel = app.handle_key(press(KeyCode::Char('c')));
        assert_eq!(
            cancel,
            AppAction::SendCommand(SomaCommand::Calibration(CalibrationCommand::Cancel))
        );
    }

    #[test]
    fn quit_zeros_velocity_without_sending_set_idle() {
        let mut app = App::new();
        app.on_soma_state(sample_state(ControlMode::Control), Instant::now());
        app.handle_key(press(KeyCode::Char('w')));

        let quit = app.handle_key(ctrl(KeyCode::Char('q')));
        assert_eq!(quit, AppAction::Quit);
        assert!(app.should_quit);
        assert_eq!(app.control_input, ControlInput::default());
    }

    #[test]
    fn leaving_control_mode_resets_velocity_setpoint() {
        let mut app = App::new();
        let now = Instant::now();
        app.on_soma_state(sample_state(ControlMode::Control), now);
        app.handle_key(press(KeyCode::Char('w')));
        assert!(app.control_input.vx > 0.0);

        app.on_soma_state(sample_state(ControlMode::Idle), now);
        assert_eq!(app.control_input, ControlInput::default());
    }

    #[test]
    fn offline_servo_mask_decodes_ids() {
        let mask = (1u16 << 0) | (1u16 << 5) | (1u16 << 12);
        assert_eq!(format_offline_servos(mask), "11(FL), 23(FR), 51(ARM)");
    }
}
