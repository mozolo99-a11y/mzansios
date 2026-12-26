//! Fixture-based inventory tests: a synthetic sysfs/procfs tree models a
//! laptop so every collector can be asserted without touching the host.

use std::fs;
use std::path::{Path, PathBuf};

use mzansi_hwd::inventory::{Roots, collect_inventory, profile_from_inventory};

struct Fixture {
    root: PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("mzansi-hwd-fixture-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create fixture root");
        Self { root }
    }

    fn write(&self, relative: &str, contents: &str) {
        let path = self.root.join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("create parent");
        fs::write(path, contents).expect("write fixture file");
    }

    fn write_bytes(&self, relative: &str, contents: &[u8]) {
        let path = self.root.join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("create parent");
        fs::write(path, contents).expect("write fixture file");
    }

    fn mkdir(&self, relative: &str) {
        fs::create_dir_all(self.root.join(relative)).expect("create fixture dir");
    }

    fn roots(&self) -> Roots {
        Roots {
            sys: self.root.join("sys"),
            proc: self.root.join("proc"),
            etc: self.root.join("etc"),
            run: self.root.join("run"),
            fwupd_bin: self.root.join("usr/libexec/fwupd/fwupd"),
        }
    }

    fn qemu_laptop(&self) -> Roots {
        // DMI: QEMU virtual machine
        self.write("sys/class/dmi/id/sys_vendor", "QEMU\n");
        self.write(
            "sys/class/dmi/id/product_name",
            "Standard PC (Q35 + ICH9, 2009)\n",
        );
        self.write("sys/class/dmi/id/product_version", "pc-q35-10.2\n");
        self.write("sys/class/dmi/id/board_vendor", "QEMU\n");
        self.write("sys/class/dmi/id/board_name", "Q35\n");
        self.write("sys/class/dmi/id/bios_vendor", "EDK II\n");
        self.write("sys/class/dmi/id/bios_version", "edk2-2025.11\n");
        // Hostname + CPU + memory
        self.write("proc/sys/kernel/hostname", "mzansi-test\n");
        self.write(
            "proc/cpuinfo",
            "processor\t: 0\nmodel name\t: Mzansi Test CPU @ 3.20GHz\n\nprocessor\t: 1\nmodel name\t: Mzansi Test CPU @ 3.20GHz\n",
        );
        self.write("sys/devices/system/cpu/online", "0-1\n");
        self.write("proc/meminfo", "MemTotal:        4096000 kB\nMemFree:          512000 kB\nMemAvailable:    2048000 kB\n");
        // Storage: one NVMe-like disk with a mounted partition and one USB stick
        self.write("sys/class/block/nvme0n1/size", "2097152\n");
        self.write("sys/class/block/nvme0n1/removable", "0\n");
        self.write("sys/class/block/nvme0n1/ro", "0\n");
        self.write("sys/class/block/nvme0n1/queue/rotational", "0\n");
        self.write("sys/class/block/nvme0n1/device/model", "Mzansi Test SSD\n");
        self.write("sys/class/block/sdb/size", "2048\n");
        self.write("sys/class/block/sdb/removable", "1\n");
        self.write("sys/class/block/sdb/ro", "0\n");
        self.write("sys/class/block/sdb/queue/rotational", "1\n");
        self.write("sys/class/block/loop0/size", "100\n");
        self.write("sys/class/block/zram0/size", "100\n");
        self.write(
            "proc/mounts",
            "/dev/nvme0n1p1 / ext4 rw,relatime 0 0\n/dev/sdb /mnt/mzansi-usb ext4 rw 0 0\ntmpfs /run tmpfs rw 0 0\n",
        );
        // Network: wired + wifi + loopback
        self.write("sys/class/net/eth0/address", "52:54:00:12:34:56\n");
        self.write("sys/class/net/eth0/operstate", "up\n");
        self.write("sys/class/net/eth0/speed", "1000\n");
        self.write("sys/class/net/eth0/device/uevent", "DRIVER=virtio_net\n");
        self.mkdir("sys/class/net/eth0/device");
        self.write("sys/class/net/wlan0/address", "00:11:22:33:44:55\n");
        self.write("sys/class/net/wlan0/operstate", "down\n");
        self.mkdir("sys/class/net/wlan0/wireless");
        self.write("sys/class/net/lo/address", "00:00:00:00:00:00\n");
        self.write("sys/class/net/lo/operstate", "unknown\n");
        // USB device
        self.write("sys/bus/usb/devices/1-2/idVendor", "0bda\n");
        self.write("sys/bus/usb/devices/1-2/idProduct", "0129\n");
        self.write("sys/bus/usb/devices/1-2/product", "Mzansi Test USB Stick\n");
        self.write("sys/bus/usb/devices/1-2/manufacturer", "Mzansi Labs\n");
        self.write("sys/bus/usb/devices/1-2/busnum", "1\n");
        self.write("sys/bus/usb/devices/1-2/devnum", "3\n");
        self.write("sys/bus/usb/devices/1-2:1.0/idVendor", "ffff\n");
        // GPU + non-display PCI device
        self.write("sys/bus/pci/devices/0000:00:02.0/class", "0x030000\n");
        self.write("sys/bus/pci/devices/0000:00:02.0/vendor", "0x1234\n");
        self.write("sys/bus/pci/devices/0000:00:02.0/device", "0x1111\n");
        self.write("sys/bus/pci/devices/0000:00:1f.0/class", "0x060100\n");
        // Audio
        self.write("sys/class/sound/card0/id", "HDAIntel\n");
        self.mkdir("sys/class/sound/controlC0");
        // Displays
        self.write("sys/class/drm/card0-eDP-1/status", "connected\n");
        self.write("sys/class/drm/card0-eDP-1/modes", "1920x1080\n1280x720\n");
        self.write("sys/class/drm/card0-HDMI-A-1/status", "disconnected\n");
        self.write("sys/class/drm/card0-HDMI-A-1/modes", "");
        // Bluetooth
        self.mkdir("sys/class/bluetooth/hci0");
        // Printers
        self.write(
            "etc/cups/printers.conf",
            "# printer config\n<DefaultPrinter MzansiLaser>\nState Idle\n</Printer>\n<Printer OfficeJet>\n</Printer>\n",
        );
        // EFI + Secure Boot enabled + TPM + battery + fwupd binary
        self.write_bytes(
            "sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c",
            &[0x06, 0, 0, 0, 1],
        );
        self.mkdir("sys/class/tpm/tpm0");
        self.write("sys/class/power_supply/BAT0/type", "Battery\n");
        self.write("usr/libexec/fwupd/fwupd", "#!/bin/sh\n");
        self.roots()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn collects_cpu_memory_and_dmi() {
    let fixture = Fixture::new("base");
    let roots = fixture.qemu_laptop();
    let inventory = collect_inventory(&roots);
    assert_eq!(inventory.schema, 1);
    assert_eq!(inventory.hostname, "mzansi-test");
    assert!(inventory.cpu.model.contains("Mzansi Test CPU"));
    assert_eq!(inventory.cpu.logical_cpus, 2);
    assert_eq!(inventory.cpu.online_cpus, 2);
    assert_eq!(inventory.memory.total_bytes, 4_096_000 * 1024);
    assert_eq!(inventory.memory.available_bytes, 2_048_000 * 1024);
    assert_eq!(inventory.system.vendor, "QEMU");
    assert_eq!(inventory.system.bios_vendor, "EDK II");
    assert_eq!(inventory.system.board_name, "Q35");
}

#[test]
fn collects_storage_network_usb_gpu_audio_displays() {
    let fixture = Fixture::new("devices");
    let roots = fixture.qemu_laptop();
    let inventory = collect_inventory(&roots);

    let names: Vec<&str> = inventory
        .storage
        .iter()
        .map(|device| device.name.as_str())
        .collect();
    assert_eq!(names, vec!["nvme0n1", "sdb"], "loop/zram must be skipped");
    let nvme = &inventory.storage[0];
    assert_eq!(nvme.size_bytes, 2_097_152 * 512);
    assert!(!nvme.removable);
    assert!(!nvme.rotational);
    assert_eq!(nvme.model, "Mzansi Test SSD");
    assert_eq!(nvme.mounts.len(), 1);
    assert_eq!(nvme.mounts[0].target, "/");
    let usb_stick = &inventory.storage[1];
    assert!(usb_stick.removable);
    assert_eq!(usb_stick.mounts[0].target, "/mnt/mzansi-usb");

    let wifi = inventory
        .network
        .iter()
        .find(|iface| iface.name == "wlan0")
        .expect("wlan0");
    assert!(wifi.wireless);
    assert!(wifi.virtual_interface);
    let eth = inventory
        .network
        .iter()
        .find(|iface| iface.name == "eth0")
        .expect("eth0");
    assert!(!eth.wireless);
    assert!(!eth.virtual_interface);
    assert_eq!(eth.mac, "52:54:00:12:34:56");
    assert_eq!(eth.speed_mbps, Some(1000));
    assert!(inventory.network.iter().any(|iface| iface.name == "lo"));

    assert_eq!(
        inventory.usb.len(),
        1,
        "interface entries (with ':') must be skipped"
    );
    assert_eq!(inventory.usb[0].vendor_id, "0bda");
    assert_eq!(inventory.usb[0].product, "Mzansi Test USB Stick");
    assert_eq!(inventory.usb[0].bus, 1);
    assert_eq!(inventory.usb[0].device, 3);

    assert_eq!(inventory.gpus.len(), 1);
    assert_eq!(inventory.gpus[0].slot, "0000:00:02.0");
    assert_eq!(inventory.gpus[0].vendor_id, "0x1234");

    assert_eq!(inventory.audio.len(), 1);
    assert_eq!(inventory.audio[0].id, "HDAIntel");

    let connected: Vec<&str> = inventory
        .displays
        .iter()
        .filter(|display| display.status == "connected")
        .map(|display| display.connector.as_str())
        .collect();
    assert_eq!(connected, vec!["eDP-1"]);
    let edp = inventory
        .displays
        .iter()
        .find(|display| display.connector == "eDP-1")
        .expect("eDP-1");
    assert_eq!(edp.modes, 2);

    assert_eq!(inventory.bluetooth.adapters, vec!["hci0"]);
    let printers: Vec<&str> = inventory
        .printers
        .iter()
        .map(|printer| printer.name.as_str())
        .collect();
    assert_eq!(printers, vec!["MzansiLaser", "OfficeJet"]);
}

#[test]
fn collects_firmware_state_and_profile() {
    let fixture = Fixture::new("profile");
    let roots = fixture.qemu_laptop();
    let inventory = collect_inventory(&roots);
    assert!(inventory.firmware.efi);
    assert_eq!(inventory.firmware.secure_boot, "enabled");
    assert!(inventory.firmware.tpm);
    assert!(inventory.firmware.fwupd_available);

    let profile = profile_from_inventory(&roots, &inventory);
    assert_eq!(profile.virtualization, "virtual-machine");
    assert!(profile.battery);
    assert!(profile.wifi);
    assert!(profile.bluetooth);
    assert!(profile.audio);
    assert!(profile.removable_storage);
    assert_eq!(profile.displays_connected, 1);
    assert_eq!(profile.gpus, 1);
    assert_eq!(profile.secure_boot, "enabled");
    assert!(profile.tpm);
    assert!(profile.fwupd);
    assert_eq!(profile.printers, 2);

    let parsed = serde_json::to_value(&profile).expect("serialize profile");
    assert_eq!(parsed["schema"], 1);
    assert_eq!(parsed["virtualization"], "virtual-machine");
}

#[test]
fn disabled_secure_boot_and_missing_sources_degrade_gracefully() {
    let fixture = Fixture::new("disabled");
    let roots = fixture.qemu_laptop();
    // Secure Boot variable with last byte 0 -> disabled
    fixture.write_bytes(
        "sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c",
        &[0x06, 0, 0, 0, 0],
    );
    let inventory = collect_inventory(&roots);
    assert_eq!(inventory.firmware.secure_boot, "disabled");

    // Empty roots: nothing panics, everything is empty/physical-unknown.
    let empty_root = fixture.root.join("empty");
    let empty = Roots {
        sys: empty_root.join("sys"),
        proc: empty_root.join("proc"),
        etc: empty_root.join("etc"),
        run: empty_root.join("run"),
        fwupd_bin: empty_root.join("no-fwupd"),
    };
    let inventory = collect_inventory(&empty);
    assert!(inventory.storage.is_empty());
    assert!(inventory.network.is_empty());
    assert_eq!(inventory.firmware.secure_boot, "unsupported");
    assert!(!inventory.firmware.efi);
    let profile = profile_from_inventory(&empty, &inventory);
    assert_eq!(profile.virtualization, "unknown");
    assert!(!profile.wifi);
    assert_eq!(profile.displays_connected, 0);
    let _ = Path::new("");
}
