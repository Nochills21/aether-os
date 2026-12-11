//! A fake `fwupdmgr` used only by the hardware self-test.
//!
//! It is never installed and never shipped: the test copies this binary into a
//! temporary folder as `fwupdmgr` (or `fwupdmgr.exe`), puts that folder first on
//! PATH for the test process, and removes it afterwards.
//!
//! Behaviour is chosen by `AETHER_FWUPD_MODE`:
//! - `ok` (default): version, one offered update, a successful write.
//! - `empty`: version, no offered updates.
//! - `fail`: version, one offered update, a refused write with exit code 3.
//! Every invocation is appended to `AETHER_FWUPD_LOG` when that is set.

use std::io::Write;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Ok(path) = std::env::var("AETHER_FWUPD_LOG") {
        if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(file, "{}", args.join(" "));
        }
    }
    let mode = std::env::var("AETHER_FWUPD_MODE").unwrap_or_else(|_| "ok".into());
    match args.first().map(String::as_str) {
        Some("--version") => println!("fwupd 1.9.99 (stub)"),
        Some("get-updates") => {
            if mode == "empty" {
                println!("No updates available");
            } else {
                println!("Devices with firmware updates:");
                println!("  UEFI dbx  (system firmware)  1.0 MB");
            }
        }
        Some("update") => match mode.as_str() {
            "fail" => {
                eprintln!("stub: the firmware write was refused");
                std::process::exit(3);
            }
            "empty" => println!("No updates available"),
            _ => {
                println!("Writing firmware...");
                println!("Successfully installed firmware");
            }
        },
        _ => {
            println!("fwupdmgr stub: usage: --version | get-updates | update");
            std::process::exit(2);
        }
    }
}
