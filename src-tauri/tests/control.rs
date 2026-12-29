//! Real systemd, on processes created here.
//! Run with: cargo test --test control -- --ignored

use std::process::{Child, Command};
use std::thread;
use std::time::{Duration, Instant};

use sinapse_lib::control::limits::{Limits, apply, current};
use sinapse_lib::control::{ControlError, Target, close};

struct Process(Child);

impl Process {
    fn start() -> (Self, Target) {
        let child = Command::new("sleep").arg("60").spawn().unwrap();
        let target = Target::find(child.id()).unwrap();
        (Self(child), target)
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
#[ignore = "needs the user's systemd"]
fn applies_changes_and_removes_limits() {
    let (_process, target) = Process::start();
    let limits = Limits {
        economy: true,
        cpu_percent: Some(25),
        memory_bytes: Some(2 << 30),
    };
    apply(target, limits).unwrap();
    assert_eq!(current(target.pid()), limits);

    apply(target, Limits::default()).unwrap();
    assert_eq!(current(target.pid()), Limits::default());
}

#[test]
#[ignore = "needs the user's systemd"]
fn closes_the_process_and_then_reports_it_gone() {
    let (mut process, target) = Process::start();
    close(target).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while process.0.try_wait().unwrap().is_none() {
        assert!(Instant::now() < deadline, "process did not quit");
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(close(target), Err(ControlError::SessionGone));
    assert_eq!(
        apply(target, Limits::default()),
        Err(ControlError::SessionGone)
    );
}
