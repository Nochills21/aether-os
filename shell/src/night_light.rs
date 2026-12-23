//! Output-wide night-light colour temperature through the wlroots gamma-control protocol.
//!
//! The shell must never fake this with a translucent rectangle: the compositor
//! owns the display output, so the adjustment is applied by gammastep through
//! the Wayland gamma-control protocol and affects the whole output.

use std::process::Command;

/// Exact argv for the system backend. Kept pure so the command contract is tested.
pub fn arguments(enabled: bool) -> Vec<&'static str> {
    if enabled {
        vec!["-m", "wayland", "-P", "-O", "4000"]
    } else {
        vec!["-m", "wayland", "-x"]
    }
}

/// Apply or clear the output-wide tint. A missing binary or unsupported
/// compositor is reported to the caller; the UI must not claim success.
pub fn set(enabled: bool) -> Result<(), String> {
    let output = Command::new("gammastep")
        .args(arguments(enabled))
        .output()
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                "gammastep is not installed; night light cannot change the display.".to_string()
            } else {
                format!("could not start gammastep: {error}")
            }
        })?;
    if output.status.success() {
        return Ok(());
    }
    let detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if detail.is_empty() {
        Err(format!("gammastep exited with status {}", output.status))
    } else {
        Err(format!("display colour adjustment failed: {detail}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enabling_uses_wayland_gamma_control_and_a_warm_temperature() {
        assert_eq!(arguments(true), ["-m", "wayland", "-P", "-O", "4000"]);
    }

    #[test]
    fn disabling_restores_the_original_output_gamma() {
        assert_eq!(arguments(false), ["-m", "wayland", "-x"]);
    }
}
