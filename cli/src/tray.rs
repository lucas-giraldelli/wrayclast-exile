//! Tray icon (StatusNotifierItem): shows the hotkey and opens the overlay's
//! "press the new hotkey" panel. Talks to the overlay through `qs ipc`.

use anyhow::{anyhow, Result};
use ksni::blocking::TrayMethods;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::{thread, time::Duration};

use crate::binder;

pub const DEFAULT_HOTKEY: &str = "CTRL + D";

fn config_path() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"));
    base.join("wrayclast/config.json")
}

/// One key of config.json, if the file and the key are there.
pub fn config_value(key: &str) -> Option<serde_json::Value> {
    std::fs::read_to_string(config_path())
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|mut v| v.get_mut(key).map(serde_json::Value::take))
}

/// The hotkey in the config, in Hyprland's form ("CTRL + D").
pub fn hotkey() -> String {
    config_value("hotkey")
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_else(|| DEFAULT_HOTKEY.to_string())
}

/// "CTRL + D" -> "Ctrl+D"
pub fn pretty(hotkey: &str) -> String {
    hotkey
        .split('+')
        .map(|p| {
            let p = p.trim();
            match p.to_ascii_uppercase().as_str() {
                "CTRL" | "CONTROL" => "Ctrl".to_string(),
                "ALT" => "Alt".to_string(),
                "SHIFT" => "Shift".to_string(),
                "SUPER" | "WIN" | "MOD4" => "Super".to_string(),
                _ => p.to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join("+")
}

fn icon(bytes: &[u8]) -> Option<ksni::Icon> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes)).read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
        return None;
    }
    let mut data = buf[..info.buffer_size()].to_vec();
    for px in data.as_chunks_mut::<4>().0 {
        px.rotate_right(1); // RGBA -> ARGB
    }
    Some(ksni::Icon {
        width: info.width as i32,
        height: info.height as i32,
        data,
    })
}

struct Tray {
    shell_dir: PathBuf,
    hotkey: String,
    /// the trigger the desktop reports for the portal shortcut, when it differs
    assigned: Option<String>,
    /// "Change hotkey" opens the desktop's own shortcut settings (portal v2)
    desktop_settings: bool,
    configure: Arc<AtomicBool>,
}

impl Tray {
    fn ipc(&self, args: &[&str]) {
        let _ = Command::new("qs")
            .arg("ipc")
            .arg("-p")
            .arg(&self.shell_dir)
            .arg("call")
            .arg("wrayclast")
            .args(args)
            .spawn()
            .and_then(|mut c| c.wait());
    }

    fn label(&self) -> String {
        self.assigned.clone().unwrap_or_else(|| pretty(&self.hotkey))
    }

    fn change_hotkey(&self) {
        if self.desktop_settings {
            self.configure.store(true, Ordering::SeqCst);
        } else {
            self.ipc(&["rebind"]);
        }
    }

    fn restart_overlay(&self) {
        let _ = Command::new("qs")
            .arg("kill")
            .arg("-p")
            .arg(&self.shell_dir)
            .status();
        let _ = Command::new("qs")
            .arg("-p")
            .arg(&self.shell_dir)
            .arg("-n")
            .arg("-d")
            .status();
    }
}

impl ksni::Tray for Tray {
    fn id(&self) -> String {
        "wrayclast-exile".into()
    }
    fn title(&self) -> String {
        "Wrayclast Exile".into()
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        [
            &include_bytes!("../../assets/tray-32.png")[..],
            &include_bytes!("../../assets/tray-64.png")[..],
        ]
        .iter()
        .filter_map(|b| icon(b))
        .collect()
    }
    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: "Wrayclast Exile".into(),
            description: format!("Price check: {}", self.label()),
            ..Default::default()
        }
    }
    // a left click opens the hotkey panel too
    fn activate(&mut self, _x: i32, _y: i32) {
        self.change_hotkey();
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::*;
        vec![
            StandardItem {
                label: format!("Price check: {}", self.label()),
                enabled: false,
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Change hotkey...".into(),
                activate: Box::new(|t: &mut Self| t.change_hotkey()),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Restart overlay".into(),
                activate: Box::new(|t: &mut Self| t.restart_overlay()),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Quit tray".into(),
                activate: Box::new(|_: &mut Self| std::process::exit(0)),
                ..Default::default()
            }
            .into(),
        ]
    }
}

/// Hold an exclusive lock for the process lifetime; None when another tray has it.
fn single_instance() -> Option<std::fs::File> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("wrayclast");
    let _ = std::fs::create_dir_all(&dir);
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("tray.lock"))
        .ok()?;
    file.try_lock().ok()?;
    Some(file)
}

/// Start the overlay unless it already runs (`-n` refuses a duplicate).
fn start_overlay(shell_dir: &std::path::Path) {
    let _ = Command::new("qs").arg("-p").arg(shell_dir).args(["-n", "-d"]).status();
}

/// Run the tray until quit. `shell_dir` is the overlay's Quickshell config.
pub fn run(shell_dir: PathBuf) -> Result<()> {
    // one tray per session: a second launch (from a launcher, or autostart twice) just
    // makes sure the overlay is up and leaves
    let _lock = match single_instance() {
        Some(lock) => lock,
        None => {
            start_overlay(&shell_dir);
            return Ok(());
        }
    };
    binder::install_desktop_entry();
    start_overlay(&shell_dir);
    let kind = binder::detect();
    let configure = Arc::new(AtomicBool::new(false));
    let script = shell_dir.join("../scripts/price-check.sh");
    let handle = Tray {
        shell_dir,
        hotkey: hotkey(),
        assigned: None,
        desktop_settings: kind == binder::Kind::Portal && binder::portal_can_configure(),
        configure: configure.clone(),
    }
    // at login the tray can start before the bar's StatusNotifier watcher: register
    // once it shows up instead of failing
    .assume_sni_available(true)
    .spawn()
    .map_err(|e| anyhow!("starting the tray (is a StatusNotifier host running?): {e}"))?;
    let h = handle.clone();
    binder::start(kind, script, configure, move |d| {
        h.update(|t| t.assigned = Some(d));
    });
    // follow hotkey changes made from the overlay
    let mut last = hotkey();
    loop {
        thread::sleep(Duration::from_secs(2));
        if handle.is_closed() {
            return Ok(());
        }
        let now = hotkey();
        if now != last {
            last = now.clone();
            handle.update(|t| t.hotkey = now);
        }
    }
}
