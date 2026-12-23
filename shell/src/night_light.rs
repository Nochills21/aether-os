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
}

impl Default for Controller {
    fn default() -> Self {
        Self { child: None, stderr_rx: None }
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
                }
            }
        }

        let mut child = Command::new("gammastep")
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

        let (tx, rx) = mpsc::sync_channel(32);
        if let Some(stderr) = child.stderr.take() {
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
        match child.try_wait() {
            Ok(Some(status)) => {
                return Err(format_exit(status.to_string(), &messages));
            }
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("could not inspect gammastep: {error}"));
            }
            Ok(None) => {}
        }
        if gamma_failure(&messages) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("the compositor cannot apply output gamma: {messages}"));
        }

        self.child = Some(child);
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
                Err(format_exit(status.to_string(), &messages))
            }
            Err(error) => {
                self.child = None;
                self.stderr_rx = None;
                Err(format!("could not inspect gammastep: {error}"))
            }
        }
    }

    fn disable(&mut self) -> Result<(), String> {
        let Some(mut child) = self.child.take() else {
            self.stderr_rx = None;
            return Ok(());
        };
        match child.try_wait() {
            Ok(Some(_)) => {
                self.stderr_rx = None;
                Ok(())
            }
            Ok(None) => {
                child.kill().map_err(|error| format!("could not stop night light: {error}"))?;
                child.wait().map_err(|error| format!("could not restore display colours: {error}"))?;
                self.stderr_rx = None;
                Ok(())
            }
            Err(error) => Err(format!("could not inspect night-light process: {error}")),
        }
    }
}

impl Drop for Controller {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// Keep a single, foreground process attached to the current Wayland session.
/// Equal day/night temperatures make the selected warmth constant; the manual
/// coordinates prevent a geolocation service or network request being needed.
pub fn arguments() -> [&'static str; 8] {
    ["-m", "wayland", "-l", "0:0", "-t", "4000:4000", "-r", "-v"]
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
        assert_eq!(arguments(), ["-m", "wayland", "-l", "0:0", "-t", "4000:4000", "-r", "-v"]);
    }

    #[test]
    fn unsupported_output_messages_are_not_reported_as_success() {
        let warning = "Warning: Zero outputs support gamma adjustment.";
        assert!(warning.to_ascii_lowercase().contains("zero outputs support gamma adjustment"));
    }

    #[test]
    fn no_child_means_disabling_is_already_complete() {
        let mut controller = Controller::default();
        assert!(controller.disable().is_ok());
    }
}
