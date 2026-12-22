//! The Wayland compositor behind the desktop.
//!
//! AetherOS runs the shell under labwc, a stacking wlroots compositor, so other
//! applications get real windows and libinput settings can be changed while the
//! desktop runs. cage is the fallback when labwc cannot start. This module is
//! the only place that knows either name:
//!
//! - `input_config` turns the person's mouse and touchpad choices into labwc's
//!   `rc.xml`, and `apply_input` writes it and asks labwc to reload.
//! - `parse_outputs` reads `wlr-randr --json`; `auto_scale` picks an interface
//!   scale from the panel's pixel density; `set_output` changes scale, mode or
//!   rotation through the wlr-output-management protocol.
//!
//! Every function that touches the system returns what happened in words, so
//! Settings can show the real result instead of assuming success.

use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Labwc,
    Cage,
    /// A developer host (Windows, or a Linux desktop running the shell in a
    /// window). Input and output settings belong to that host.
    Other,
}

pub fn detect() -> Kind {
    if std::env::var_os("LABWC_PID").is_some() {
        Kind::Labwc
    } else if std::env::var("AETHER_COMPOSITOR").map(|v| v == "cage").unwrap_or(false) {
        Kind::Cage
    } else {
        Kind::Other
    }
}

/// Mouse and touchpad settings in compositor terms.
#[derive(Clone, Debug, PartialEq)]
pub struct Input {
    pub speed: f32,
    pub flat: bool,
    pub natural_scroll: bool,
    pub tap_to_click: bool,
    pub disable_while_typing: bool,
    pub scroll_factor: f32,
    pub left_handed: bool,
    pub cursor_size: u32,
    /// Space other windows leave free for the shell's panel and dock, in
    /// logical pixels: top, right, bottom, left.
    pub margin: [u32; 4],
}

fn yes(on: bool) -> &'static str {
    if on {
        "yes"
    } else {
        "no"
    }
}

