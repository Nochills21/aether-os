//! Shared Linux backlight discovery and sysfs fallback.
//!
//! brightnessctl is preferred when it reports a real backlight device. Some
//! AMD laptop panels expose a working kernel backlight class that a particular
//! brightnessctl build does not enumerate; in that case we read and write the
//! kernel's standard brightness/max_brightness files directly.

use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
#[cfg(test)]
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub name: String,
    pub brightness_path: PathBuf,
    pub current: u32,
    pub maximum: u32,
    pub writable: bool,
    kind_rank: u8,
}

impl Device {
    pub fn percent(&self) -> u8 {
        ((self.current as u64 * 100 / self.maximum as u64).clamp(1, 100)) as u8
    }
}

fn inspect(root: &Path, can_write: &impl Fn(&Path) -> bool) -> Vec<Device> {
    let Ok(entries) = fs::read_dir(root) else { return Vec::new() };
    let mut devices = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = fs::metadata(&path) else { continue };
        if !meta.is_dir() { continue; }
        let brightness_path = path.join("brightness");
        let maximum_path = path.join("max_brightness");
        let Some(current) = fs::read_to_string(&brightness_path).ok().and_then(|v| v.trim().parse::<u32>().ok()) else {
            continue;
        };
        let Some(maximum) = fs::read_to_string(&maximum_path).ok().and_then(|v| v.trim().parse::<u32>().ok()).filter(|v| *v > 0) else {
            continue;
        };
        if current > maximum { continue; }
        let writable = can_write(&brightness_path);
        let kind = fs::read_to_string(path.join("type")).unwrap_or_default();
        let kind_rank = match kind.trim() {
            "raw" => 2,
            "platform" => 1,
            _ => 0,
        };
        devices.push(Device {
            name: entry.file_name().to_string_lossy().into_owned(),
            brightness_path,
            current,
            maximum,
            writable,
            kind_rank,
        });
    }
    // Prefer a writable raw panel device. If that is unavailable, use a
    // writable platform device. A read-only device is useful for diagnostics
    // but must never make an adjustment control appear available.
    devices.sort_by_key(|device| (
        !device.writable,
        std::cmp::Reverse(device.kind_rank),
        std::cmp::Reverse(device.maximum),
        device.name.clone(),
    ));
    devices
}

pub fn discover() -> Option<Device> {
    discover_at(Path::new("/sys/class/backlight"))
}

pub fn discover_at(root: &Path) -> Option<Device> {
    discover_with(root, |path| OpenOptions::new().write(true).open(path).is_ok())
}

pub fn discover_with(root: &Path, can_write: impl Fn(&Path) -> bool) -> Option<Device> {
    inspect(root, &can_write).into_iter().next()
}
pub fn discover_writable_with(root: &Path, can_write: impl Fn(&Path) -> bool) -> Option<Device> {
    discover_with(root, can_write).filter(|device| device.writable)
}

pub fn writable_device() -> Option<Device> {
    discover().filter(|device| device.writable)
}

pub fn parse_brightnessctl_percent(output: &str) -> Option<u8> {
    let line = output.lines().find(|line| !line.trim().is_empty())?;
    let fields: Vec<&str> = line.split(',').collect();
    if fields.len() < 5 || fields[0].trim().is_empty() || fields[1].trim().is_empty() {
        return None;
    }
    let percent = fields[3].trim().strip_suffix('%')?.parse::<u8>().ok()?;
    let maximum = fields[4].trim().parse::<u32>().ok()?;
    (maximum > 0 && percent <= 100).then_some(percent)
}

pub fn read_percent() -> Option<u8> {
    discover().map(|device| device.percent())
}

pub fn has_writable_device() -> bool {
    writable_device().is_some()
}

pub fn set_percent(percent: u8) -> Result<Device, String> {
    set_percent_at(Path::new("/sys/class/backlight"), percent)
}

pub fn set_percent_at(root: &Path, percent: u8) -> Result<Device, String> {
    set_percent_with(
        root,
        percent,
        |path| OpenOptions::new().write(true).open(path).is_ok(),
        |path, value| fs::write(path, value).map_err(|error| error.to_string()),
    )
}

