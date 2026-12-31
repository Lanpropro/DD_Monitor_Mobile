use crate::model::Dock;
use std::{fs, io, path::Path};

const FILE: &str = "dock-style";

pub fn load(dir: &Path) -> Dock {
    match fs::read(dir.join(FILE)).as_deref() {
        Ok(b"drawer") => Dock::Drawer,
        Ok(b"tabs") => Dock::Tabs,
        _ => Dock::Bar,
    }
}

pub fn save(dir: &Path, dock: Dock) -> io::Result<()> {
    let value = match dock {
        Dock::Bar => "bar",
        Dock::Drawer => "drawer",
        Dock::Tabs => "tabs",
    };
    fs::create_dir_all(dir)?;
    fs::write(dir.join(FILE), value)
}

use crate::profile::Preferences;
pub fn read_options(dir: &Path) -> Option<(Preferences, bool)> {
    let bytes = fs::read(dir.join("display-v1")).ok()?;
    let [bits, timeout, a, b, c, shown] = <[u8; 6]>::try_from(bytes).ok()?;
    let mut check = [a, b, c];
    check.sort();
    if check != [0, 1, 2] || !matches!(timeout, 5 | 10 | 15) {
        return None;
    }
    Some((
        Preferences {
            light: bits & 1 != 0,
            labels: bits & 2 != 0,
            reverse: bits & 4 != 0,
            reduced: bits & 8 != 0,
            auto_picture: bits & 32 != 0,
            timeout: timeout.into(),
            order: [a, b, c].map(usize::from),
            shown: [1, 2, 4].map(|b| shown & b != 0),
        },
        bits & 16 != 0,
    ))
}
pub fn save_options(dir: &Path, p: Preferences, auto: bool) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let bits = p.light as u8
        | ((p.labels as u8) << 1)
        | ((p.reverse as u8) << 2)
        | ((p.reduced as u8) << 3)
        | ((auto as u8) << 4)
        | ((p.auto_picture as u8) << 5);
    let [a, b, c] = p.order.map(|i| i as u8);
    let shown = p
        .shown
        .iter()
        .enumerate()
        .fold(0, |n, (i, s)| n | ((*s as u8) << i));
    fs::write(
        dir.join("display-v1"),
        [bits, p.timeout as u8, a, b, c, shown],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dock_preference_round_trip_and_invalid_data_fallback() -> io::Result<()> {
        let dir = std::env::temp_dir().join(format!("ddm-dock-{}", std::process::id()));
        fs::create_dir(&dir)?;
        assert_eq!(load(&dir), Dock::Bar);
        for dock in [Dock::Drawer, Dock::Tabs, Dock::Bar] {
            save(&dir, dock)?;
            assert_eq!(load(&dir), dock);
        }
        fs::write(dir.join(FILE), b"drawer\xff")?;
        assert_eq!(load(&dir), Dock::Bar);
        fs::write(dir.join("display-v1"), [18, 5, 0, 1, 2, 7])?;
        assert!(!read_options(&dir).unwrap().0.auto_picture);
        let p = Preferences {
            light: true,
            auto_picture: true,
            timeout: 15,
            shown: [false, true, false],
            order: [2, 0, 1],
            ..Default::default()
        };
        save_options(&dir, p, false)?;
        assert_eq!(read_options(&dir), Some((p, false)));
        fs::write(dir.join("display-v1"), [1, 5, 4, 0, 1, 2])?;
        assert!(read_options(&dir).is_none());
        fs::remove_file(dir.join("display-v1"))?;
        fs::remove_file(dir.join(FILE))?;
        fs::remove_dir(dir)
    }
}
