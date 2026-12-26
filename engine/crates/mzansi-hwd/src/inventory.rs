//! Hardware inventory collection from sysfs, procfs and plain configuration
//! files. No external commands are executed; every source path is rooted in a
//! [`Roots`] value so tests can run against fixture trees.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use mzansi_ipc::{now_rfc3339, unix_seconds};
use serde::Serialize;

/// Filesystem roots used for collection.
#[derive(Debug, Clone)]
pub struct Roots {
    /// sysfs root (normally `/sys`).
    pub sys: PathBuf,
    /// procfs root (normally `/proc`).
    pub proc: PathBuf,
    /// Configuration root (normally `/etc`).
    pub etc: PathBuf,
    /// Runtime state root (normally `/run`).
    pub run: PathBuf,
    /// Path that must exist for fwupd to be considered installed.
    pub fwupd_bin: PathBuf,
}

impl Roots {
    /// Real system roots.
    pub fn system_default() -> Self {
        Self {
            sys: PathBuf::from("/sys"),
            proc: PathBuf::from("/proc"),
            etc: PathBuf::from("/etc"),
            run: PathBuf::from("/run"),
            fwupd_bin: PathBuf::from("/usr/libexec/fwupd/fwupd"),
        }
    }
}

/// DMI / firmware identity.
#[derive(Debug, Clone, Default, Serialize)]
pub struct SystemInfo {
    /// DMI system vendor.
    pub vendor: String,
    /// DMI product name.
    pub product: String,
    /// DMI product version.
    pub version: String,
    /// Mainboard vendor.
    pub board_vendor: String,
    /// Mainboard name.
    pub board_name: String,
    /// BIOS vendor.
    pub bios_vendor: String,
    /// BIOS version.
    pub bios_version: String,
}

/// Processor summary.
#[derive(Debug, Clone, Default, Serialize)]
pub struct CpuInfo {
    /// CPU model name from `/proc/cpuinfo`.
    pub model: String,
    /// Number of logical processors reported in `/proc/cpuinfo`.
    pub logical_cpus: u32,
    /// Number of online CPUs from `/sys/devices/system/cpu/online`.
    pub online_cpus: u32,
}

/// Memory summary in bytes.
#[derive(Debug, Clone, Default, Serialize)]
pub struct MemoryInfo {
    /// Total usable RAM in bytes.
    pub total_bytes: u64,
    /// Estimated available RAM in bytes.
    pub available_bytes: u64,
}

/// A mounted filesystem belonging to a block device.
#[derive(Debug, Clone, Serialize)]
pub struct MountInfo {
    /// Device or source string.
    pub source: String,
    /// Mount point.
    pub target: String,
    /// Filesystem type.
    pub fs_type: String,
}

/// A block device discovered under `/sys/class/block`.
#[derive(Debug, Clone, Serialize)]
pub struct BlockDevice {
    /// Kernel device name (for example `sda`).
    pub name: String,
    /// Capacity in bytes.
    pub size_bytes: u64,
    /// Device model string when available.
    pub model: String,
    /// Whether the device reports itself as removable.
    pub removable: bool,
    /// Whether the device is read-only.
    pub read_only: bool,
    /// Whether the device reports rotational media.
    pub rotational: bool,
    /// Driver/transport hint when available.
    pub transport: String,
    /// Partitions and whole-device mounts from `/proc/mounts`.
    pub mounts: Vec<MountInfo>,
}

/// A network interface from `/sys/class/net`.
#[derive(Debug, Clone, Serialize)]
pub struct NetworkInterface {
    /// Interface name.
    pub name: String,
    /// Permanent or current MAC address.
    pub mac: String,
    /// Operational state (up/down/unknown).
    pub state: String,
    /// Link speed in Mbit/s when reported.
    pub speed_mbps: Option<u64>,
    /// Driver name when available.
    pub driver: String,
    /// Whether a wireless directory exists (Wi-Fi capable).
    pub wireless: bool,
    /// Whether the interface has no physical device (virtual).
    pub virtual_interface: bool,
}

