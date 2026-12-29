//! Actions on AI sessions. Every action starts from a session Sinapse found by
//! itself and checks the process again, so the window can never point at any pid.

pub mod limits;
mod process;

use std::fmt;

use rustix::process::{Pid, PidfdFlags, Signal, pidfd_open, pidfd_send_signal};

#[derive(Debug, PartialEq, Eq)]
pub enum ControlError {
    SessionGone,
    InvalidLimit,
    Refused(&'static str),
}

impl fmt::Display for ControlError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SessionGone => write!(formatter, "Esta sessão já foi encerrada."),
            Self::InvalidLimit => write!(formatter, "Escolha um limite da lista."),
            Self::Refused(action) => write!(formatter, "O sistema não permitiu {action}."),
        }
    }
}

impl std::error::Error for ControlError {}

/// A process identified by pid and start time: a pid alone may be reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pid: u32,
    started: u64,
}

impl Target {
    pub fn find(pid: u32) -> Option<Self> {
        let started = process::start_time(pid)?;
        Some(Self { pid, started })
    }

    pub fn pid(&self) -> u32 {
        self.pid
    }

    fn check(&self) -> Result<(), ControlError> {
        if Self::find(self.pid) == Some(*self) {
            Ok(())
        } else {
            Err(ControlError::SessionGone)
        }
    }
}

/// Asks the session to quit, as closing its terminal would. Never forces it.
pub fn close(target: Target) -> Result<(), ControlError> {
    let pid = i32::try_from(target.pid)
        .ok()
        .and_then(Pid::from_raw)
        .ok_or(ControlError::SessionGone)?;
    // The descriptor pins the process: checking after opening it rules out
    // signalling another one that took the same pid.
    let process = pidfd_open(pid, PidfdFlags::empty()).map_err(|_| ControlError::SessionGone)?;
    target.check()?;
    pidfd_send_signal(&process, Signal::TERM)
        .map_err(|_| ControlError::Refused("encerrar a sessão"))
}
