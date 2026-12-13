//! Puts the price-check hotkey into the compositor, and keeps it in step with
//! `"hotkey"` in config.json (Hyprland's form, "CTRL + D"):
//! - Hyprland (0.57+, Lua config): a runtime bind through `hyprctl eval`, put back
//!   after every config reload. It only acts while Path of Exile 2 has focus and
//!   lets the keys through, so Ctrl+D still works everywhere else. `"bind": false`
//!   in config.json turns it off for a config that binds the script itself.
//! - Sway: `swaymsg bindsym` at runtime.
//! - anything else with the GlobalShortcuts portal (KDE Plasma...): a portal
//!   session whose "price-check" shortcut runs the hotkey script. With portal
//!   version 2 the desktop's own shortcut settings take over "Change hotkey".

use anyhow::{Context, Result};
use ashpd::desktop::global_shortcuts::{
    BindShortcutsOptions, ConfigureShortcutsOptions, GlobalShortcuts, NewShortcut, Shortcut,
};
use ashpd::desktop::CreateSessionOptions;
use futures_util::future::{select, Either};
use futures_util::StreamExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use crate::tray::hotkey;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Hyprland,
    Sway,
    Portal,
}

pub fn detect() -> Kind {
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
        Kind::Hyprland
    } else if std::env::var_os("SWAYSOCK").is_some() {
        Kind::Sway
    } else {
        Kind::Portal
    }
}

/// "CTRL + ALT + D" -> the parts, upper-cased modifiers and the key as given
fn parts(hk: &str) -> (Vec<String>, String) {
    let mut p: Vec<String> = hk.split('+').map(|s| s.trim().to_string()).collect();
    let key = p.pop().unwrap_or_default();
    (p.into_iter().map(|m| m.to_ascii_uppercase()).collect(), key)
}

/// The key as an xkb keysym name: letters lower case, F keys and digits as they are.
fn keysym(key: &str) -> String {
    if key.len() == 1 {
        key.to_ascii_lowercase()
    } else {
        key.to_string()
    }
}

/// "CTRL + ALT + D" -> "Ctrl+Mod1+d"
pub fn sway_combo(hk: &str) -> String {
    let (mods, key) = parts(hk);
    let mut out: Vec<String> = mods
        .iter()
        .map(|m| match m.as_str() {
            "CTRL" | "CONTROL" => "Ctrl".to_string(),
            "ALT" => "Mod1".to_string(),
            "SHIFT" => "Shift".to_string(),
            "SUPER" => "Mod4".to_string(),
            other => other.to_string(),
        })
        .collect();
    out.push(keysym(&key));
    out.join("+")
}

/// "CTRL + ALT + D" -> "CTRL+ALT+d" (the shortcuts spec's trigger form)
pub fn portal_trigger(hk: &str) -> String {
    let (mods, key) = parts(hk);
    let mut out: Vec<String> = mods
        .iter()
        .map(|m| if m == "SUPER" { "LOGO".to_string() } else { m.clone() })
        .collect();
    out.push(keysym(&key));
    out.join("+")
}

/// The Lua that (re)binds the hotkey in Hyprland. Global `_wrayclast_bind` keeps the
/// handle so a new hotkey replaces the old one.
pub fn hypr_lua(hk: &str, script: &Path) -> String {
    let cmd = format!("'{}'", script.display().to_string().replace('\'', r"'\''"));
    format!(
        "if _wrayclast_bind then pcall(function() _wrayclast_bind:remove() end) end \
         _wrayclast_bind = hl.bind({hk}, function() \
           local w = hl.get_active_window() \
           if w and (w.class == 'steam_app_2694490' or w.title == 'Path of Exile 2') then \
             hl.exec_cmd({cmd}) \
           end \
         end, {{ non_consuming = true, description = 'Wrayclast Exile: price check' }})",
        hk = lua_str(hk),
        cmd = lua_str(&cmd),
    )
}

fn lua_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn bind_wanted() -> bool {
    crate::tray::config_value("bind").and_then(|v| v.as_bool()) != Some(false)
}

fn hypr_apply(script: &Path) {
    if !bind_wanted() {
        return;
    }
    match Command::new("hyprctl").arg("eval").arg(hypr_lua(&hotkey(), script)).output() {
        Ok(o) if String::from_utf8_lossy(&o.stdout).trim() == "ok" => {}
        Ok(o) => eprintln!(
            "wrayclast tray: Hyprland did not take the bind (Hyprland 0.57+ with a Lua config is needed): {}",
            String::from_utf8_lossy(&o.stdout).trim()
        ),
        Err(e) => eprintln!("wrayclast tray: hyprctl: {e}"),
    }
}