/// A USB device from `/sys/bus/usb/devices`.
#[derive(Debug, Clone, Serialize)]
pub struct UsbDevice {
    /// Bus number.
    pub bus: u32,
    /// Device number on the bus.
    pub device: u32,
    /// Vendor ID (hex, lowercase, no prefix).
    pub vendor_id: String,
    /// Product ID (hex, lowercase, no prefix).
    pub product_id: String,
    /// Product string.
    pub product: String,
    /// Manufacturer string.
    pub manufacturer: String,
}

/// A PCI display device.
#[derive(Debug, Clone, Serialize)]
pub struct PciDevice {
    /// PCI slot address.
    pub slot: String,
    /// Vendor ID.
    pub vendor_id: String,
    /// Device ID.
    pub device_id: String,
    /// PCI class code.
    pub class: String,
    /// Bound kernel driver, if any.
    pub driver: String,
}

/// A sound card.
#[derive(Debug, Clone, Serialize)]
pub struct AudioDevice {
    /// ALSA card number.
    pub card: u32,
    /// ALSA card id.
    pub id: String,
}

/// A DRM display connector.
#[derive(Debug, Clone, Serialize)]
pub struct DisplayOutput {
    /// Connector name without the card prefix (for example `HDMI-A-1`).
    pub connector: String,
    /// Connection status (`connected`, `disconnected`, ...).
    pub status: String,
    /// Number of modes advertised.
    pub modes: u32,
}

/// Bluetooth adapters known to the kernel.
#[derive(Debug, Clone, Default, Serialize)]
pub struct BluetoothInfo {
    /// Adapter names such as `hci0`.
    pub adapters: Vec<String>,
}

/// A configured CUPS printer queue.
#[derive(Debug, Clone, Serialize)]
pub struct PrinterInfo {
    /// Queue name.
    pub name: String,
}

/// Firmware and Secure Boot state.
#[derive(Debug, Clone, Default, Serialize)]
pub struct FirmwareInfo {
    /// Whether the system booted through EFI firmware.
    pub efi: bool,
    /// `enabled`, `disabled` or `unsupported`.
    pub secure_boot: String,
    /// Whether firmware updates are delegated to an installed fwupd.
    pub fwupd_available: bool,
    /// Whether a TPM character device is exposed to the kernel.
    pub tpm: bool,
}

/// Complete hardware inventory document (`schema` 1).
#[derive(Debug, Clone, Serialize)]
pub struct Inventory {
    /// Document schema version.
    pub schema: u32,
    /// Collection time (UTC, RFC 3339).
    pub generated_at: String,
    /// Kernel host name.
    pub hostname: String,
    /// Build/CPU architecture.
    pub architecture: String,
    /// DMI/system identity.
    pub system: SystemInfo,
    /// Processor details.
    pub cpu: CpuInfo,
    /// Memory details.
    pub memory: MemoryInfo,
    /// Block devices.
    pub storage: Vec<BlockDevice>,
    /// Network interfaces.
    pub network: Vec<NetworkInterface>,
    /// USB devices.
    pub usb: Vec<UsbDevice>,
    /// PCI display devices.
    pub gpus: Vec<PciDevice>,
    /// Sound cards.
    pub audio: Vec<AudioDevice>,
    /// Display connectors.
    pub displays: Vec<DisplayOutput>,
    /// Bluetooth adapters.
    pub bluetooth: BluetoothInfo,
    /// Configured printers.
    pub printers: Vec<PrinterInfo>,
    /// Firmware state.
    pub firmware: FirmwareInfo,
}

