#[cfg(feature = "alloc")]
use alloc::{string::String, vec::Vec};
use serde::{Deserialize, Serialize};

pub const RG24_FOURCC: u32 = u32::from_le_bytes(*b"RG24");

/// Total number of managed XGO-lite servos (12 leg + 3 arm).
pub const SERVO_COUNT: usize = 15;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct MotorCommand {
    pub angles: [f32; SERVO_COUNT],
}

/// Active operating mode of `soma`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ControlMode {
    /// Torque disabled; safe resting state.
    #[default]
    Idle,
    /// 50 Hz RL locomotion policy actively driving leg servos from [`ControlInput`].
    Control,
    /// Torque disabled with live feedback active for manual zero-position capture.
    Calibration,
}

/// Physical reference pose used when capturing servo zero positions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CalibrationPose {
    /// XGO-lite fold-flat jig pose matching `xgodog_firmware`.
    XgoJig,
    /// Kinematic neutral `0°` pose compensating the knee load offset.
    NeutralZero,
}

/// Calibration mode lifecycle actions sent to `soma`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CalibrationCommand {
    /// Enter calibration mode and disable torque on all servos.
    Start,
    /// Capture live servo positions for `pose`, persist to flash, and return to `Idle`.
    Finish {
        pose: CalibrationPose,
        require_all_legs_online: bool,
    },
    /// Abort calibration mode without modifying stored zero positions and return to `Idle`.
    Cancel,
}

/// High-level mode and calibration control command sent to `soma`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SomaCommand {
    /// Disable torque and transition to [`ControlMode::Idle`].
    SetIdle,
    /// Stand up into default pose and start the 50 Hz locomotion policy ([`ControlMode::Control`]).
    SetControl,
    /// Control servo zero-position calibration ([`ControlMode::Calibration`]).
    Calibration(CalibrationCommand),
}

/// Desired locomotion velocity input in robot body frame (FLU) for [`ControlMode::Control`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct ControlInput {
    /// Target forward linear velocity in m/s (`+X` body).
    pub vx: f32,
    /// Target lateral linear velocity in m/s (`+Y` body, left).
    pub vy: f32,
    /// Target yaw angular velocity in rad/s (`+Z` body, CCW).
    pub yaw: f32,
}

/// Outcome of the most recent [`CalibrationCommand::Finish`] attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CalibrationResult {
    /// Calibration captured and saved to flash.
    Ok,
    /// `Finish` was received while `soma` was not in [`ControlMode::Calibration`].
    NotInCalibration,
    /// One or more required leg servos were offline (bitmask of missing servo slots).
    OfflineServos(u16),
    /// SPI flash storage was not initialized.
    FlashNotInitialized,
    /// Another flash operation was already in progress.
    FlashBusy,
    /// Underlying SPI flash erase/write error.
    FlashError,
}

/// Periodic mode and servo telemetry snapshot published by `soma`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SomaState {
    /// Currently active operating mode.
    pub mode: ControlMode,
    /// Bitmask of online servos (`bit i` corresponds to slot `i` in `SERVO_IDS`).
    pub online_mask: u16,
    /// Latest raw SCS009 servo positions (`0..=1023`).
    pub positions: [u16; SERVO_COUNT],
    /// Latest signed joint angles in degrees relative to active zero positions.
    pub angles_deg: [f32; SERVO_COUNT],
    /// Active effective zero-position steps (`0..=1023`) currently in RAM.
    pub zero_positions: [u16; SERVO_COUNT],
    /// Result of the most recent calibration `Finish` attempt since calibration started.
    pub last_calibration: Option<CalibrationResult>,
}

#[cfg(feature = "alloc")]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioFrame {
    pub sample_rate: u32,
    pub channels: u16,
    pub samples: Vec<f32>,
}

#[cfg(feature = "alloc")]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CameraFrame {
    pub width: u32,
    pub height: u32,
    pub fourcc: u32,
    pub sequence: u32,
    pub data: Vec<u8>,
}

/// Severity level for UTF-8 log messages published by `soma` on `soma/log/{debug,info,warn,error}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SomaLogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

impl SomaLogLevel {
    pub fn from_key_expr(key: &str) -> Option<Self> {
        match key {
            "soma/log/debug" => Some(Self::Debug),
            "soma/log/info" => Some(Self::Info),
            "soma/log/warn" => Some(Self::Warn),
            "soma/log/error" => Some(Self::Error),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Debug => "DEBUG",
            Self::Info => "INFO",
            Self::Warn => "WARN",
            Self::Error => "ERROR",
        }
    }
}

/// A single plain UTF-8 log entry published by `soma`.
#[cfg(feature = "alloc")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SomaLogEntry {
    pub level: SomaLogLevel,
    pub message: String,
}
