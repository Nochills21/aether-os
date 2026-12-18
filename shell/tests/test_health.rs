//! Batch B4: System Health Linux readers against recorded fixtures.
//!
//! The fixtures are real file formats from `/proc`, `/sys` and fixed-argv
//! read-only tools. Nothing here touches the host's services.

use aether_shell::health::*;

const STAT: &str = include_str!("../../tests/fixtures/linux/proc_stat.txt");
const MEMINFO: &str = include_str!("../../tests/fixtures/linux/proc_meminfo.txt");
const LOADAVG: &str = include_str!("../../tests/fixtures/linux/proc_loadavg.txt");
const DF: &str = include_str!("../../tests/fixtures/linux/df_kP.txt");
const HWMON_NAME: &str = include_str!("../../tests/fixtures/linux/hwmon_coretemp_name.txt");
const HWMON_LABEL: &str = include_str!("../../tests/fixtures/linux/hwmon_coretemp_temp1_label.txt");
const HWMON_INPUT: &str = include_str!("../../tests/fixtures/linux/hwmon_coretemp_temp1_input.txt");
const BATTERY_CAPACITY: &str = include_str!("../../tests/fixtures/linux/power_supply_BAT0_capacity.txt");
const BATTERY_STATUS: &str = include_str!("../../tests/fixtures/linux/power_supply_BAT0_status.txt");
const DRM_DRIVER: &str = include_str!("../../tests/fixtures/linux/drm_card0_driver.txt");
const NET_ETH0: &str = include_str!("../../tests/fixtures/linux/net_eth0_operstate.txt");
const SYSTEMCTL_FAILED: &str = include_str!("../../tests/fixtures/linux/systemctl_failed.txt");
const JOURNAL: &str = include_str!("../../tests/fixtures/linux/journalctl_err.txt");
const ANALYZE: &str = include_str!("../../tests/fixtures/linux/systemd_analyze.txt");
const SMART: &str = include_str!("../../tests/fixtures/linux/smartctl_health.txt");

#[test]
fn proc_fixtures_give_cpu_memory_and_load() {
    let (idle, total) = parse_proc_stat(STAT).expect("cpu line");
    assert_eq!(idle, 8600);
    assert_eq!(total, 10120);
    let memory = parse_meminfo(MEMINFO).expect("meminfo");
    assert_eq!(memory.total, 8_000_000 * 1024);
    assert_eq!(memory.used, 4_000_000 * 1024);
    let load = parse_loadavg(LOADAVG).expect("loadavg");
    assert!((load.0 - 0.42).abs() < 0.001);
    assert!((load.1 - 0.35).abs() < 0.001);
    assert!((load.2 - 0.30).abs() < 0.001);
    assert!(parse_loadavg("garbage").is_none());
}

#[test]
fn df_fixture_gives_disks() {
    let disks = parse_df(DF);
    assert_eq!(disks.len(), 3);
    assert_eq!(disks[0].name, "/");
    assert_eq!(disks[0].total, 40_000_000 * 1024);
    assert!((disks[0].used_percent() - 30.0).abs() < 0.01);
}

#[test]
fn sys_fixtures_give_gpu_temperature_battery_and_network() {
    assert_eq!(parse_drm_driver(DRM_DRIVER).as_deref(), Some("i915"));
    let temp = parse_hwmon(HWMON_NAME, HWMON_LABEL, HWMON_INPUT).expect("temperature");
    assert_eq!(temp.label, "Package id 0");
    assert!((temp.celsius - 45.0).abs() < 0.01);
    let battery = parse_power_supply("BAT0", BATTERY_CAPACITY, BATTERY_STATUS).expect("battery");
    assert_eq!(battery.percent, 82.0);
    assert_eq!(battery.status, "Discharging");
    let net = parse_operstate("eth0", NET_ETH0).expect("network");
    assert_eq!(net.state, "up");
}

#[test]
fn tool_fixtures_give_units_errors_boot_and_smart() {
    let units = parse_failed_units(SYSTEMCTL_FAILED);
    assert_eq!(units.len(), 1);
    assert!(units[0].contains("bluetooth.service"));
    let errors = parse_journal_errors(JOURNAL);
    assert_eq!(errors.len(), 2);
    let boot = parse_systemd_analyze(ANALYZE).expect("boot");
    assert_eq!(boot.firmware_ms, Some(2345));
    assert_eq!(boot.loader_ms, Some(1234));
    assert_eq!(boot.kernel_ms, Some(3456));
    assert_eq!(boot.userspace_ms, Some(8901));
    assert_eq!(boot.total_ms, Some(15936));
    let smart = parse_smartctl("/dev/sda", SMART).expect("smart");
    assert_eq!(smart.passed, Some(true));
    assert!(parse_smartctl("/dev/sda", "no health line").is_none());
}

#[test]
fn missing_values_stay_empty_and_history_is_bounded() {
    let empty = Sample::empty(None);
    assert!(empty.gpus.is_empty());
    assert!(empty.temperatures.is_empty());
    assert!(empty.battery.is_none());
    assert!(empty.smart.is_empty());
    assert!(empty.boot.is_none());
    assert!(empty.failed_units.is_empty());
    assert!(empty.recent_errors.is_empty());
    assert!(empty.network.is_empty());
    let mut health = Health::new();
    for _ in 0..200 {
        health.ingest(Sample::empty(None));
    }
    assert_eq!(health.samples().len(), 180);
}

#[test]
fn sampling_runs_only_while_the_surface_is_open() {
    let mut health = Health::new();
    assert!(!health.is_active());
    assert!(!health.refresh(true));
    assert!(health.samples().is_empty());
    health.set_active(true);
    assert!(health.is_active());
    health.set_active(false);
    assert!(!health.refresh(true));
}
