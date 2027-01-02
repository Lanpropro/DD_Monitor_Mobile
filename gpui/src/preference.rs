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

use crate::profile::{Preferences, MODULE_LIMIT};
pub fn read_options(dir: &Path) -> Option<(Preferences, bool)> {
    let bytes = fs::read(dir.join("display-v1")).ok()?;
    // Existing six-byte files predate per-module display limits.
    let (header, extra) = bytes.split_at_checked(6)?;
    let [bits, timeout, a, b, c, shown] = <[u8; 6]>::try_from(header).ok()?;
    let limits = if extra.is_empty() {
        Preferences::default().limits
    } else {
        extra.try_into().ok()?
    };
    if !limits.iter().all(|n| (1..=MODULE_LIMIT).contains(n)) {
        return None;
    }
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
            limits,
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
    let [recent, sets, frequent] = p.limits;
    fs::write(
        dir.join("display-v1"),
        [
            bits,
            p.timeout as u8,
            a,
            b,
            c,
            shown,
            recent,
            sets,
            frequent,
        ],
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
        let (old, auto) = read_options(&dir).unwrap();
        assert!(auto);
        assert!(old.labels);
        assert!(Preferences::default().labels);
        assert!(!old.auto_picture);
        assert_eq!(old.limits, [12, 12, 16]);
        let p = Preferences {
            light: true,
            labels: false,
            auto_picture: true,
            timeout: 15,
            shown: [false, true, false],
            order: [2, 0, 1],
            limits: [1, 9, MODULE_LIMIT],
            ..Default::default()
        };
        save_options(&dir, p, false)?;
        assert_eq!(read_options(&dir), Some((p, false)));
        for extra in [&[1, 2][..], &[0, 2, 3], &[1, 2, 17], &[1, 2, 3, 4]] {
            let mut data = vec![18, 5, 0, 1, 2, 7];
            data.extend_from_slice(extra);
            fs::write(dir.join("display-v1"), data)?;
            assert!(read_options(&dir).is_none());
        }
        fs::write(dir.join("display-v1"), [1, 5, 4, 0, 1, 2])?;
        assert!(read_options(&dir).is_none());
        fs::remove_file(dir.join("display-v1"))?;
        fs::remove_file(dir.join(FILE))?;
        fs::remove_dir(dir)
    }
}