pub fn set_percent_with(
    root: &Path,
    percent: u8,
    can_write: impl Fn(&Path) -> bool,
    write: impl Fn(&Path, &str) -> Result<(), String>,
) -> Result<Device, String> {
    let device = discover_with(root, can_write).ok_or_else(|| "No usable writable kernel backlight device was found.".to_string())?;
    if !device.writable {
        return Err(format!("Backlight device {} is not writable by this user.", device.name));
    }
    let percent = percent.clamp(1, 100);
    let value = ((device.maximum as u64 * percent as u64) / 100).clamp(1, device.maximum as u64) as u32;
    write(&device.brightness_path, &value.to_string())
        .map_err(|error| format!("Could not write {}: {error}", device.brightness_path.display()))?;
    let mut updated = device;
    updated.current = value;
    Ok(updated)
}

pub fn set_raw(value: u32) -> Result<Device, String> {
    set_raw_with(
        Path::new("/sys/class/backlight"),
        value,
        |path| OpenOptions::new().write(true).open(path).is_ok(),
        |path, value| fs::write(path, value).map_err(|error| error.to_string()),
    )
}

pub fn set_raw_with(
    root: &Path,
    value: u32,
    can_write: impl Fn(&Path) -> bool,
    write: impl Fn(&Path, &str) -> Result<(), String>,
) -> Result<Device, String> {
    let device = discover_with(root, can_write).ok_or_else(|| "No usable writable kernel backlight device was found.".to_string())?;
    if !device.writable {
        return Err(format!("Backlight device {} is not writable by this user.", device.name));
    }
    let value = value.min(device.maximum).max(1);
    write(&device.brightness_path, &value.to_string())
        .map_err(|error| format!("Could not write {}: {error}", device.brightness_path.display()))?;
    let mut updated = device;
    updated.current = value;
    Ok(updated)
}

#[cfg(test)]
mod tests {
    use super::*;

    static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(1);

    fn fixture() -> PathBuf {
        let sequence = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("aether-backlight-{}-{sequence}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("acpi_video0")).unwrap();
        fs::create_dir_all(root.join("amdgpu_bl1")).unwrap();
        fs::write(root.join("acpi_video0/brightness"), "20\n").unwrap();
        fs::write(root.join("acpi_video0/max_brightness"), "100\n").unwrap();
        fs::write(root.join("acpi_video0/type"), "platform\n").unwrap();
        fs::write(root.join("amdgpu_bl1/brightness"), "120\n").unwrap();
        fs::write(root.join("amdgpu_bl1/max_brightness"), "255\n").unwrap();
        fs::write(root.join("amdgpu_bl1/type"), "raw\n").unwrap();
        root
    }

    #[test]
    fn prefers_raw_panel_backlight_and_reads_percentage() {
        let root = fixture();
        let device = discover_at(&root).unwrap();
        assert_eq!(device.name, "amdgpu_bl1");
        assert_eq!(device.percent(), 47);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn writes_percentage_as_a_bounded_kernel_value() {
        let root = fixture();
        let device = set_percent_at(&root, 50).unwrap();
        assert_eq!(device.current, 127);
        assert_eq!(fs::read_to_string(&device.brightness_path).unwrap(), "127");
        let device = set_percent_at(&root, 250).unwrap();
        assert_eq!(device.current, 255);
        assert_eq!(fs::read_to_string(&device.brightness_path).unwrap(), "255");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn injected_writer_updates_only_the_selected_backlight_file() {
        let root = fixture();
        let device = set_percent_with(
            &root,
            25,
            |path| path.exists(),
            |path, value| fs::write(path, value).map_err(|error| error.to_string()),
        ).unwrap();
        assert_eq!(device.name, "amdgpu_bl1");
        assert_eq!(device.current, 63);
        assert_eq!(fs::read_to_string(&device.brightness_path).unwrap(), "63");
        assert_eq!(fs::read_to_string(root.join("acpi_video0/brightness")).unwrap(), "20\n");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn brightnessctl_parser_requires_a_real_device_record() {
        assert_eq!(parse_brightnessctl_percent("intel_backlight,backlight,620,62%,1000\n"), Some(62));
        assert_eq!(parse_brightnessctl_percent(""), None);
        assert_eq!(parse_brightnessctl_percent("brightnessctl 0.5.1"), None);
        assert_eq!(parse_brightnessctl_percent("device,backlight,2,wat,100\n"), None);
    }

    #[test]
    fn rejects_invalid_or_missing_backlight_devices() {
        let root = fixture();
        fs::remove_file(root.join("amdgpu_bl1/max_brightness")).unwrap();
        fs::remove_file(root.join("acpi_video0/max_brightness")).unwrap();
        assert!(discover_at(&root).is_none());
        assert!(set_percent_at(&root, 30).is_err());
        let _ = fs::remove_dir_all(root);
    }
}
