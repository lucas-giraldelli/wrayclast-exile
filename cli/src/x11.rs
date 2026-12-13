//! Reaching the game through X11. PoE2 runs under Xwayland on every Wayland
//! compositor, so this works the same on KDE, Sway, niri or Hyprland, with no
//! compositor-specific tool: XQueryPointer for the cursor and XTEST to press
//! Ctrl+Alt+C in the focused window (the game's advanced item copy).

use anyhow::{anyhow, Context, Result};
use std::{thread, time::Duration};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt as _, KEY_PRESS_EVENT, KEY_RELEASE_EVENT};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::wrapper::ConnectionExt as _;

const XK_CONTROL_L: u32 = 0xffe3;
const XK_ALT_L: u32 = 0xffe9;
const XK_C: u32 = 0x0063;

fn connect() -> Result<(x11rb::rust_connection::RustConnection, usize)> {
    x11rb::connect(None).context("connecting to the X server (Xwayland); is DISPLAY set?")
}

/// Pointer position on the root window. Exact while the pointer is over an X11
/// window, which it is when the hotkey fires over the game.
pub fn cursor() -> Result<(i16, i16)> {
    let (conn, screen) = connect()?;
    let root = conn.setup().roots[screen].root;
    let reply = conn.query_pointer(root)?.reply()?;
    Ok((reply.root_x, reply.root_y))
}

fn keycode(conn: &impl Connection, keysym: u32) -> Result<u8> {
    let setup = conn.setup();
    let (min, max) = (setup.min_keycode, setup.max_keycode);
    let map = conn
        .get_keyboard_mapping(min, max - min + 1)?
        .reply()?;
    let per = map.keysyms_per_keycode as usize;
    map.keysyms
        .chunks(per)
        .position(|syms| syms.contains(&keysym))
        .map(|i| min + i as u8)
        .ok_or_else(|| anyhow!("no keycode for keysym {keysym:#x}"))
}

/// Tap Ctrl and Alt once each in the focused X11 window. The overlay takes the
/// keyboard while the hotkey's Ctrl is still down, so the game never sees it
/// released and keeps acting as if it were held (items stop moving in the
/// inventory). A fresh press and release resets its state.
pub fn release_modifiers() -> Result<()> {
    let (conn, screen) = connect()?;
    let root = conn.setup().roots[screen].root;
    conn.xtest_get_version(2, 2)?
        .reply()
        .context("the X server has no XTEST extension")?;
    for sym in [XK_CONTROL_L, XK_ALT_L] {
        let code = keycode(&conn, sym)?;
        for kind in [KEY_PRESS_EVENT, KEY_RELEASE_EVENT] {
            conn.xtest_fake_input(kind, code, x11rb::CURRENT_TIME, root, 0, 0, 0)?;
            conn.flush()?;
            thread::sleep(Duration::from_millis(8));
        }
    }
    conn.sync()?;
    Ok(())
}

/// Press and release Ctrl+Alt+C through XTEST.
pub fn copy_item() -> Result<()> {
    let (conn, screen) = connect()?;
    let root = conn.setup().roots[screen].root;
    conn.xtest_get_version(2, 2)?
        .reply()
        .context("the X server has no XTEST extension")?;
    let keys = [
        keycode(&conn, XK_CONTROL_L)?,
        keycode(&conn, XK_ALT_L)?,
        keycode(&conn, XK_C)?,
    ];
    let send = |kind: u8, code: u8| -> Result<()> {
        conn.xtest_fake_input(kind, code, x11rb::CURRENT_TIME, root, 0, 0, 0)?;
        conn.flush()?;
        thread::sleep(Duration::from_millis(8));
        Ok(())
    };
    for &k in &keys {
        send(KEY_PRESS_EVENT, k)?;
    }
    for &k in keys.iter().rev() {
        send(KEY_RELEASE_EVENT, k)?;
    }
    conn.sync()?;
    Ok(())
}
