//! Output-wide night-light colour temperature through the wlroots gamma-control protocol.
//!
//! The gamma-control object must remain alive while the tint is active. When
//! that client disconnects, the compositor restores the original ramp. This
//! controller therefore owns a long-running gammastep process and terminates
//! it explicitly when Night Light is turned off or the shell exits.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

pub struct Controller {
    child: Option<Child>,
    stderr_rx: Option<Receiver<String>>,
    pid_file: std::path::PathBuf,
}

impl Default for Controller {
    fn default() -> Self {
        let pid_file = pid_file_path();
        // shell-loop owns orphan cleanup after this process exits. Do not
        // clean an old PID from Default: tests or a second shell process must
        // never terminate the user's active Night Light session.
        Self { child: None, stderr_rx: None, pid_file }
    }
}

impl Controller {
    pub fn set(&mut self, enabled: bool) -> Result<(), String> {
        if enabled { self.enable() } else { self.disable() }
    }

    fn enable(&mut self) -> Result<(), String> {
        if let Some(child) = self.child.as_mut() {
            match child.try_wait() {
                Ok(None) => return Ok(()),
                Ok(Some(_)) | Err(_) => {
                    self.child = None;
                    self.stderr_rx = None;
                    let _ = std::fs::remove_file(&self.pid_file);
                }
            }
        }

        let child = Command::new("gammastep")
            .args(arguments())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| {
                if error.kind() == std::io::ErrorKind::NotFound {
                    "gammastep is not installed; night light cannot change the display.".to_string()
                } else {
                    format!("could not start gammastep: {error}")
                }
            })?;

        // Record and own the child immediately. If the shell panics during
        // Wayland negotiation, Controller::drop and shell-loop both know the
        // exact PID to stop; there is no untracked 350 ms orphan window.
        if let Some(parent) = self.pid_file.parent() {
            if let Err(error) = std::fs::create_dir_all(parent) {
                let mut child = child;
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("could not prepare night-light runtime state: {error}"));
            }
        }
        let mut child = child;
        if let Err(error) = std::fs::write(&self.pid_file, child.id().to_string()) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("could not record night-light process ownership: {error}"));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&self.pid_file, std::fs::Permissions::from_mode(0o600));
        }
        self.child = Some(child);

        let (tx, rx) = mpsc::sync_channel(32);
        if let Some(stderr) = self.child.as_mut().and_then(|child| child.stderr.take()) {
            std::thread::spawn(move || {
                for line in BufReader::new(stderr).lines() {
                    match line {
                        Ok(line) => { let _ = tx.try_send(line); }
                        Err(_) => break,
                    }
                }
            });
        }

        // Give Wayland time to negotiate the gamma-control global and report
        // unsupported outputs before the UI claims that the tint is active.
        std::thread::sleep(Duration::from_millis(350));
        let messages = collect_messages(&rx);
        let status = self.child.as_mut().expect("child was stored before negotiation").try_wait();
        match status {
            Ok(Some(status)) => {
                self.child = None;
                self.stderr_rx = None;
                let _ = std::fs::remove_file(&self.pid_file);
                return Err(format_exit(status.to_string(), &messages));
            }
            Err(error) => {
                let _ = self.disable();
                return Err(format!("could not inspect gammastep: {error}"));
            }
            Ok(None) => {}
        }
        if gamma_failure(&messages) {
            let _ = self.disable();
            return Err(format!("the compositor cannot apply output gamma: {messages}"));
        }
        self.stderr_rx = Some(rx);
        Ok(())
    }

    /// Detect an unexpected exit after initial Wayland negotiation. The shell
    /// uses this every frame while the switch is on, so the UI and saved state
    /// never claim that a dead gamma-control client is still tinting the output.
    pub fn check(&mut self) -> Result<(), String> {
        let messages = self.stderr_rx.as_ref().map(collect_messages).unwrap_or_default();
        if gamma_failure(&messages) {
            let _ = self.disable();
            return Err(format!("the compositor stopped accepting output gamma: {messages}"));
        }
        let status = match self.child.as_mut() {
            Some(child) => child.try_wait(),
            None => return Err("the display colour-control process is not running".into()),
        };
        match status {
            Ok(None) => Ok(()),
            Ok(Some(status)) => {
                self.child = None;
                self.stderr_rx = None;
                let _ = std::fs::remove_file(&self.pid_file);
                Err(format_exit(status.to_string(), &messages))
            }
            Err(error) => {
                self.child = None;
                self.stderr_rx = None;
                let _ = std::fs::remove_file(&self.pid_file);
                Err(format!("could not inspect gammastep: {error}"))
            }
        }
    }

    fn disable(&mut self) -> Result<(), String> {
        let Some(mut child) = self.child.take() else {
            self.stderr_rx = None;
            let _ = std::fs::remove_file(&self.pid_file);
            return Ok(());
        };
        match child.try_wait() {
            Ok(Some(_)) => {
                self.stderr_rx = None;
                let _ = std::fs::remove_file(&self.pid_file);
                Ok(())
            }
            Ok(None) => {
                child.kill().map_err(|error| format!("could not stop night light: {error}"))?;
                child.wait().map_err(|error| format!("could not restore display colours: {error}"))?;
                self.stderr_rx = None;
                let _ = std::fs::remove_file(&self.pid_file);
                Ok(())
            }
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                self.stderr_rx = None;
                let _ = std::fs::remove_file(&self.pid_file);
                Err(format!("could not inspect night-light process: {error}"))
            }
        }
    }
}

