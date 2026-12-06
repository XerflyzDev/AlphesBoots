use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN,
};

/// Win32 `RegisterHotKey` chord (always includes `MOD_NOREPEAT` so holding down
/// the chord never flaps Boost ON/OFF repeatedly).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Win32Hotkey {
    pub modifiers: HOT_KEY_MODIFIERS,
    pub vk: u32,
    pub display: String,
}

impl Win32Hotkey {
    /// Default fallback chord (`Ctrl+Alt+B`).
    pub fn default_toggle() -> Self {
        Self::parse(alphes_ipc::DEFAULT_HOTKEY).unwrap_or_else(|| Self {
            modifiers: MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
            vk: u32::from(b'B'),
            display: alphes_ipc::DEFAULT_HOTKEY.to_string(),
        })
    }

    /// Converts a hotkey string parsed by `alphes_ipc::parse_hotkey` into Win32
    /// `RegisterHotKey` modifiers (`MOD_* | MOD_NOREPEAT`) and virtual-key code.
    pub fn parse(spec: &str) -> Option<Self> {
        let parsed = alphes_ipc::parse_hotkey(spec)?;
        let mut modifiers = MOD_NOREPEAT;
        if parsed.ctrl {
            modifiers |= MOD_CONTROL;
        }
        if parsed.alt {
            modifiers |= MOD_ALT;
        }
        if parsed.shift {
            modifiers |= MOD_SHIFT;
        }
        if parsed.win {
            modifiers |= MOD_WIN;
        }

        Some(Self {
            modifiers,
            vk: parsed.vk,
            display: parsed.normalized,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_default_hotkey_with_norepeat() {
        let hk = Win32Hotkey::parse("Ctrl+Alt+B").expect("valid hotkey");
        assert_eq!(hk.modifiers, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT);
        assert_eq!(hk.vk, u32::from(b'B'));
        assert_eq!(hk.display, "Ctrl+Alt+B");
    }

    #[test]
    fn converts_shift_function_hotkey() {
        let hk = Win32Hotkey::parse("ctrl + shift + f9").expect("valid hotkey");
        assert_eq!(hk.modifiers, MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT);
        assert_eq!(hk.vk, 0x78);
        assert_eq!(hk.display, "Ctrl+Shift+F9");
    }

    #[test]
    fn rejects_invalid_or_unmodified_hotkey() {
        assert!(Win32Hotkey::parse("B").is_none());
        assert!(Win32Hotkey::parse("").is_none());
        assert!(Win32Hotkey::parse("Ctrl+Alt").is_none());
    }
}