/// Capability summary derived from the inventory.
#[derive(Debug, Clone, Serialize)]
pub struct HardwareProfile {
    /// Document schema version.
    pub schema: u32,
    /// Generation time (UTC, RFC 3339).
    pub generated_at: String,
    /// CPU architecture.
    pub architecture: String,
    /// `virtual-machine`, `physical` or `unknown`.
    pub virtualization: String,
    /// Whether a battery is present.
    pub battery: bool,
    /// Whether Wi-Fi capable networking is present.
    pub wifi: bool,
    /// Whether a Bluetooth adapter is present.
    pub bluetooth: bool,
    /// Whether audio hardware is present.
    pub audio: bool,
    /// Whether removable storage is present.
    pub removable_storage: bool,
    /// Number of connected display outputs.
    pub displays_connected: u32,
    /// Number of PCI display devices.
    pub gpus: u32,
    /// Secure Boot state: `enabled`, `disabled` or `unsupported`.
    pub secure_boot: String,
    /// Whether a TPM is present.
    pub tpm: bool,
    /// Whether fwupd is installed for firmware updates.
    pub fwupd: bool,
    /// Number of configured printers.
    pub printers: u32,
}

fn read_trimmed(path: &Path) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
}

fn read_trimmed_or(path: &Path, fallback: &str) -> String {
    read_trimmed(path).unwrap_or_else(|| fallback.to_string())
}

fn sorted_dir_names(path: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(path)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

fn count_cpu_list(spec: &str) -> u32 {
    let mut count = 0_u32;
    for part in spec
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
    {
        if let Some((start, end)) = part.split_once('-') {
            if let (Ok(start), Ok(end)) = (start.parse::<u32>(), end.parse::<u32>()) {
                if end >= start {
                    count = count.saturating_add(end - start + 1);
                }
            }
        } else if part.parse::<u32>().is_ok() {
            count = count.saturating_add(1);
        }
    }
    count
}

fn collect_system(roots: &Roots) -> SystemInfo {
    let dmi = roots.sys.join("class/dmi/id");
    SystemInfo {
        vendor: read_trimmed_or(&dmi.join("sys_vendor"), ""),
        product: read_trimmed_or(&dmi.join("product_name"), ""),
        version: read_trimmed_or(&dmi.join("product_version"), ""),
        board_vendor: read_trimmed_or(&dmi.join("board_vendor"), ""),
        board_name: read_trimmed_or(&dmi.join("board_name"), ""),
        bios_vendor: read_trimmed_or(&dmi.join("bios_vendor"), ""),
        bios_version: read_trimmed_or(&dmi.join("bios_version"), ""),
    }
}

fn collect_cpu(roots: &Roots) -> CpuInfo {
    let cpuinfo = fs::read_to_string(roots.proc.join("cpuinfo")).unwrap_or_default();
    let mut model = String::new();
    let mut logical = 0_u32;
    for line in cpuinfo.lines() {
        if let Some((key, value)) = line.split_once(':') {
            let key = key.trim();
            if (key == "model name" || key == "Processor") && model.is_empty() {
                model = value.trim().to_string();
            } else if key == "processor" {
                logical = logical.saturating_add(1);
            }
        }
    }
    let online = read_trimmed(&roots.sys.join("devices/system/cpu/online"))
        .map_or(logical, |spec| count_cpu_list(&spec));
    CpuInfo {
        model,
        logical_cpus: logical,
        online_cpus: online,
    }
}

fn collect_memory(roots: &Roots) -> MemoryInfo {
    let meminfo = fs::read_to_string(roots.proc.join("meminfo")).unwrap_or_default();
    let mut total_kib = 0_u64;
    let mut available_kib = 0_u64;
    for line in meminfo.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total_kib = rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            available_kib = rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
        }
    }
    MemoryInfo {
        total_bytes: total_kib.saturating_mul(1024),
        available_bytes: available_kib.saturating_mul(1024),
    }
}

fn collect_mounts(roots: &Roots) -> Vec<MountInfo> {
    let text = fs::read_to_string(roots.proc.join("mounts")).unwrap_or_default();
    text.lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let source = fields.next()?;
            let target = fields.next()?;
            let fs_type = fields.next()?;
            Some(MountInfo {
                source: source.to_string(),
                target: target.to_string(),
                fs_type: fs_type.to_string(),
            })
        })
        .collect()
}

