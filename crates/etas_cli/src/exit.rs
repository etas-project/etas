#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CliExit {
    Success,
    Diagnostics,
    Usage,
    RuntimeFailure,
    InternalCompilerError,
    #[cfg(feature = "abc")]
    Waiting,
    Interrupted,
    Terminated,
}

impl CliExit {
    pub(crate) fn profile_status(self) -> &'static str {
        match self {
            Self::Success => "ok",
            #[cfg(feature = "abc")]
            Self::Waiting => "waiting",
            Self::Interrupted | Self::Terminated => "cancelled",
            _ => "error",
        }
    }

    pub fn code(self) -> i32 {
        match self {
            Self::Success => 0,
            Self::Diagnostics => 1,
            Self::Usage => 2,
            Self::RuntimeFailure => 3,
            Self::InternalCompilerError => 4,
            #[cfg(feature = "abc")]
            Self::Waiting => 5,
            Self::Interrupted => 130,
            Self::Terminated => 143,
        }
    }
}
