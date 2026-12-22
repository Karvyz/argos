use core::fmt;

#[derive(Debug)]
pub enum Error {
    #[cfg(feature = "std")]
    Transport(zenoh::Error),
    Serialization(postcard::Error),
    InvalidPayload {
        topic: &'static str,
        reason: &'static str,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            #[cfg(feature = "std")]
            Self::Transport(err) => write!(f, "communication error: {err}"),
            Self::Serialization(err) => write!(f, "serialization error: {err}"),
            Self::InvalidPayload { topic, reason } => {
                write!(f, "invalid {topic} payload: {reason}")
            }
        }
    }
}

impl core::error::Error for Error {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            #[cfg(feature = "std")]
            Self::Transport(err) => Some(err.as_ref()),
            Self::Serialization(err) => Some(err),
            Self::InvalidPayload { .. } => None,
        }
    }
}

#[cfg(feature = "std")]
impl From<zenoh::Error> for Error {
    fn from(err: zenoh::Error) -> Self {
        Self::Transport(err)
    }
}

impl From<postcard::Error> for Error {
    fn from(err: postcard::Error) -> Self {
        Self::Serialization(err)
    }
}
