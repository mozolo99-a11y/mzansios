//! `mzansi-launch <app-id> [file]` — launcher used by XDG desktop shortcuts.
//!
//! The shortcut never calls Wine directly: it asks `mzansi-appd` (session bus
//! `os.mzansi.Apps`) to re-apply the registry, runtime, permission and sandbox
//! policy. Exits immediately after the sandboxed launch has been queued.

use std::process::ExitCode;

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut output = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            if let Ok(value) = u8::from_str_radix(&input[index + 1..index + 3], 16) {
                output.push(value);
                index += 3;
                continue;
            }
        }
        output.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&output).into_owned()
}

fn file_argument(raw: &str) -> String {
    if let Some(rest) = raw.strip_prefix("file://") {
        // file:///home/u/x -> /home/u/x ; file://localhost/home/u/x -> /home/u/x
        let path = rest.strip_prefix("localhost").unwrap_or(rest);
        percent_decode(path)
    } else {
        raw.to_string()
    }
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let Some(app_id) = args.next() else {
        eprintln!("usage: mzansi-launch <app-id> [file]");
        return ExitCode::from(2);
    };
    let file = args
        .next()
        .map_or_else(String::new, |argument| file_argument(&argument));
    let connection = match zbus::blocking::Connection::session() {
        Ok(connection) => connection,
        Err(error) => {
            eprintln!("mzansi-launch: session bus is not available: {error}");
            return ExitCode::FAILURE;
        }
    };
    let proxy = match zbus::blocking::Proxy::new(
        &connection,
        "os.mzansi.Apps",
        "/os/mzansi/Apps",
        "os.mzansi.Apps1",
    ) {
        Ok(proxy) => proxy,
        Err(error) => {
            eprintln!("mzansi-launch: could not create application service proxy: {error}");
            return ExitCode::FAILURE;
        }
    };
    match proxy.call_method("Launch", &(app_id.as_str(), file.as_str())) {
        Ok(_) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("mzansi-launch: {error}");
            ExitCode::FAILURE
        }
    }
}