impl Drop for Controller {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        let _ = std::fs::remove_file(&self.pid_file);
    }
}

fn pid_file_path() -> std::path::PathBuf {
    if let Some(runtime) = std::env::var_os("XDG_RUNTIME_DIR").filter(|value| !value.is_empty()) {
        std::path::PathBuf::from(runtime).join("aether-night-light.pid")
    } else {
        std::env::var_os("HOME")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join(".cache/aether/aether-night-light.pid")
    }
}

/// Keep a single, foreground process attached to the current Wayland session.
/// Equal day/night temperatures make the selected warmth constant; the manual
/// coordinates prevent a geolocation service or network request being needed.
pub fn arguments() -> [&'static str; 9] {
    ["-m", "wayland", "-l", "0:0", "-t", "4000:4000", "-P", "-r", "-v"]
}

fn collect_messages(receiver: &Receiver<String>) -> String {
    receiver.try_iter().collect::<Vec<_>>().join("\n")
}

fn gamma_failure(messages: &str) -> bool {
    let lower = messages.to_ascii_lowercase();
    [
        "zero outputs support gamma adjustment",
        "no outputs support gamma adjustment",
        "do not support gamma adjustment",
        "could not connect to wayland display",
        "no gamma control",
        "failed to start adjustment method",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

fn format_exit(status: String, messages: &str) -> String {
    if messages.is_empty() {
        format!("gammastep exited before applying night light ({status})")
    } else {
        format!("gammastep could not apply night light: {messages}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daemon_uses_wayland_and_constant_warm_temperature_without_location_lookup() {
        assert_eq!(arguments(), ["-m", "wayland", "-l", "0:0", "-t", "4000:4000", "-P", "-r", "-v"]);
    }

    #[test]
    fn unsupported_output_messages_are_not_reported_as_success() {
        assert!(gamma_failure("Warning: Zero outputs support gamma adjustment."));
        assert!(gamma_failure("Warning: 1/1 output(s) do not support gamma adjustment."));
        assert!(gamma_failure("Could not connect to Wayland display."));
        assert!(!gamma_failure("Using method wayland, location 0:0."));
    }

    #[test]
    fn no_child_means_disabling_is_already_complete() {
        let mut controller = Controller::default();
        assert!(controller.disable().is_ok());
    }
}