/// labwc's rc.xml. The shell window has no title bar, stays below other
/// windows and is left out of the window switcher; other applications get
/// Aether-styled title bars and the shortcuts listed in Settings.
pub fn input_config(input: &Input) -> String {
    let accel = if input.flat { "flat" } else { "adaptive" };
    let device = |category: &str, touchpad: bool| {
        let mut s = format!("    <device category=\"{category}\">\n");
        s += &format!("      <pointerSpeed>{:.2}</pointerSpeed>\n", input.speed.clamp(-1.0, 1.0));
        s += &format!("      <accelProfile>{accel}</accelProfile>\n");
        s += &format!("      <naturalScroll>{}</naturalScroll>\n", yes(input.natural_scroll));
        s += &format!("      <leftHanded>{}</leftHanded>\n", yes(input.left_handed));
        s += &format!("      <scrollFactor>{:.2}</scrollFactor>\n", input.scroll_factor.clamp(0.25, 4.0));
        if touchpad {
            s += &format!("      <tap>{}</tap>\n", yes(input.tap_to_click));
            s += "      <tapButtonMap>lrm</tapButtonMap>\n      <tapAndDrag>yes</tapAndDrag>\n";
            s += &format!("      <disableWhileTyping>{}</disableWhileTyping>\n", yes(input.disable_while_typing));
            s += "      <clickMethod>clickfinger</clickMethod>\n      <scrollMethod>twofinger</scrollMethod>\n";
        }
        s += "    </device>\n";
        s
    };
    let xml = String::from(
        "<?xml version=\"1.0\"?>\n\
<!-- Written by the Aether shell when mouse or touchpad settings change. -->\n\
<labwc_config>\n\
  <core>\n    <decoration>server</decoration>\n    <gap>0</gap>\n  </core>\n\
  <theme>\n    <name>Aether</name>\n    <cornerRadius>10</cornerRadius>\n\
    <font place=\"ActiveWindow\"><name>IBM Plex Sans</name><size>11</size><weight>bold</weight></font>\n\
    <font place=\"InactiveWindow\"><name>IBM Plex Sans</name><size>11</size><weight>normal</weight></font>\n\
    <font place=\"MenuItem\"><name>IBM Plex Sans</name><size>11</size></font>\n\
    <font place=\"OnScreenDisplay\"><name>IBM Plex Sans</name><size>11</size></font>\n\
  </theme>\n\
  <windowSwitcher show=\"yes\" preview=\"yes\" outlines=\"yes\" />\n\
  <keyboard>\n\
    <keybind key=\"A-Tab\"><action name=\"NextWindow\" /></keybind>\n\
    <keybind key=\"A-S-Tab\"><action name=\"PreviousWindow\" /></keybind>\n\
    <keybind key=\"A-F4\"><action name=\"Close\" /></keybind>\n\
    <keybind key=\"W-Up\"><action name=\"ToggleMaximize\" /></keybind>\n\
    <keybind key=\"W-Left\"><action name=\"SnapToEdge\" direction=\"left\" /></keybind>\n\
    <keybind key=\"W-Right\"><action name=\"SnapToEdge\" direction=\"right\" /></keybind>\n\
    <keybind key=\"W-Down\"><action name=\"Iconify\" /></keybind>\n\
    <keybind key=\"W-d\"><action name=\"ToggleShowDesktop\" /></keybind>\n\
    <keybind key=\"F11\"><action name=\"ToggleFullscreen\" /></keybind>\n\
    <keybind key=\"Super_L\" onRelease=\"yes\">{SHELL_FOCUS}<action name=\"Execute\" command=\"aether-shell --request launcher\" /></keybind>\n\
    <keybind key=\"W-a\">{SHELL_FOCUS}<action name=\"Execute\" command=\"aether-shell --request launcher\" /></keybind>\n\
    <keybind key=\"W-l\">{SHELL_FOCUS}<action name=\"Execute\" command=\"aether-shell --request lock\" /></keybind>\n\
    <keybind key=\"W-s\">{SHELL_FOCUS}<action name=\"Execute\" command=\"aether-shell --request control\" /></keybind>\n\
  </keyboard>\n\
  <mouse>\n    <default />\n  </mouse>\n\
  <windowRules>\n\
    <windowRule identifier=\"aether-shell\" serverDecoration=\"no\" skipTaskbar=\"yes\" skipWindowSwitcher=\"yes\" fixedPosition=\"yes\">\n\
      <action name=\"ToggleAlwaysOnBottom\" />\n\
    </windowRule>\n\
  </windowRules>\n\
  <libinput>\n",
    );
    let xml = xml.replace(
        "{SHELL_FOCUS}",
        "<action name=\"ForEach\"><query identifier=\"aether-shell\" /><then><action name=\"Focus\" /></then></action>",
    );
    let [top, right, bottom, left] = input.margin;
    let mut xml = xml.replacen("<libinput>\n", &format!("<margin top=\"{top}\" right=\"{right}\" bottom=\"{bottom}\" left=\"{left}\" />\n<libinput>\n"), 1);
    xml += &device("touchpad", true);
    xml += &device("non-touch", false);
    xml += "  </libinput>\n</labwc_config>\n";
    xml
}

/// labwc's `environment` file: cursor theme and size. labwc re-reads it on
/// reconfigure, so a new cursor size takes effect without signing out.
pub fn environment_file(input: &Input) -> String {
    format!(
        "# Written by the Aether shell.\nXCURSOR_THEME=Adwaita\nXCURSOR_SIZE={}\nMOZ_ENABLE_WAYLAND=1\nQT_QPA_PLATFORM=wayland;xcb\nGDK_BACKEND=wayland,x11\n",
        input.cursor_size
    )
}

pub fn labwc_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("labwc")
}

