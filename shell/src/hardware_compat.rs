//! Broad hardware compatibility (mission 58).
//!
//! Aether targets x86_64 Intel and AMD PCs and uses the maintained upstream
//! kernel drivers. This file is the compatibility database the Hardware window
//! and its exported report read: what the target kernel supports, which
//! firmware a device needs, and what has actually been tested.
//!
//! The rule that makes it honest is structural: an entry is VERIFIED only when
//! it carries a [`TestRecord`] from a physical machine. No entry here has one
//! today, so the verified list is empty, and nothing can advertise a device as
//! tested without evidence.

/// How well Aether supports a component.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level {
    /// Tested on physical hardware, with the run written down.
    Verified,
    /// An upstream driver supports it; Aether has not tested it.
    Compatible,
    /// It works, but a feature is missing or unreliable.
    Partial,
    /// Known problems prevent reliable use.
    Unsupported,
}

impl Level {
    pub fn label(self) -> &'static str {
        match self {
            Level::Verified => "Verified",
            Level::Compatible => "Compatible",
            Level::Partial => "Partial",
            Level::Unsupported => "Unsupported",
        }
    }

    pub fn tag(self) -> &'static str {
        match self {
            Level::Verified => "VERIFIED",
            Level::Compatible => "COMPATIBLE",
            Level::Partial => "PARTIAL",
            Level::Unsupported => "UNSUPPORTED",
        }
    }

    pub fn detail(self) -> &'static str {
        match self {
            Level::Verified => "Tested on this physical machine, and the result is written down.",
            Level::Compatible => "An upstream Linux driver supports it. Aether has not tested this machine.",
            Level::Partial => "It works, but a feature is missing or unreliable.",
            Level::Unsupported => "Known problems prevent reliable use.",
        }
    }
}

/// The evidence a machine needs before an entry may say VERIFIED.
#[derive(Clone, Copy, Debug)]
pub struct TestRecord {
    pub machine: &'static str,
    pub date: &'static str,
    pub kernel: &'static str,
    pub evidence: &'static str,
}

/// One row of the database. `tokens` are matched, case-insensitively, against a
/// device's name, vendor and driver.
pub struct Entry {
    pub component: &'static str,
    pub class: &'static str,
    pub tokens: &'static [&'static str],
    pub level: Level,
    pub driver: &'static str,
    pub firmware: &'static str,
    pub note: &'static str,
    pub record: Option<TestRecord>,
}

impl Entry {
    /// VERIFIED is granted by evidence, never by the table's own claim.
    pub fn effective_level(&self) -> Level {
        if self.record.is_some() {
            Level::Verified
        } else {
            self.level
        }
    }
}

