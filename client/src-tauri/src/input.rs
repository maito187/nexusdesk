//! Windows input injection (`SendInput` / `SetCursorPos`) with RAII key and button release.

use anyhow::{anyhow, bail, ensure, Result};
use screenshots::{display_info::DisplayInfo, Screen};
use std::{
    collections::HashSet,
    time::{Duration, Instant},
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::SetCursorPos;

const MAX_WHEEL_DELTA: i32 = 1200;
const BUTTON_WHEEL: u8 = 3;
const DISPLAY_CACHE_TTL: Duration = Duration::from_secs(2);

/// Tracks pressed virtual keys and mouse buttons so they are released if the session drops.
#[derive(Default)]
pub struct InputGuard {
    keys: HashSet<u16>,
    buttons: HashSet<u8>,
    cached_display: Option<(DisplayInfo, Instant)>,
}

fn is_allowed_vk(vk: u16) -> bool {
    matches!(
        vk,
        8 | 9 | 13 | 16..=18 | 27 | 32..=40 | 46 | 48..=90 | 96..=123 | 186..=222
    )
}

fn emit(value: INPUT) -> Result<()> {
    ensure!(
        unsafe { SendInput(1, &value, std::mem::size_of::<INPUT>() as i32) } == 1,
        "Windows rechazó la entrada (posible restricción UIPI)"
    );
    Ok(())
}

fn send_key_event(vk: u16, down: bool) -> Result<()> {
    let mut value: INPUT = unsafe { std::mem::zeroed() };
    value.r#type = INPUT_KEYBOARD;
    value.Anonymous.ki = KEYBDINPUT {
        wVk: vk,
        wScan: 0,
        dwFlags: if down { 0 } else { KEYEVENTF_KEYUP },
        time: 0,
        dwExtraInfo: 0,
    };
    emit(value)
}

fn send_mouse_event(button: u8, down: bool, wheel: i32) -> Result<()> {
    let flags = match (button, down) {
        (0, true) => MOUSEEVENTF_LEFTDOWN,
        (0, false) => MOUSEEVENTF_LEFTUP,
        (2, true) => MOUSEEVENTF_RIGHTDOWN,
        (2, false) => MOUSEEVENTF_RIGHTUP,
        (BUTTON_WHEEL, _) => MOUSEEVENTF_WHEEL,
        _ => bail!("Botón no permitido"),
    };
    let mut value: INPUT = unsafe { std::mem::zeroed() };
    value.r#type = INPUT_MOUSE;
    value.Anonymous.mi = MOUSEINPUT {
        dx: 0,
        dy: 0,
        mouseData: wheel as u32,
        dwFlags: flags,
        time: 0,
        dwExtraInfo: 0,
    };
    emit(value)
}

impl InputGuard {
    /// Injects an allowed virtual-key press or release on the host desktop.
    pub fn key(&mut self, vk: u16, down: bool) -> Result<()> {
        ensure!(is_allowed_vk(vk), "Tecla no permitida");
        send_key_event(vk, down)?;
        if down {
            self.keys.insert(vk);
        } else {
            self.keys.remove(&vk);
        }
        Ok(())
    }

    fn primary_display(&mut self) -> Result<DisplayInfo> {
        if let Some((display, at)) = self.cached_display {
            if at.elapsed() < DISPLAY_CACHE_TTL {
                return Ok(display);
            }
        }
        let screen = Screen::all()?
            .into_iter()
            .find(|s| s.display_info.is_primary)
            .ok_or_else(|| anyhow!("Sin monitor principal"))?;
        self.cached_display = Some((screen.display_info, Instant::now()));
        Ok(screen.display_info)
    }

    /// Moves the cursor using normalized `[0.0, 1.0]` coordinates and dispatches optional clicks/wheel events.
    pub fn pointer(
        &mut self,
        x: f64,
        y: f64,
        button: Option<u8>,
        down: bool,
        wheel: i32,
    ) -> Result<()> {
        ensure!(
            x.is_finite() && y.is_finite() && (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y),
            "Coordenadas inválidas"
        );
        let display = self.primary_display()?;
        ensure!(
            unsafe {
                SetCursorPos(
                    display.x + (x * (display.width - 1) as f64) as i32,
                    display.y + (y * (display.height - 1) as f64) as i32,
                )
            } != 0,
            "No se pudo mover el cursor"
        );

        if let Some(btn) = button {
            send_mouse_event(btn, down, 0)?;
            if down {
                self.buttons.insert(btn);
            } else {
                self.buttons.remove(&btn);
            }
        }
        if wheel != 0 {
            send_mouse_event(
                BUTTON_WHEEL,
                false,
                wheel.clamp(-MAX_WHEEL_DELTA, MAX_WHEEL_DELTA),
            )?;
        }
        Ok(())
    }
}

impl Drop for InputGuard {
    fn drop(&mut self) {
        for vk in self.keys.drain() {
            let _ = send_key_event(vk, false);
        }
        for btn in self.buttons.drain() {
            let _ = send_mouse_event(btn, false, 0);
        }
    }
}