/// labwc reads the first config directory it finds, so the user directory
/// must hold the whole set. The theme lives in the system directory and is
/// found through XDG_DATA_DIRS, so only these two files are written.
pub fn write_input(dir: &Path, input: &Input) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    for (name, body) in [("rc.xml", input_config(input)), ("environment", environment_file(input))] {
        let path = dir.join(name);
        let temp = dir.join(format!(".{name}.tmp"));
        std::fs::write(&temp, body).map_err(|e| format!("cannot write {}: {e}", temp.display()))?;
        std::fs::rename(&temp, &path).map_err(|e| format!("cannot replace {}: {e}", path.display()))?;
    }
    // The autostart file must stay next to rc.xml, or labwc would stop
    // starting the session helpers once a user directory exists.
    let autostart = dir.join("autostart");
    if !autostart.exists() {
        if let Ok(system) = std::fs::read_to_string("/etc/xdg/labwc/autostart") {
            let _ = std::fs::write(&autostart, system);
        }
    }
    Ok(())
}

/// Write the settings and ask the running compositor to apply them.
pub fn apply_input(input: &Input) -> Result<String, String> {
    match detect() {
        Kind::Labwc => {
            write_input(&labwc_dir(), input)?;
            let status = Command::new("labwc")
                .arg("--reconfigure")
                .status()
                .map_err(|e| format!("could not run labwc --reconfigure: {e}"))?;
            if status.success() {
                Ok("Applied.".into())
            } else {
                Err(format!("labwc refused to reload ({status})"))
            }
        }
        Kind::Cage => Err("This session runs the fallback compositor, which has no pointer settings. Saved for the next session.".into()),
        Kind::Other => Err("Pointer settings belong to the host system here. Saved for AetherOS.".into()),
    }
}

