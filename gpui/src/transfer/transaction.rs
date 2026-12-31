//! A private write-ahead copy protects the small set of local files affected by
//! an import. User documents never supply filenames or paths.
use super::*;
use crate::{catalog, preference, snapshot};
use std::{
    fs,
    io::{self, Write},
    path::Path,
};

const FILES: [&str; 4] = [
    "follows-v1.json",
    "wall-v1.json",
    "chat-v1.json",
    "display-v1",
];
const ACTIVE: &str = "import-v1.rollback";
const TEMP: &str = "import-v1.pending";

fn write(dir: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    let tmp = dir.join(TEMP);
    let mut file = fs::File::create(&tmp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(tmp, dir.join(name))
}
fn clear(dir: &Path) -> io::Result<()> {
    fs::remove_file(dir.join(ACTIVE))
}
fn begin(dir: &Path, touched: [bool; 4]) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    if dir.join(ACTIVE).try_exists()? {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    let mut before = Vec::new();
    for (name, yes) in FILES.iter().zip(touched) {
        if !yes {
            before.push(None);
            continue;
        }
        let bytes = match fs::read_to_string(dir.join(name)) {
            Ok(s) => Some(s),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        before.push(bytes);
    }
    write(dir, ACTIVE, &serde_json::to_vec(&(touched, before))?)
}
pub fn recover(dir: &Path) -> io::Result<()> {
    let src = dir.join(ACTIVE);
    if !src.try_exists()? {
        return Ok(());
    }
    let (touched, before): ([bool; 4], [Option<String>; 4]) =
        serde_json::from_slice(&fs::read(src)?)?;
    for ((name, old), yes) in FILES.iter().zip(before).zip(touched) {
        if !yes {
            continue;
        }
        if let Some(s) = old {
            write(dir, name, s.as_bytes())?;
        } else if dir.join(name).try_exists()? {
            fs::remove_file(dir.join(name))?;
        }
    }
    clear(dir)
}

pub fn commit(
    dir: &Path,
    plan: &Plan,
    w: &Wall,
    prefs: &Preferences,
    scope: [bool; 6],
) -> Result<()> {
    let touched = [
        scope[0] || scope[1] || scope[4],
        plan.layouts != w.layouts,
        plan.chat != *prefs,
        plan.light != w.profile.prefs.light,
    ];
    if !touched.contains(&true) {
        return Ok(());
    }
    if touched[0] && catalog::load(dir).is_err()
        || touched[1] && snapshot::load(dir).is_err()
        || touched[2] && Preferences::load(dir).is_err()
        || touched[3] && dir.join("display-v1").exists() && preference::read_options(dir).is_none()
    {
        return Err("原有数据不可读，已停止导入并保留原件");
    }
    begin(dir, touched).map_err(|_| "无法创建本机恢复副本，未导入")?;
    let apply = || -> io::Result<()> {
        if touched[0] {
            catalog::save(dir, &plan.catalog)?;
        }
        if touched[1] {
            let mut wall = w.clone();
            wall.layouts = plan.layouts.clone();
            let bytes = wall.encode()?;
            snapshot::save(dir, &bytes)?;
        }
        if touched[2] {
            plan.chat.save(dir)?;
        }
        if touched[3] {
            let mut display = w.profile.prefs;
            display.light = plan.light;
            preference::save_options(dir, display, w.auto_hide)?;
        }
        clear(dir)
    };
    if apply().is_err() {
        recover(dir).map_err(|_| "导入中断，已保留恢复副本。请清理存储空间后重新打开应用")?;
        return Err("保存失败，本机数据已还原");
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interrupted_import_restores_originals_before_loading_and_leaves_unselected_files() {
        let dir = std::env::temp_dir().join(format!("ddm-transfer-reset-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(FILES[0]), b"original").unwrap();
        begin(&dir, [true, true, false, false]).unwrap();
        assert!(begin(&dir, [true; 4]).is_err());
        for file in &FILES[..3] {
            fs::write(dir.join(file), b"new").unwrap();
        }
        recover(&dir).unwrap();
        recover(&dir).unwrap();
        assert_eq!(fs::read(dir.join(FILES[0])).unwrap(), b"original");
        assert!(!dir.join(FILES[1]).exists());
        assert_eq!(fs::read(dir.join(FILES[2])).unwrap(), b"new");
        fs::remove_file(dir.join(FILES[0])).unwrap();
        fs::remove_file(dir.join(FILES[2])).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
