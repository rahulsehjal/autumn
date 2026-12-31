//! The two colours that everything of Autumn is made of: ink and paper.
use crate::paint::Color;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::core::w;

/// Warm black, and warm white.
pub const INK: [f32; 3] = [0.071, 0.067, 0.063];
pub const PAPER: [f32; 3] = [0.957, 0.945, 0.929];

/// How strong writing is. There are no other shades.
pub const FIRST: f32 = 1.0;
pub const SECOND: f32 = 0.62;
pub const THIRD: f32 = 0.40;
/// Areas that can be clicked, the same below the mouse, a quiet group of rows,
/// and fine lines.
pub const BUTTON: f32 = 0.12;
pub const HOVER: f32 = 0.20;
pub const GROUP: f32 = 0.06;
pub const LINE: f32 = 0.10;

/// What lies below, and what is written on it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    /// Paper on ink.
    Dark,
    /// Ink on paper.
    Light,
}

impl Tone {
    pub fn ground(self) -> [f32; 3] {
        if self == Self::Dark { INK } else { PAPER }
    }

    pub fn writing(self) -> [f32; 3] {
        if self == Self::Dark { PAPER } else { INK }
    }

    pub fn other(self) -> Self {
        if self == Self::Dark { Self::Light } else { Self::Dark }
    }

    /// The colour to write with, as strong as this: `FIRST`, `SECOND` and so on.
    pub fn ink(self, strength: f32) -> Color {
        let [r, g, b] = self.writing();
        [r, g, b, strength]
    }

    /// The colour of what lies below.
    pub fn paper(self, opacity: f32) -> Color {
        let [r, g, b] = self.ground();
        [r, g, b, opacity]
    }

    /// The writing so strong on the ground, as one colour without opacity.
    pub fn solid(self, strength: f32) -> Color {
        let (a, b) = (self.ground(), self.writing());
        let mix = |i: usize| a[i] + (b[i] - a[i]) * strength;
        [mix(0), mix(1), mix(2), 1.0]
    }
}

/// What the user has chosen.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Look {
    /// As the apps of Windows.
    #[default]
    Auto,
    Dark,
    Light,
}

impl Look {
    pub const ALL: [Self; 3] = [Self::Auto, Self::Dark, Self::Light];

    pub fn id(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    pub fn from_id(id: &str) -> Self {
        Self::ALL.into_iter().find(|l| l.id() == id).unwrap_or_default()
    }

    pub fn tone(self) -> Tone {
        match self {
            Self::Dark => Tone::Dark,
            Self::Light => Tone::Light,
            Self::Auto => windows_tone(),
        }
    }
}

/// Whether the apps of Windows are light or dark.
pub fn windows_tone() -> Tone {
    let (mut light, mut size) = (0u32, 4u32);
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), w!("AppsUseLightTheme"), RRF_RT_REG_DWORD, None,
            Some((&raw mut light).cast()), Some(&mut size),
        )
    };
    // Windows is light until somebody changes it.
    if read.is_ok() && light == 0 { Tone::Dark } else { Tone::Light }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writing_can_be_read_on_its_ground() {
        for t in [Tone::Dark, Tone::Light] {
            let light = |c: [f32; 3]| {
                let part = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
                0.2126 * part(c[0]) + 0.7152 * part(c[1]) + 0.0722 * part(c[2])
            };
            let contrast = |strength: f32| {
                let s = t.solid(strength);
                let (a, b) = (light([s[0], s[1], s[2]]), light(t.ground()));
                (a.max(b) + 0.05) / (a.min(b) + 0.05)
            };
            assert!(contrast(FIRST) > 15.0 && contrast(SECOND) > 4.5, "{t:?}: {} {}", contrast(FIRST), contrast(SECOND));
            assert_eq!(t.other().ground(), t.writing());
        }
        let _ = windows_tone();
        assert_eq!((Look::from_id("dark"), Look::from_id("?")), (Look::Dark, Look::Auto));
    }
}