/// One display as wlr-randr reports it.
#[derive(Clone, Debug, PartialEq)]
pub struct Output {
    pub name: String,
    pub description: String,
    pub enabled: bool,
    /// Physical size in millimetres; 0 when the display does not say.
    pub mm: (u32, u32),
    pub modes: Vec<Mode>,
    pub scale: f32,
    pub transform: String,
    pub position: (i32, i32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mode {
    pub width: u32,
    pub height: u32,
    pub refresh: f32,
    pub preferred: bool,
    pub current: bool,
}

impl Output {
    pub fn current_mode(&self) -> Option<&Mode> {
        self.modes.iter().find(|m| m.current).or_else(|| self.modes.iter().find(|m| m.preferred)).or(self.modes.first())
    }

    /// Distinct resolutions, largest first, each at its best refresh rate.
    pub fn resolutions(&self) -> Vec<(u32, u32)> {
        let mut list: Vec<(u32, u32)> = Vec::new();
        for mode in &self.modes {
            if !list.contains(&(mode.width, mode.height)) {
                list.push((mode.width, mode.height));
            }
        }
        list.sort_by(|a, b| (b.0 * b.1).cmp(&(a.0 * a.1)));
        list
    }

    pub fn refresh_rates(&self, width: u32, height: u32) -> Vec<f32> {
        let mut rates: Vec<f32> = self.modes.iter().filter(|m| m.width == width && m.height == height).map(|m| m.refresh).collect();
        rates.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
        rates.dedup_by(|a, b| (*a - *b).abs() < 0.5);
        rates
    }

    pub fn dpi(&self) -> Option<f32> {
        let mode = self.current_mode()?;
        if self.mm.0 < 50 || self.mm.1 < 30 {
            return None; // projectors and virtual displays report 0 or nonsense
        }
        Some(mode.width as f32 / (self.mm.0 as f32 / 25.4))
    }
}

/// The automatic interface scale for a panel.
///
/// Density gives the scale the panel would like; the logical resolution sets
/// the ceiling. The largest density step is chosen whose logical canvas still
/// holds the whole desktop (at least `redesign::MIN_LOGICAL_W` x
/// `redesign::MIN_LOGICAL_H`). That keeps a 1920x1080 laptop with a ~161 dpi
/// panel at 125% instead of the old 150%, which clipped the desktop, and keeps
/// 1366x768 panels at 100%. Unknown density or mode means 100%.
pub fn auto_scale(output: &Output) -> f32 {
    let Some(dpi) = output.dpi() else { return 1.0 };
    let Some(mode) = output.current_mode() else { return 1.0 };
    let density = match dpi {
        d if d < 125.0 => 1.0,
        d if d < 150.0 => 1.25,
        d if d < 165.0 => 1.5,
        d if d < 185.0 => 1.75,
        _ => 2.0,
    };
    const STEPS: [f32; 5] = [2.0, 1.75, 1.5, 1.25, 1.0];
    for step in STEPS {
        if step > density + 0.001 {
            continue;
        }
        let logical_w = mode.width as f32 / step;
        let logical_h = mode.height as f32 / step;
        if logical_w >= crate::redesign::MIN_LOGICAL_W && logical_h >= crate::redesign::MIN_LOGICAL_H {
            return step;
        }
    }
    1.0
}

/// Parse `wlr-randr --json`. Unknown keys are ignored; a missing key takes a
/// neutral value instead of failing the whole list.
pub fn parse_outputs(json: &str) -> Result<Vec<Output>, String> {
    let value: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("wlr-randr: {e}"))?;
    let list = value.as_array().ok_or("wlr-randr: expected a list of outputs")?;
    let mut outputs = Vec::new();
    for item in list {
        let name = item["name"].as_str().unwrap_or_default().to_string();
        if name.is_empty() {
            continue;
        }
        let modes = item["modes"]
            .as_array()
            .map(|modes| {
                modes
                    .iter()
                    .map(|m| Mode {
                        width: m["width"].as_u64().unwrap_or(0) as u32,
                        height: m["height"].as_u64().unwrap_or(0) as u32,
                        refresh: m["refresh"].as_f64().unwrap_or(0.0) as f32,
                        preferred: m["preferred"].as_bool().unwrap_or(false),
                        current: m["current"].as_bool().unwrap_or(false),
                    })
                    .filter(|m| m.width > 0 && m.height > 0)
                    .collect()
            })
            .unwrap_or_default();
        outputs.push(Output {
            description: item["description"].as_str().unwrap_or(&name).to_string(),
            name,
            enabled: item["enabled"].as_bool().unwrap_or(true),
            mm: (
                item["physical_size"]["width"].as_u64().unwrap_or(0) as u32,
                item["physical_size"]["height"].as_u64().unwrap_or(0) as u32,
            ),
            modes,
            scale: item["scale"].as_f64().unwrap_or(1.0) as f32,
            transform: item["transform"].as_str().unwrap_or("normal").to_string(),
            position: (item["position"]["x"].as_i64().unwrap_or(0) as i32, item["position"]["y"].as_i64().unwrap_or(0) as i32),
        });
    }
    Ok(outputs)
}

/// The displays connected now, or why they cannot be listed.
pub fn outputs() -> Result<Vec<Output>, String> {
    if detect() == Kind::Other {
        return Err("Display settings belong to the host system here.".into());
    }
    let out = Command::new("wlr-randr")
        .arg("--json")
        .output()
        .map_err(|e| format!("wlr-randr is not available: {e}"))?;
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if why.is_empty() { "The compositor did not list its displays.".into() } else { why });
    }
    parse_outputs(&String::from_utf8_lossy(&out.stdout))
}

/// A change to one display.
#[derive(Clone, Debug, PartialEq)]
pub enum OutputChange {
    Scale(f32),
    Mode { width: u32, height: u32, refresh: Option<f32> },
    Transform(String),
    Position(i32, i32),
    Enabled(bool),
}

pub fn change_args(name: &str, change: &OutputChange) -> Vec<String> {
    let mut args = vec!["--output".to_string(), name.to_string()];
    match change {
        OutputChange::Scale(s) => args.extend(["--scale".into(), format!("{s}")]),
        OutputChange::Mode { width, height, refresh } => {
            args.push("--mode".into());
            args.push(match refresh {
                Some(r) => format!("{width}x{height}@{r:.3}Hz"),
                None => format!("{width}x{height}"),
            });
        }
        OutputChange::Transform(t) => args.extend(["--transform".into(), t.clone()]),
        OutputChange::Position(x, y) => args.extend(["--pos".into(), format!("{x},{y}")]),
        OutputChange::Enabled(on) => args.push(if *on { "--on".into() } else { "--off".into() }),
    }
    args
}