fn collect_storage(roots: &Roots) -> Vec<BlockDevice> {
    let mounts = collect_mounts(roots);
    let class_block = roots.sys.join("class/block");
    let mut devices = Vec::new();
    for name in sorted_dir_names(&class_block) {
        if ["loop", "ram", "zram", "dm-", "md", "nbd"]
            .iter()
            .any(|prefix| name.starts_with(prefix))
        {
            continue;
        }
        let base = class_block.join(&name);
        let sectors = read_trimmed_or(&base.join("size"), "0")
            .parse::<u64>()
            .unwrap_or(0);
        let device = base.join("device");
        let transport = fs::read_link(device.join("driver"))
            .ok()
            .and_then(|link| link.file_name().map(|n| n.to_string_lossy().into_owned()))
            .or_else(|| read_trimmed(&device.join("transport")))
            .unwrap_or_default();
        let own_mounts = mounts
            .iter()
            .filter(|mount| {
                let source_name = mount.source.rsplit('/').next().unwrap_or("");
                source_name == name
                    || source_name.strip_prefix(name.as_str()).is_some_and(|rest| {
                        rest.chars()
                            .next()
                            .is_some_and(|c| c.is_ascii_digit() || c == 'p')
                    })
            })
            .cloned()
            .collect();
        devices.push(BlockDevice {
            name: name.clone(),
            size_bytes: sectors.saturating_mul(512),
            model: read_trimmed_or(&device.join("model"), ""),
            removable: read_trimmed_or(&base.join("removable"), "0") == "1",
            read_only: read_trimmed_or(&base.join("ro"), "0") == "1",
            rotational: read_trimmed_or(&base.join("queue/rotational"), "1") == "1",
            transport,
            mounts: own_mounts,
        });
    }
    devices
}

