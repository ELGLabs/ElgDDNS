//! Keyboard navigation and click targets share one ordered list.
use crossterm::event::KeyCode;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Setting {
    #[default]
    Timer,
    Profile,
    Color,
    Motion,
    Pixels,
    Mouse,
}

impl Setting {
    pub const ALL: [Self; 6] = [
        Self::Timer,
        Self::Profile,
        Self::Color,
        Self::Motion,
        Self::Pixels,
        Self::Mouse,
    ];

    pub fn key(self) -> KeyCode {
        match self {
            Self::Timer => KeyCode::Char('t'),
            Self::Profile => KeyCode::Char('e'),
            Self::Color => KeyCode::Char('f'),
            Self::Motion => KeyCode::F(3),
            Self::Pixels => KeyCode::F(4),
            Self::Mouse => KeyCode::F(2),
        }
    }

    pub fn labels(self) -> (&'static str, &'static str) {
        match self {
            Self::Timer => ("T", "Timer"),
            Self::Profile => ("E", "Hostname & token"),
            Self::Color => ("F", "Colors"),
            Self::Motion => ("F3", "Animation"),
            Self::Pixels => ("F4", "Pixel mode"),
            Self::Mouse => ("F2", "Mouse"),
        }
    }

    pub fn opens_page(self) -> bool {
        matches!(self, Self::Timer | Self::Profile)
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::Timer => "Enable background sync, change its interval or stop it.",
            Self::Profile => "Edit the hostname and API token. Review DNS changes before saving.",
            Self::Color => "Switch between terminal colors and monochrome for this session.",
            Self::Motion => "Pause or resume the animation for this session.",
            Self::Pixels => "Use ASCII blocks if the logo looks broken in your terminal.",
            Self::Mouse => "Select text in the terminal. Press F2 to restore mouse controls.",
        }
    }

    // Some keys move the highlight. Activation returns the same key that a
    // mouse click produces. Esc, Q and other dashboard keys stay with the caller.
    pub fn navigate(&mut self, key: KeyCode) -> Option<KeyCode> {
        let len = Self::ALL.len();
        let index = Self::ALL.iter().position(|s| s == self).unwrap();
        let next = match key {
            KeyCode::Down | KeyCode::Tab => (index + 1) % len,
            KeyCode::Up | KeyCode::BackTab => (index + len - 1) % len,
            KeyCode::Home | KeyCode::PageUp => 0,
            KeyCode::End | KeyCode::PageDown => len - 1,
            KeyCode::Enter | KeyCode::Char(' ') => return Some(self.key()),
            other => {
                let key = match other {
                    KeyCode::Char(c) => KeyCode::Char(c.to_ascii_lowercase()),
                    _ => other,
                };
                if let Some(item) = Self::ALL.into_iter().find(|item| item.key() == key) {
                    *self = item;
                    return Some(key);
                }
                return None;
            }
        };
        *self = Self::ALL[next];
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn navigation_and_hotkeys_agree() {
        let mut item = Setting::default();
        assert_eq!(item, Setting::Timer);
        for expected in Setting::ALL {
            assert_eq!(item, expected);
            assert_eq!(item.navigate(KeyCode::Enter), Some(expected.key()));
            assert_eq!(item.navigate(KeyCode::Tab), None);
        }
        assert_eq!(item, Setting::Timer);
        item.navigate(KeyCode::Up);
        assert_eq!(item, Setting::Mouse);
        item.navigate(KeyCode::BackTab);
        assert_eq!(item, Setting::Pixels);
        item.navigate(KeyCode::Down);
        assert_eq!(item, Setting::Mouse);
        item.navigate(KeyCode::Home);
        assert_eq!(item, Setting::Timer);
        assert_eq!(item.navigate(KeyCode::Char('E')), Some(KeyCode::Char('e')));
        assert_eq!(item, Setting::Profile);
        assert_eq!(item.navigate(KeyCode::Char('y')), None);
        assert_eq!(item, Setting::Profile);
    }
}
