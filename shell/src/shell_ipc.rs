//! A local request socket, so the compositor's key bindings can reach the
//! shell while another application has the keyboard: `aether-shell --request
//! launcher` writes one word to `$XDG_RUNTIME_DIR/aether-shell.sock` and the
//! running shell acts on it at its next frame.

use std::sync::mpsc::{channel, Receiver};

/// The requests the shell accepts. Anything else is ignored.
pub const REQUESTS: [&str; 4] = ["launcher", "control", "lock", "desktop"];

#[cfg(unix)]
fn socket_path() -> Option<std::path::PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").map(|dir| std::path::PathBuf::from(dir).join("aether-shell.sock"))
}

/// Send one request to the running shell.
pub fn send(request: &str) -> Result<(), String> {
    if !REQUESTS.contains(&request) {
        return Err(format!("unknown request '{request}'; use one of {}", REQUESTS.join(", ")));
    }
    #[cfg(unix)]
    {
        use std::io::Write;
        let path = socket_path().ok_or("XDG_RUNTIME_DIR is not set")?;
        let mut stream = std::os::unix::net::UnixStream::connect(&path).map_err(|e| format!("the shell is not listening at {}: {e}", path.display()))?;
        stream.write_all(request.as_bytes()).map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(not(unix))]
    {
        Err("requests need a Unix socket".into())
    }
}

/// Listen for requests on a background thread. Each one wakes the UI.
pub fn listen(ctx: eframe::egui::Context) -> Option<Receiver<String>> {
    #[cfg(unix)]
    {
        use std::io::Read;
        let path = socket_path()?;
        let _ = std::fs::remove_file(&path);
        let listener = std::os::unix::net::UnixListener::bind(&path).map_err(|e| eprintln!("ipc: cannot listen at {}: {e}", path.display())).ok()?;
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut text = String::new();
                let _ = stream.take(64).read_to_string(&mut text);
                let word = text.trim().to_string();
                if REQUESTS.contains(&word.as_str()) {
                    if tx.send(word).is_err() {
                        break;
                    }
                    ctx.request_repaint();
                }
            }
        });
        Some(rx)
    }
    #[cfg(not(unix))]
    {
        let _ = ctx;
        let (_tx, rx) = channel();
        Some(rx)
    }
}