pub fn set_output(name: &str, change: &OutputChange) -> Result<(), String> {
    if detect() == Kind::Other {
        return Err("Display settings belong to the host system here.".into());
    }
    let out = Command::new("wlr-randr")
        .args(change_args(name, change))
        .output()
        .map_err(|e| format!("wlr-randr is not available: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        let why = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if why.is_empty() { format!("{name} refused the change") } else { why })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"[{"name":"eDP-1","description":"Samsung Display Corp. 0x4193","make":"Samsung","model":"0x4193","serial":"","physical_size":{"width":302,"height":189},"enabled":true,"modes":[{"width":2880,"height":1800,"refresh":120.0,"preferred":true,"current":true},{"width":2880,"height":1800,"refresh":60.0,"preferred":false,"current":false},{"width":1920,"height":1200,"refresh":60.0,"preferred":false,"current":false}],"position":{"x":0,"y":0},"transform":"normal","scale":1.0,"adaptive_sync":false},
    {"name":"Virtual-1","description":"VMware","physical_size":{"width":0,"height":0},"enabled":true,"modes":[{"width":1280,"height":800,"refresh":60.0,"preferred":true,"current":true}],"position":{"x":0,"y":0},"transform":"normal","scale":1.0}]"#;

    fn input() -> Input {
        Input { speed: 0.3, flat: false, natural_scroll: true, tap_to_click: true, disable_while_typing: true, scroll_factor: 1.5, left_handed: false, cursor_size: 32, margin: [48, 0, 76, 0] }
    }

    #[test]
    fn outputs_parse_with_modes_and_size() {
        let outputs = parse_outputs(SAMPLE).unwrap();
        assert_eq!(outputs.len(), 2);
        assert_eq!(outputs[0].mm, (302, 189));
        assert_eq!(outputs[0].resolutions(), vec![(2880, 1800), (1920, 1200)]);
        assert_eq!(outputs[0].refresh_rates(2880, 1800), vec![120.0, 60.0]);
    }

    #[test]
    fn auto_scale_follows_density() {
        let outputs = parse_outputs(SAMPLE).unwrap();
        assert_eq!(auto_scale(&outputs[0]), 2.0); // ~242 dpi
        assert_eq!(auto_scale(&outputs[1]), 1.0); // unknown size
        let mut fhd = outputs[0].clone();
        fhd.modes = vec![Mode { width: 1920, height: 1200, refresh: 60.0, preferred: true, current: true }];
        assert_eq!(auto_scale(&fhd), 1.5); // ~161 dpi
        let mut desk = fhd.clone();
        desk.mm = (527, 296);
        desk.modes[0].width = 1920;
        assert_eq!(auto_scale(&desk), 1.0); // 24-inch 1080p
    }

    fn panel(mode: (u32, u32), mm: (u32, u32)) -> Output {
        Output {
            description: "test".into(),
            name: "TEST-1".into(),
            enabled: true,
            mm,
            modes: vec![Mode { width: mode.0, height: mode.1, refresh: 60.0, preferred: true, current: true }],
            scale: 1.0,
            transform: "normal".into(),
            position: (0, 0),
        }
    }

    #[test]
    fn auto_scale_1080p_laptop_uses_125_and_fits() {
        // 15.6-inch 1920x1080 panel (~142 dpi is below 150, so use a 14-inch
        // 1920x1080 panel at ~161 dpi to exercise the old 150% path).
        let out = panel((1920, 1080), (302, 170));
        assert!((out.dpi().unwrap() - 161.5).abs() < 2.0);
        assert_eq!(auto_scale(&out), 1.25);
        let scale = auto_scale(&out);
        assert!(1920.0 / scale >= 1280.0 && 1080.0 / scale >= 800.0);
    }

    #[test]
    fn auto_scale_1366x768_high_density_stays_at_100() {
        let out = panel((1366, 768), (215, 121));
        assert!(out.dpi().unwrap() > 160.0);
        assert_eq!(auto_scale(&out), 1.0);
    }

    #[test]
    fn auto_scale_1920x1200_laptop_uses_150() {
        let out = panel((1920, 1200), (302, 189));
        assert_eq!(auto_scale(&out), 1.5);
        assert_eq!(1920.0 / 1.5, 1280.0);
        assert_eq!(1200.0 / 1.5, 800.0);
    }

    #[test]
    fn auto_scale_2560x1440_high_density_uses_175() {
        let out = panel((2560, 1440), (269, 151)); // ~242 dpi
        assert_eq!(auto_scale(&out), 1.75);
        assert!(2560.0 / 1.75 >= 1280.0 && 1440.0 / 1.75 >= 800.0);
    }

    #[test]
    fn auto_scale_2560x1600_uses_200_with_full_logical_canvas() {
        let out = panel((2560, 1600), (302, 189));
        assert!(out.dpi().unwrap() >= 215.0);
        assert_eq!(auto_scale(&out), 2.0);
        assert_eq!(2560.0 / 2.0, 1280.0);
        assert_eq!(1600.0 / 2.0, 800.0);
    }

    #[test]
    fn auto_scale_4k_caps_at_200() {
        let out = panel((3840, 2160), (527, 296)); // 24-inch 4K, ~185 dpi
        assert_eq!(auto_scale(&out), 2.0);
        let hidpi = panel((3840, 2160), (300, 170)); // very high density
        assert_eq!(auto_scale(&hidpi), 2.0);
    }

    #[test]
    fn auto_scale_unknown_density_or_mode_is_100() {
        let mut out = panel((1920, 1080), (302, 170));
        out.mm = (0, 0);
        assert_eq!(auto_scale(&out), 1.0);
        let mut no_mode = panel((1920, 1080), (302, 170));
        no_mode.modes.clear();
        assert_eq!(auto_scale(&no_mode), 1.0);
    }

    #[test]
    fn rc_xml_carries_every_pointer_setting() {
        let xml = input_config(&input());
        assert!(xml.contains("<margin top=\"48\" right=\"0\" bottom=\"76\" left=\"0\" />"));
        assert!(xml.contains("command=\"aether-shell --request launcher\""));
        assert!(!xml.contains("{SHELL_FOCUS}"));

        let xml = input_config(&input());
        assert!(xml.contains("<pointerSpeed>0.30</pointerSpeed>"));
        assert!(xml.contains("<naturalScroll>yes</naturalScroll>"));
        assert!(xml.contains("<tap>yes</tap>"));
        assert!(xml.contains("<scrollFactor>1.50</scrollFactor>"));
        assert!(xml.contains("<accelProfile>adaptive</accelProfile>"));
        assert!(xml.contains("identifier=\"aether-shell\""));
        assert_eq!(xml.matches("<labwc_config>").count(), 1);
        assert!(environment_file(&input()).contains("XCURSOR_SIZE=32"));
    }

    #[test]
    fn output_changes_become_wlr_randr_arguments() {
        assert_eq!(change_args("eDP-1", &OutputChange::Scale(1.5)), vec!["--output", "eDP-1", "--scale", "1.5"]);
        assert_eq!(
            change_args("eDP-1", &OutputChange::Mode { width: 1920, height: 1200, refresh: Some(60.0) }),
            vec!["--output", "eDP-1", "--mode", "1920x1200@60.000Hz"]
        );
        assert_eq!(change_args("HDMI-A-1", &OutputChange::Transform("90".into()))[3], "90");
    }

    #[test]
    fn write_input_keeps_files_whole() {
        let dir = std::env::temp_dir().join(format!("aether-labwc-test-{}", std::process::id()));
        write_input(&dir, &input()).unwrap();
        let xml = std::fs::read_to_string(dir.join("rc.xml")).unwrap();
        assert!(xml.ends_with("</labwc_config>\n"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
