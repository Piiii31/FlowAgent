//! The microphone button: opens the system's own voice typing, which writes into
//! the box that has the cursor. The app never records or keeps any sound.

/// One key going down or coming up.
#[derive(Clone, Copy)]
// Only Windows reads a key; elsewhere there is nothing to press it with.
#[cfg_attr(not(windows), allow(dead_code))]
struct Key {
    code: u16,
    up: bool,
}

/// Windows and H together open voice typing.
fn win_h() -> [Key; 4] {
    const WINDOWS: u16 = 0x5B;
    const H: u16 = 0x48;
    let key = |code, up| Key { code, up };
    [
        key(WINDOWS, false),
        key(H, false),
        key(H, true),
        key(WINDOWS, true),
    ]
}

#[tauri::command]
pub fn voice_typing() -> Result<(), String> {
    press(win_h())
}

#[cfg(windows)]
fn press(keys: [Key; 4]) -> Result<(), String> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
    };

    let inputs = keys.map(|key| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key.code,
                wScan: 0,
                dwFlags: if key.up { KEYEVENTF_KEYUP } else { 0 },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    });
    // SAFETY: `inputs` holds the four events it says it does, each the size given.
    let sent = unsafe { SendInput(4, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32) };
    match sent {
        4 => Ok(()),
        _ => Err("Windows did not open voice typing. Press Win+H yourself.".into()),
    }
}

#[cfg(not(windows))]
fn press(_keys: [Key; 4]) -> Result<(), String> {
    Err("Voice typing is only offered on Windows.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presses_and_releases_windows_and_h() {
        let strokes: Vec<(u16, bool)> = win_h().iter().map(|k| (k.code, k.up)).collect();
        assert_eq!(
            strokes,
            [(0x5B, false), (0x48, false), (0x48, true), (0x5B, true)]
        );
    }
}