fn collect_network(roots: &Roots) -> Vec<NetworkInterface> {
    let class_net = roots.sys.join("class/net");
    let mut interfaces = Vec::new();
    for name in sorted_dir_names(&class_net) {
        let base = class_net.join(&name);
        let driver = fs::read_link(base.join("device/driver"))
            .ok()
            .and_then(|link| link.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_default();
        interfaces.push(NetworkInterface {
            name: name.clone(),
            mac: read_trimmed_or(&base.join("address"), ""),
            state: read_trimmed_or(&base.join("operstate"), "unknown"),
            speed_mbps: read_trimmed(&base.join("speed"))
                .and_then(|value| value.parse::<i64>().ok())
                .and_then(|value| u64::try_from(value).ok()),
            driver,
            wireless: base.join("wireless").exists() || base.join("phy80211").exists(),
            virtual_interface: !base.join("device").exists(),
        });
    }
    interfaces
}

fn collect_usb(roots: &Roots) -> Vec<UsbDevice> {
    let usb_root = roots.sys.join("bus/usb/devices");
    let mut devices = Vec::new();
    for name in sorted_dir_names(&usb_root) {
        if name.contains(':') || name.starts_with("usb") {
            continue;
        }
        let base = usb_root.join(&name);
        let Some(vendor_id) = read_trimmed(&base.join("idVendor")) else {
            continue;
        };
        let Some(product_id) = read_trimmed(&base.join("idProduct")) else {
            continue;
        };
        devices.push(UsbDevice {
            bus: read_trimmed_or(&base.join("busnum"), "0")
                .parse()
                .unwrap_or(0),
            device: read_trimmed_or(&base.join("devnum"), "0")
                .parse()
                .unwrap_or(0),
            vendor_id,
            product_id,
            product: read_trimmed_or(&base.join("product"), ""),
            manufacturer: read_trimmed_or(&base.join("manufacturer"), ""),
        });
    }
    devices.sort_by_key(|device| (device.bus, device.device));
    devices
}

fn collect_gpus(roots: &Roots) -> Vec<PciDevice> {
    let pci_root = roots.sys.join("bus/pci/devices");
    let mut gpus = Vec::new();
    for slot in sorted_dir_names(&pci_root) {
        let base = pci_root.join(&slot);
        let class = read_trimmed_or(&base.join("class"), "");
        let normalized = class.strip_prefix("0x").unwrap_or(&class);
        // Base class 0x03 is "display controller".
        if !normalized.starts_with("03") {
            continue;
        }
        let driver = fs::read_link(base.join("driver"))
            .ok()
            .and_then(|link| link.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_default();
        gpus.push(PciDevice {
            slot,
            vendor_id: read_trimmed_or(&base.join("vendor"), ""),
            device_id: read_trimmed_or(&base.join("device"), ""),
            class: read_trimmed_or(&base.join("class"), ""),
            driver,
        });
    }
    gpus
}

fn collect_audio(roots: &Roots) -> Vec<AudioDevice> {
    let sound = roots.sys.join("class/sound");
    let mut cards = Vec::new();
    for name in sorted_dir_names(&sound) {
        if let Some(number) = name
            .strip_prefix("card")
            .and_then(|rest| rest.parse::<u32>().ok())
        {
            cards.push(AudioDevice {
                card: number,
                id: read_trimmed_or(&sound.join(&name).join("id"), ""),
            });
        }
    }
    cards
}

fn collect_displays(roots: &Roots) -> Vec<DisplayOutput> {
    let drm = roots.sys.join("class/drm");
    let mut displays = Vec::new();
    for name in sorted_dir_names(&drm) {
        // Connector entries look like "card0-HDMI-A-1"; skip "card0", "version", "renderD128".
        let Some((_, connector)) = name.split_once('-') else {
            continue;
        };
        if !name.starts_with("card")
            || name.starts_with("card")
                && connector.chars().next().is_some_and(|c| c.is_ascii_digit())
                && !connector.contains('-')
        {
            continue;
        }
        let base = drm.join(&name);
        let Some(status) = read_trimmed(&base.join("status")) else {
            continue;
        };
        let modes = read_trimmed(&base.join("modes")).map_or(0, |text| {
            text.lines().filter(|line| !line.trim().is_empty()).count()
        });
        displays.push(DisplayOutput {
            connector: connector.to_string(),
            status,
            modes: u32::try_from(modes).unwrap_or(0),
        });
    }
    displays
}

fn collect_bluetooth(roots: &Roots) -> BluetoothInfo {
    let adapters = sorted_dir_names(&roots.sys.join("class/bluetooth"))
        .into_iter()
        .filter(|name| name.starts_with("hci"))
        .collect();
    BluetoothInfo { adapters }
}

fn collect_printers(roots: &Roots) -> Vec<PrinterInfo> {
    let mut names = BTreeSet::new();
    for path in [
        roots.etc.join("cups/printers.conf"),
        roots.run.join("cups/printers.conf"),
    ] {
        let Ok(text) = fs::read_to_string(path) else {
            continue;
        };
        for line in text.lines() {
            let line = line.trim();
            let rest = line
                .strip_prefix("<DefaultPrinter ")
                .or_else(|| line.strip_prefix("<Printer "))
                .or_else(|| line.strip_prefix("Printer "));
            if let Some(rest) = rest {
                let name = rest
                    .trim_end_matches('>')
                    .split_whitespace()
                    .next()
                    .unwrap_or("");
                if !name.is_empty() {
                    names.insert(name.to_string());
                }
            }
        }
    }
    names.into_iter().map(|name| PrinterInfo { name }).collect()
}

fn collect_firmware(roots: &Roots) -> FirmwareInfo {
    let efi = roots.sys.join("firmware/efi");
    let mut firmware = FirmwareInfo {
        efi: efi.exists(),
        secure_boot: "unsupported".to_string(),
        fwupd_available: roots.fwupd_bin.exists(),
        tpm: roots.sys.join("class/tpm/tpm0").exists(),
    };
    if firmware.efi {
        firmware.secure_boot = "disabled".to_string();
        if let Ok(entries) = fs::read_dir(efi.join("efivars")) {
            for entry in entries.filter_map(Result::ok) {
                if entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with("SecureBoot-")
                {
                    if let Ok(bytes) = fs::read(entry.path()) {
                        if bytes.last().copied() == Some(1) {
                            firmware.secure_boot = "enabled".to_string();
                        }
                    }
                }
            }
        }
    }
    firmware
}

fn has_battery(roots: &Roots) -> bool {
    let supplies = roots.sys.join("class/power_supply");
    sorted_dir_names(&supplies).iter().any(|name| {
        read_trimmed_or(&supplies.join(name).join("type"), "").eq_ignore_ascii_case("Battery")
    })
}

/// Collect a complete inventory snapshot.
pub fn collect_inventory(roots: &Roots) -> Inventory {
    let hostname = fs::read_to_string(roots.proc.join("sys/kernel/hostname"))
        .ok()
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
        .or_else(|| {
            fs::read_to_string("/etc/hostname")
                .ok()
                .map(|text| text.trim().to_string())
        })
        .unwrap_or_else(|| "localhost".to_string());
    Inventory {
        schema: 1,
        generated_at: now_rfc3339(),
        hostname,
        architecture: std::env::consts::ARCH.to_string(),
        system: collect_system(roots),
        cpu: collect_cpu(roots),
        memory: collect_memory(roots),
        storage: collect_storage(roots),
        network: collect_network(roots),
        usb: collect_usb(roots),
        gpus: collect_gpus(roots),
        audio: collect_audio(roots),
        displays: collect_displays(roots),
        bluetooth: collect_bluetooth(roots),
        printers: collect_printers(roots),
        firmware: collect_firmware(roots),
    }
}

/// Derive the capability profile from an inventory snapshot.
pub fn profile_from_inventory(roots: &Roots, inventory: &Inventory) -> HardwareProfile {
    let dmi_blob = format!(
        "{} {} {} {}",
        inventory.system.vendor,
        inventory.system.product,
        inventory.system.board_vendor,
        inventory.system.board_name
    )
    .to_ascii_lowercase();
    let vm_hint = [
        "qemu",
        "kvm",
        "vmware",
        "virtualbox",
        "innotek",
        "hyper-v",
        "microsoft corporation",
        "bochs",
        "xen",
    ]
    .iter()
    .any(|needle| dmi_blob.contains(needle));
    let virtualization = if vm_hint || roots.sys.join("hypervisor/type").exists() {
        "virtual-machine"
    } else if !inventory.system.vendor.is_empty() {
        "physical"
    } else {
        "unknown"
    };
    HardwareProfile {
        schema: 1,
        generated_at: inventory.generated_at.clone(),
        architecture: inventory.architecture.clone(),
        virtualization: virtualization.to_string(),
        battery: has_battery(roots),
        wifi: inventory.network.iter().any(|iface| iface.wireless),
        bluetooth: !inventory.bluetooth.adapters.is_empty(),
        audio: !inventory.audio.is_empty(),
        removable_storage: inventory.storage.iter().any(|device| device.removable),
        displays_connected: u32::try_from(
            inventory
                .displays
                .iter()
                .filter(|display| display.status == "connected")
                .count(),
        )
        .unwrap_or(0),
        gpus: u32::try_from(inventory.gpus.len()).unwrap_or(0),
        secure_boot: inventory.firmware.secure_boot.clone(),
        tpm: inventory.firmware.tpm,
        fwupd: inventory.firmware.fwupd_available,
        printers: u32::try_from(inventory.printers.len()).unwrap_or(0),
    }
}

/// Seconds since the Unix epoch, exposed for health payloads.
pub fn timestamp() -> u64 {
    unix_seconds()
}
