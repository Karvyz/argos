#[cfg(feature = "alloc")]
use alloc::vec::Vec;
use serde::{Serialize, de::DeserializeOwned};

#[cfg(feature = "alloc")]
use crate::{AudioFrame, CameraFrame};
use crate::{ControlInput, Error, MotorCommand, SomaCommand, SomaState};

pub trait Topic: Send + Sync + 'static {
    type Message: Serialize + DeserializeOwned + Send + Sync + 'static;

    const KEY: &'static str;
    const BUFFER: usize;

    #[cfg(feature = "alloc")]
    fn encode(message: &Self::Message) -> Result<Vec<u8>, Error> {
        Ok(postcard::to_allocvec(message)?)
    }

    fn encode_slice<'a>(
        message: &Self::Message,
        buf: &'a mut [u8],
    ) -> Result<&'a mut [u8], Error> {
        Ok(postcard::to_slice(message, buf)?)
    }

    fn decode(payload: &[u8]) -> Result<Self::Message, Error> {
        Ok(postcard::from_bytes(payload)?)
    }
}

pub struct MotorCommands;
impl Topic for MotorCommands {
    type Message = MotorCommand;

    const KEY: &'static str = "robot/motors";
    const BUFFER: usize = 5;
}

pub struct SomaCommands;
impl Topic for SomaCommands {
    type Message = SomaCommand;

    const KEY: &'static str = "soma/command";
    const BUFFER: usize = 8;
}

pub struct ControlInputs;
impl Topic for ControlInputs {
    type Message = ControlInput;

    const KEY: &'static str = "soma/control/input";
    const BUFFER: usize = 4;
}

pub struct SomaStates;
impl Topic for SomaStates {
    type Message = SomaState;

    const KEY: &'static str = "soma/state";
    const BUFFER: usize = 4;
}

pub const SOMA_LOG_KEY_EXPR: &str = "soma/log/*";
pub const SOMA_LOG_BUFFER: usize = 256;

#[cfg(feature = "alloc")]
pub struct Voice;
#[cfg(feature = "alloc")]
impl Topic for Voice {
    type Message = AudioFrame;

    const KEY: &'static str = "robot/mic";
    const BUFFER: usize = 5;
}

#[cfg(feature = "alloc")]
pub struct SpeakerAudio;
#[cfg(feature = "alloc")]
impl Topic for SpeakerAudio {
    type Message = AudioFrame;

    const KEY: &'static str = "robot/speaker";
    const BUFFER: usize = 5;
}

#[cfg(feature = "alloc")]
pub struct CameraFrames;
#[cfg(feature = "alloc")]
impl Topic for CameraFrames {
    type Message = CameraFrame;

    const KEY: &'static str = "robot/camera";
    const BUFFER: usize = 1;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        CalibrationCommand, CalibrationPose, CalibrationResult, ControlMode, SERVO_COUNT,
    };

    #[test]
    fn soma_command_roundtrip_no_alloc() {
        let cmds = [
            SomaCommand::SetIdle,
            SomaCommand::SetControl,
            SomaCommand::Calibration(CalibrationCommand::Start),
            SomaCommand::Calibration(CalibrationCommand::Finish {
                pose: CalibrationPose::XgoJig,
                require_all_legs_online: true,
            }),
            SomaCommand::Calibration(CalibrationCommand::Finish {
                pose: CalibrationPose::NeutralZero,
                require_all_legs_online: false,
            }),
            SomaCommand::Calibration(CalibrationCommand::Cancel),
        ];

        let mut buf = [0u8; 64];
        for cmd in cmds {
            let encoded = SomaCommands::encode_slice(&cmd, &mut buf).unwrap();
            let decoded = SomaCommands::decode(encoded).unwrap();
            assert_eq!(decoded, cmd);
        }
    }

    #[test]
    fn control_input_roundtrip_no_alloc() {
        let input = ControlInput {
            vx: 0.35,
            vy: -0.15,
            yaw: 0.75,
        };
        let mut buf = [0u8; 64];
        let encoded = ControlInputs::encode_slice(&input, &mut buf).unwrap();
        let decoded = ControlInputs::decode(encoded).unwrap();
        assert_eq!(decoded, input);
    }

    #[test]
    fn soma_state_roundtrip_and_mtu_bound() {
        let state = SomaState {
            mode: ControlMode::Calibration,
            online_mask: 0x7FFF,
            positions: [1023; SERVO_COUNT],
            angles_deg: [45.5; SERVO_COUNT],
            zero_positions: [511; SERVO_COUNT],
            last_calibration: Some(CalibrationResult::OfflineServos(0x0FFF)),
        };
        let mut buf = [0u8; 256];
        let encoded = SomaStates::encode_slice(&state, &mut buf).unwrap();
        assert!(
            encoded.len() <= 200,
            "SomaState payload too large for ESP32 MTU: {} bytes",
            encoded.len()
        );
        let decoded = SomaStates::decode(encoded).unwrap();
        assert_eq!(decoded, state);
    }

    #[test]
    fn soma_log_level_key_expr_mapping() {
        use crate::SomaLogLevel;

        assert_eq!(
            SomaLogLevel::from_key_expr("soma/log/debug"),
            Some(SomaLogLevel::Debug)
        );
        assert_eq!(
            SomaLogLevel::from_key_expr("soma/log/info"),
            Some(SomaLogLevel::Info)
        );
        assert_eq!(
            SomaLogLevel::from_key_expr("soma/log/warn"),
            Some(SomaLogLevel::Warn)
        );
        assert_eq!(
            SomaLogLevel::from_key_expr("soma/log/error"),
            Some(SomaLogLevel::Error)
        );
        assert_eq!(SomaLogLevel::from_key_expr("soma/log/unknown"), None);
    }
}
