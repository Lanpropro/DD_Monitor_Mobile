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
        fs::remove_file(dir.join(FILE))?;
        fs::remove_dir(dir)
    }
}
