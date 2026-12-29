//! What Plasma keeps in `kdeglobals`: colors, font and icons.
use std::{env, fs, path::PathBuf};

pub struct Kde(pub String);

impl Kde {
    /// Empty on other desktops: then everything takes its default.
    pub fn read() -> Self {
        let home = env::var_os("XDG_CONFIG_HOME").map_or_else(|| PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".config"), PathBuf::from);
        Kde(fs::read_to_string(home.join("kdeglobals")).unwrap_or_default())
    }

    pub fn get(&self, section: &str, key: &str) -> Option<&str> {
        let mut lines = self.0.lines().skip_while(|l| *l != format!("[{section}]")).skip(1).take_while(|l| !l.starts_with('['));
        lines.find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
    }

    /// As 0xRRGGBB.
    pub fn color(&self, section: &str, key: &str, default: u32) -> u32 {
        let read = |s: &str| {
            if let Some(hex) = s.strip_prefix('#') {
                return u32::from_str_radix(hex.get(hex.len().checked_sub(6)?..)?, 16).ok();
            }
            let v: Vec<u32> = s.split(',').take(3).map(|n| n.trim().parse::<u8>().map(u32::from)).collect::<Result<_, _>>().ok()?;
            (v.len() == 3).then(|| v[0] << 16 | v[1] << 8 | v[2])
        };
        self.get(&format!("Colors:{section}"), key).and_then(read).unwrap_or(default)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_colors_of_plasma() {
        let kde = Kde("[Colors:View]\nBackgroundNormal=#131318\nForegroundNormal=228,225,233\nX=broken\n[General]\nfont=Noto Sans,11".into());
        assert_eq!(kde.color("View", "BackgroundNormal", 0), 0x131318);
        assert_eq!(kde.color("View", "ForegroundNormal", 0), 0xe4e1e9);
        assert_eq!(kde.color("View", "X", 0xff0000), 0xff0000);
        assert_eq!(kde.color("Window", "BackgroundNormal", 0xff0000), 0xff0000);
        assert_eq!(kde.get("General", "font"), Some("Noto Sans,11"));
    }
}