/// Bind now, again after each config reload (it drops runtime binds) and when the
/// hotkey changes.
fn hypr_loop(script: PathBuf) {
    use std::io::{BufRead, BufReader};
    use std::os::unix::net::UnixStream;
    let sock = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_default()
        .join("hypr")
        .join(std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").unwrap_or_default())
        .join(".socket2.sock");
    let mut bound = hotkey();
    hypr_apply(&script);
    loop {
        let Ok(stream) = UnixStream::connect(&sock) else {
            std::thread::sleep(Duration::from_secs(5));
            continue;
        };
        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        loop {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) => break,
                Ok(_) if line.starts_with("configreloaded>>") => hypr_apply(&script),
                Ok(_) => {}
                Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {
                    let now = hotkey();
                    if now != bound {
                        bound = now;
                        hypr_apply(&script);
                    }
                }
                Err(_) => break,
            }
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

fn sway_apply(old: Option<&str>, new: &str, script: &Path) {
    if let Some(old) = old {
        let _ = Command::new("swaymsg")
            .arg(format!("unbindsym {}", sway_combo(old)))
            .output();
    }
    let _ = Command::new("swaymsg")
        .arg(format!("bindsym {} exec {}", sway_combo(new), script.display()))
        .output();
}

fn shortcut(hk: &str) -> NewShortcut {
    NewShortcut::new("price-check", "Price check the hovered item")
        .preferred_trigger(portal_trigger(hk).as_str())
}

fn describe(list: &[Shortcut]) -> Option<String> {
    list.iter()
        .find(|s| s.id() == "price-check")
        .map(|s| s.trigger_description().to_string())
        .filter(|d| !d.is_empty())
}

enum Event {
    Activated,
    Changed(Option<String>),
    Tick,
}

/// The app id the portal files the shortcut under (a .desktop file of that name
/// gives it a name and icon in the desktop's settings).
pub const APP_ID: &str = "io.github.lucas_giraldelli.WrayclastExile";

/// The portal looks the app id up as a .desktop file (and the desktop shows its
/// name and icon in its shortcut settings): write both under ~/.local/share.
/// Desktop entry (launchers list it; portals also need it to know the app id) and icon.
pub fn install_desktop_entry() {
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share"));
    let icon = data.join(format!("icons/hicolor/64x64/apps/{APP_ID}.png"));
    let png: &[u8] = include_bytes!("../../assets/tray-64.png");
    if std::fs::read(&icon).ok().as_deref() != Some(png) {
        if let Some(dir) = icon.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(&icon, png);
    }
    let exe = std::env::current_exe().unwrap_or_default();
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName=Wrayclast Exile\nComment=Path of Exile 2 price check\nExec={} tray\nIcon={}\nTerminal=false\nCategories=Game;Utility;\nKeywords=poe2;price;trade;\n",
        exe.display(),
        // a full path: a stale icon-theme.cache in the user's hicolor dir hides new icon names
        icon.display()
    );
    let path = data.join(format!("applications/{APP_ID}.desktop"));
    if std::fs::read_to_string(&path).ok().as_deref() != Some(entry.as_str()) {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(&path, entry);
    }
}

/// Portals since 1.19 want an unsandboxed app to say who it is before any call.
/// Older ones have no registry: the error is ignored.
async fn register() {
    let Ok(id) = ashpd::AppID::try_from(APP_ID) else {
        return;
    };
    // a .desktop file written just now takes the portal a moment to see
    for attempt in 0..3 {
        match ashpd::register_host_app(id.clone()).await {
            Ok(()) => return,
            Err(e) if attempt == 2 => eprintln!("wrayclast tray: portal registry: {e}"),
            Err(_) => {
                async_io::Timer::after(Duration::from_millis(700)).await;
            }
        };
    }
}

/// Whether the portal can open the desktop's own shortcut settings (version 2).
pub fn portal_can_configure() -> bool {
    async_io::block_on(async {
        register().await;
        GlobalShortcuts::new()
            .await
            .map(|g| g.version() >= 2)
            .unwrap_or(false)
    })
}

/// The portal session, run until the process ends. `configure` asks for the
/// desktop's shortcut settings; `label` gets the trigger the desktop assigned.
fn portal_loop(
    script: PathBuf,
    configure: Arc<AtomicBool>,
    label: impl Fn(String),
) -> Result<()> {
    async_io::block_on(async {
        register().await;
        let gs = GlobalShortcuts::new()
            .await
            .context("no GlobalShortcuts portal on this desktop")?;
        let session = gs.create_session(CreateSessionOptions::default()).await?;
        let mut bound = hotkey();
        let reply = gs
            .bind_shortcuts(&session, &[shortcut(&bound)], None, BindShortcutsOptions::default())
            .await?
            .response()?;
        if let Some(d) = describe(reply.shortcuts()) {
            label(d);
        }
        let activated = gs.receive_activated().await?.map(|_| Event::Activated);
        let changed = gs
            .receive_shortcuts_changed()
            .await?
            .map(|c| Event::Changed(describe(c.shortcuts())));
        let mut events = futures_util::stream::select(activated, changed);
        loop {
            let tick = async_io::Timer::after(Duration::from_secs(2));
            let ev = match select(events.next(), Box::pin(tick)).await {
                Either::Left((Some(ev), _)) => ev,
                Either::Left((None, _)) => return Ok(()),
                Either::Right(_) => Event::Tick,
            };
            match ev {
                Event::Activated => {
                    let _ = Command::new(&script).spawn();
                }
                Event::Changed(d) => {
                    if let Some(d) = d {
                        label(d);
                    }
                }
                Event::Tick => {
                    if configure.swap(false, Ordering::SeqCst) {
                        let _ = gs
                            .configure_shortcuts(&session, None, ConfigureShortcutsOptions::default())
                            .await;
                    }
                    // a hotkey saved from the overlay's panel: offer it as the new
                    // preferred trigger (a desktop may keep the user's own choice)
                    let now = hotkey();
                    if now != bound {
                        bound = now;
                        if let Ok(req) = gs
                            .bind_shortcuts(&session, &[shortcut(&bound)], None, BindShortcutsOptions::default())
                            .await
                        {
                            if let Some(d) = req.response().ok().and_then(|r| describe(r.shortcuts())) {
                                label(d);
                            }
                        }
                    }
                }
            }
        }
    })
}

/// Start keeping the hotkey bound, on a thread of its own where needed.
pub fn start(
    kind: Kind,
    script: PathBuf,
    configure: Arc<AtomicBool>,
    label: impl Fn(String) + Send + 'static,
) {
    match kind {
        Kind::Hyprland => {
            std::thread::spawn(move || hypr_loop(script));
        }
        Kind::Sway => {
            std::thread::spawn(move || {
                let mut bound = hotkey();
                sway_apply(None, &bound, &script);
                loop {
                    std::thread::sleep(Duration::from_secs(2));
                    let now = hotkey();
                    if now != bound {
                        sway_apply(Some(&bound), &now, &script);
                        bound = now;
                    }
                }
            });
        }
        Kind::Portal => {
            std::thread::spawn(move || {
                if let Err(e) = portal_loop(script, configure, label) {
                    eprintln!("wrayclast tray: global shortcut: {e:#}");
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Catches: modifiers or the key written in a form the compositor rejects
    // (sway wants Mod1/Mod4 and lower-case letters, the portal LOGO).
    #[test]
    fn combos() {
        assert_eq!(sway_combo("CTRL + ALT + D"), "Ctrl+Mod1+d");
        assert_eq!(sway_combo("SUPER + F5"), "Mod4+F5");
        assert_eq!(portal_trigger("CTRL + D"), "CTRL+d");
        assert_eq!(portal_trigger("SUPER + SHIFT + 4"), "LOGO+SHIFT+4");
    }

    // Catches: a script path with a quote or space breaking out of the Lua string or
    // the shell command, or the bind losing its game-only, pass-through guard.
    #[test]
    fn hyprland_bind() {
        let lua = hypr_lua("CTRL + D", Path::new("/opt/it's here/price-check.sh"));
        assert!(lua.contains(r#"hl.bind("CTRL + D", function()"#), "{lua}");
        assert!(lua.contains(r#"hl.exec_cmd("'/opt/it'\\''s here/price-check.sh'")"#), "{lua}");
        assert!(lua.contains("w.class == 'steam_app_2694490'"), "{lua}");
        assert!(lua.contains("non_consuming = true"), "{lua}");
    }
}