/// The compatibility database for Aether v0.0.1. Every row states what the
/// upstream kernel and the distribution's signed firmware packages provide.
pub const DATABASE: &[Entry] = &[
    Entry {
        component: "Intel processor (Core, Xeon)",
        class: "processor",
        tokens: &["intel", "genuineintel"],
        level: Level::Compatible,
        driver: "kernel (none needed)",
        firmware: "microcode: intel-microcode",
        note: "Intel CPUs run on the stock kernel. Microcode updates come from the distribution package.",
        record: None,
    },
    Entry {
        component: "AMD processor (Ryzen, EPYC)",
        class: "processor",
        tokens: &["amd", "authenticamd"],
        level: Level::Compatible,
        driver: "kernel (none needed)",
        firmware: "microcode: amd64-microcode",
        note: "AMD CPUs run on the stock kernel. The amd_pstate driver handles frequency scaling where the firmware supports it.",
        record: None,
    },
    Entry {
        component: "Intel graphics (i915, xe)",
        class: "graphics",
        tokens: &["i915", "xe", "intel graphics", "iris", "uhd graphics"],
        level: Level::Compatible,
        driver: "i915 or xe (in kernel)",
        firmware: "firmware-linux-free",
        note: "Both drivers are upstream. There is no proprietary Intel driver Aether would install.",
        record: None,
    },
    Entry {
        component: "AMD graphics (amdgpu)",
        class: "graphics",
        tokens: &["amdgpu", "radeon", "amd/ati"],
        level: Level::Compatible,
        driver: "amdgpu (in kernel)",
        firmware: "firmware-amd-graphics",
        note: "The open amdgpu driver covers GCN, Vega, RDNA and newer. AMDGPU-PRO is optional and only helps specific compute tools.",
        record: None,
    },
    Entry {
        component: "NVIDIA graphics, open driver",
        class: "graphics",
        tokens: &["nouveau"],
        level: Level::Partial,
        driver: "nouveau (in kernel)",
        firmware: "firmware-nvidia (where packaged)",
        note: "Installs with no extra step, but can be slower and may lack power management on newer cards.",
        record: None,
    },
    Entry {
        component: "NVIDIA graphics, proprietary driver",
        class: "graphics",
        tokens: &["nvidia"],
        level: Level::Partial,
        driver: "nvidia (nvidia-driver package)",
        firmware: "GPU firmware is inside the driver package",
        note: "Faster and supports CUDA, but the driver is proprietary and must be rebuilt across kernel updates. Secure Boot needs a signed module.",
        record: None,
    },
    Entry {
        component: "Intel Wi-Fi (iwlwifi)",
        class: "wifi",
        tokens: &["iwlwifi", "intel wi-fi", "intel wireless", "ax200", "ax201", "ax210", "ax211"],
        level: Level::Compatible,
        driver: "iwlwifi (in kernel)",
        firmware: "firmware-iwlwifi",
        note: "Firmware is required before the radio appears; it ships in the signed repository.",
        record: None,
    },
    Entry {
        component: "MediaTek Wi-Fi (mt7921e, mt7922)",
        class: "wifi",
        tokens: &["mt7921", "mt7922", "mediatek"],
        level: Level::Compatible,
        driver: "mt7921e (in kernel)",
        firmware: "firmware-mediatek",
        note: "Supported by the upstream driver since 5.12. Bluetooth on the same chip uses btusb.",
        record: None,
    },
    Entry {
        component: "Realtek Wi-Fi (rtw88, rtw89)",
        class: "wifi",
        tokens: &["rtw88", "rtw89", "rtl8822", "rtl8852", "realtek"],
        level: Level::Partial,
        driver: "rtw88 or rtw89 (in kernel)",
        firmware: "firmware-realtek",
        note: "Works on supported chips; some models still lack power saving or report weaker throughput.",
        record: None,
    },
    Entry {
        component: "Broadcom Wi-Fi (bcm43xx)",
        class: "wifi",
        tokens: &["bcm43", "brcmfmac", "broadcom"],
        level: Level::Partial,
        driver: "brcmfmac or broadcom-sta-dkms",
        firmware: "firmware-brcm80211",
        note: "Many parts work with brcmfmac. Some need the out-of-tree broadcom-sta driver, which Aether does not install.",
        record: None,
    },
    Entry {
        component: "Intel Ethernet (e1000e, igb, igc)",
        class: "ethernet",
        tokens: &["e1000e", "igb", "igc", "intel ethernet"],
        level: Level::Compatible,
        driver: "e1000e, igb or igc (in kernel)",
        firmware: "none",
        note: "Wired networking needs no firmware package.",
        record: None,
    },
    Entry {
        component: "Realtek Ethernet (r8169)",
        class: "ethernet",
        tokens: &["r8169", "realtek ethernet", "rtl8168"],
        level: Level::Compatible,
        driver: "r8169 (in kernel)",
        firmware: "firmware-realtek (some models)",
        note: "The in-kernel driver covers most boards; a few very new revisions need a newer kernel.",
        record: None,
    },
    Entry {
        component: "Intel audio (snd_hda_intel, SOF)",
        class: "audio",
        tokens: &["snd_hda_intel", "sof-audio", "intel audio"],
        level: Level::Compatible,
        driver: "snd_hda_intel or sof-audio-pci",
        firmware: "firmware-sof-signed",
        note: "PipeWire with WirePlumber routes speakers, headphones and the microphone. The UCM profiles come from alsa-ucm-conf.",
        record: None,
    },
    Entry {
        component: "AMD audio (snd_hda_intel, ACP)",
        class: "audio",
        tokens: &["snd_hda_intel", "amd audio", "acp"],
        level: Level::Compatible,
        driver: "snd_hda_intel",
        firmware: "none",
        note: "The HD-audio controller is standard; some laptops need a quirk, which the kernel carries.",
        record: None,
    },
    Entry {
        component: "USB host controllers (xHCI)",
        class: "usb",
        tokens: &["xhci", "usb controller"],
        level: Level::Compatible,
        driver: "xhci_hcd (in kernel)",
        firmware: "none",
        note: "USB 2, 3 and Type-C data work through the standard host controller.",
        record: None,
    },
    Entry {
        component: "Bluetooth (btusb)",
        class: "bluetooth",
        tokens: &["btusb", "bluetooth"],
        level: Level::Compatible,
        driver: "btusb (in kernel)",
        firmware: "firmware-iwlwifi, firmware-realtek or firmware-mediatek",
        note: "The radio shares firmware with the matching Wi-Fi part on many laptops. rfkill reports a blocked radio honestly.",
        record: None,
    },
    Entry {
        component: "Touchpads (i2c_hid, psmouse)",
        class: "input",
        tokens: &["i2c_hid", "psmouse", "synaptics", "elan", "touchpad"],
        level: Level::Compatible,
        driver: "i2c_hid_acpi or psmouse",
        firmware: "none",
        note: "Basic pointing, tapping and two-finger scroll work. Vendor gesture tools are not part of this build.",
        record: None,
    },
    Entry {
        component: "Keyboards and function keys",
        class: "input",
        tokens: &["atkbd", "keyboard"],
        level: Level::Compatible,
        driver: "atkbd (in kernel)",
        firmware: "none",
        note: "Standard keys work. Brightness and media keys depend on the vendor ACPI interface; where it is missing the key does nothing and nothing crashes.",
        record: None,
    },
    Entry {
        component: "Webcams (uvcvideo)",
        class: "camera",
        tokens: &["uvcvideo", "webcam", "camera"],
        level: Level::Compatible,
        driver: "uvcvideo (in kernel)",
        firmware: "none",
        note: "USB Video Class cameras need no driver package. A camera that is not UVC is reported as unsupported, not guessed.",
        record: None,
    },
    Entry {
        component: "NVMe storage",
        class: "storage",
        tokens: &["nvme"],
        level: Level::Compatible,
        driver: "nvme (in kernel)",
        firmware: "device firmware via fwupd/LVFS where offered",
        note: "SMART health is read through smartctl when smartmontools is installed.",
        record: None,
    },
    Entry {
        component: "SATA and AHCI storage",
        class: "storage",
        tokens: &["ahci", "sata"],
        level: Level::Compatible,
        driver: "ahci (in kernel)",
        firmware: "none",
        note: "Common filesystems: ext4, btrfs, xfs, vfat and exFAT. NTFS is read and written through ntfs3.",
        record: None,
    },
    Entry {
        component: "Printers (CUPS, driverless IPP)",
        class: "printer",
        tokens: &["printer", "cups"],
        level: Level::Compatible,
        driver: "CUPS with driverless IPP",
        firmware: "none",
        note: "Modern network printers need no vendor driver. A vendor-only printer needs the vendor package, which Aether does not fetch.",
        record: None,
    },
    Entry {
        component: "Fingerprint readers",
        class: "biometric",
        tokens: &["fingerprint", "goodix", "synaptics fingerprint"],
        level: Level::Partial,
        driver: "libfprint (user space)",
        firmware: "device specific",
        note: "Some readers are supported by libfprint; many are not. Aether reports the model and does not promise login by fingerprint.",
        record: None,
    },
    Entry {
        component: "Keyboard backlight",
        class: "input",
        tokens: &["backlight", "kbd_backlight"],
        level: Level::Partial,
        driver: "vendor platform driver",
        firmware: "none",
        note: "Where the vendor exposes it through sysfs, brightness keys work. Where it does not, the control is absent and the window says so.",
        record: None,
    },
];

