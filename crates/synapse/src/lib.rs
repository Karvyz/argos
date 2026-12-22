#![no_std]

#[cfg(feature = "alloc")]
extern crate alloc;
#[cfg(feature = "std")]
extern crate std;

mod error;
mod messages;
#[cfg(feature = "std")]
mod zenoh;

pub mod topics;

pub use error::Error;
#[cfg(feature = "alloc")]
pub use messages::{AudioFrame, CameraFrame, SomaLogEntry};
pub use messages::{
    CalibrationCommand, CalibrationPose, CalibrationResult, ControlInput, ControlMode,
    MotorCommand, RG24_FOURCC, SERVO_COUNT, SomaCommand, SomaLogLevel, SomaState,
};
pub use topics::Topic;
#[cfg(feature = "std")]
pub use zenoh::{Publisher, SomaLogSubscriber, Subscriber, Synapse};
