//! Promail: its own notification sounds, made for it (`assets/sounds/make.py`): short, soft, no
//! louder than Windows' own.

macro_rules! tones {
    ($($name:literal),*) => { [$(($name, include_bytes!(concat!("../../../../assets/sounds/", $name, ".wav")))),*] };
}

const TONES: [(&str, &[u8]); 5] = tones!("quissange", "cristal", "harpa", "brisa", "marimba");

/// The one of these names there is.
pub fn named(name: &str) -> Option<&'static str> {
    TONES.iter().find(|t| t.0 == name).map(|t| t.0)
}

/// Its sound, a WAV file.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn wav(name: &str) -> Option<&'static [u8]> {
    TONES.iter().find(|t| t.0 == name).map(|t| t.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_is_a_whole_wav() {
        for (name, w) in TONES {
            assert!(w.starts_with(b"RIFF") && w.get(8..12) == Some(b"WAVE"), "{name}");
            assert_eq!(u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize + 8, w.len(), "{name}");
            assert!(w.len() < 160_000 && named(name) == Some(name) && wav(name) == Some(w), "{name}");
        }
        assert!(named("windows").is_none());
    }
}