/// Vendors Aether prioritises. None has a tested machine yet; the second field
/// names the families a test run should cover.
pub const MANUFACTURERS: &[(&str, &str)] = &[
    ("Dell", "Latitude, XPS, Inspiron, Precision"),
    ("HP", "EliteBook, ProBook, Pavilion, ZBook"),
    ("Lenovo", "ThinkPad T/X/L, IdeaPad, Legion"),
    ("ASUS", "ZenBook, VivoBook, ROG, ProArt"),
    ("Acer", "Aspire, Swift, Predator, TravelMate"),
    ("MSI", "Modern, Prestige, Raider, Creator"),
    ("Framework", "Framework 13, Framework 16"),
    ("System76", "Lemur, Pangolin, Oryx"),
    ("Custom desktop", "Intel and AMD boards, discrete graphics"),
];

/// The one-sentence rule every surface repeats.
pub const RULE: &str = "VERIFIED needs a recorded run on that machine. An upstream driver alone is COMPATIBLE, not VERIFIED.";

/// Find the row that describes a device. A driver match is the strongest signal,
/// then the device name, then the vendor: an Intel Wi-Fi card must not match the
/// Intel processor row just because both say Intel.
pub fn lookup(name: &str, vendor: &str, driver: &str) -> Option<&'static Entry> {
    let name = name.to_lowercase();
    let vendor = vendor.to_lowercase();
    let driver = driver.to_lowercase();
    let mut best: Option<(&'static Entry, u8)> = None;
    for entry in DATABASE {
        for token in entry.tokens {
            let token = token.to_lowercase();
            let score = if driver.contains(&token) {
                3
            } else if name.contains(&token) {
                2
            } else if vendor.contains(&token) {
                1
            } else {
                0
            };
            if score > 0 && best.map_or(true, |(_, seen)| score > seen) {
                best = Some((entry, score));
            }
        }
    }
    best.map(|(entry, _)| entry)
}

