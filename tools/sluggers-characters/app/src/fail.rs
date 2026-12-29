//! What can go wrong, and the exit code for it.
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum Fail {
    /// A disc, folder or name is not right: the person has to fix it (exit code 3).
    Input(String),
    /// Cannot write there (exit code 4).
    Write(String),
    /// A fault in this program, or a file it does not understand (exit code 5).
    Fault(String),
    /// The person pressed Stop.
    Stopped,
}

pub type Res<T> = Result<T, Fail>;

impl Fail {
    pub fn code(&self) -> i32 {
        match self {
            Fail::Input(_) | Fail::Stopped => 3,
            Fail::Write(_) => 4,
            Fail::Fault(_) => 5,
        }
    }
}

impl fmt::Display for Fail {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Fail::Input(m) | Fail::Write(m) => f.write_str(m),
            Fail::Fault(m) => write!(f, "fault in the program: {m}"),
            Fail::Stopped => f.write_str("Stopped."),
        }
    }
}

pub fn input<T>(m: impl Into<String>) -> Res<T> {
    Err(Fail::Input(m.into()))
}
pub fn fault<T>(m: impl Into<String>) -> Res<T> {
    Err(Fail::Fault(m.into()))
}