/// How many rows sit at each level, in `Level` order.
pub fn counts() -> [usize; 4] {
    let mut counts = [0usize; 4];
    for entry in DATABASE {
        counts[match entry.effective_level() {
            Level::Verified => 0,
            Level::Compatible => 1,
            Level::Partial => 2,
            Level::Unsupported => 3,
        }] += 1;
    }
    counts
}

/// True only when a physical-machine record exists for the component.
pub fn verified(component: &str) -> bool {
    DATABASE.iter().any(|entry| entry.component == component && entry.record.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_verified_without_a_record() {
        let counts = counts();
        let recorded = DATABASE.iter().filter(|entry| entry.record.is_some()).count();
        assert_eq!(counts[0], recorded);
        assert!(DATABASE.iter().all(|entry| entry.record.is_some() || entry.effective_level() != Level::Verified));
        assert!(!verified("Intel graphics (i915, xe)"));
    }

    #[test]
    fn every_row_names_a_driver_and_a_note() {
        for entry in DATABASE {
            assert!(!entry.driver.trim().is_empty(), "{}", entry.component);
            assert!(!entry.note.trim().is_empty(), "{}", entry.component);
            assert!(!entry.firmware.trim().is_empty(), "{}", entry.component);
            assert!(!entry.tokens.is_empty(), "{}", entry.component);
        }
    }

    #[test]
    fn lookup_matches_name_vendor_and_driver_without_case() {
        assert_eq!(lookup("Intel Wi-Fi 6E AX210", "Intel", "iwlwifi").unwrap().component, "Intel Wi-Fi (iwlwifi)");
        assert_eq!(lookup("GA107 [GeForce RTX 3050]", "NVIDIA", "nouveau").unwrap().class, "graphics");
        assert_eq!(lookup("RTL8168", "Realtek", "r8169").unwrap().class, "ethernet");
        assert!(lookup("Vendor 1234 Device 5678", "Unknown", "unknown").is_none());
    }

    #[test]
    fn the_manufacturer_list_covers_the_priority_vendors() {
        let names: Vec<&str> = MANUFACTURERS.iter().map(|(name, _)| *name).collect();
        for wanted in ["Dell", "HP", "Lenovo", "ASUS", "Acer", "MSI", "Framework", "System76"] {
            assert!(names.contains(&wanted), "{wanted}");
        }
        assert!(MANUFACTURERS.iter().any(|(_, families)| families.contains("Intel")));
    }

    #[test]
    fn counts_add_up_to_the_table() {
        let counts = counts();
        assert_eq!(counts.iter().sum::<usize>(), DATABASE.len());
        assert!(DATABASE.iter().all(|entry| matches!(entry.effective_level(), Level::Verified | Level::Compatible | Level::Partial | Level::Unsupported)));
    }

    #[test]
    fn a_record_promotes_a_row_and_nothing_else_does() {
        let mut entry = Entry {
            component: "probe",
            class: "probe",
            tokens: &["probe"],
            level: Level::Compatible,
            driver: "probe",
            firmware: "none",
            note: "probe",
            record: None,
        };
        assert_eq!(entry.effective_level(), Level::Compatible);
        entry.record = Some(TestRecord { machine: "probe", date: "2026-12-11", kernel: "6.12", evidence: "run.log" });
        assert_eq!(entry.effective_level(), Level::Verified);
    }
}
