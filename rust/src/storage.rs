use std::{
    fs,
    io::{self, Write},
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
};
use tempfile::NamedTempFile;

pub fn atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    let parent = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    fs::create_dir_all(parent)?;
    let mut f = NamedTempFile::new_in(parent)?;
    f.write_all(data)?;
    f.as_file().sync_all()?;
    f.persist(path)?;
    Ok(())
}
fn copy(src: &Path, dst: &Path) -> io::Result<()> {
    let m = fs::symlink_metadata(src)?;
    if m.file_attributes() & 0x400 != 0 {
        return Err(io::Error::other("Pasta ou arquivo vinculado no save."));
    }
    if m.is_dir() {
        fs::create_dir_all(dst)?;
        for e in fs::read_dir(src)? {
            let e = e?;
            copy(&e.path(), &dst.join(e.file_name()))?;
        }
    } else {
        fs::copy(src, dst)?;
    }
    Ok(())
}
pub fn switch(root: &Path, id: &str) -> io::Result<()> {
    let title = root.join("data/7952987A");
    let active = title.join("saves");
    let history = title.join("launcher-backups");
    fs::create_dir_all(&history)?;
    let _gate = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .share_mode(0)
        .open(history.join("operation.lock"))?;
    let stage = tempfile::Builder::new()
        .prefix("stage-")
        .tempdir_in(&history)?;
    if id == "island" {
        if active.exists() {
            copy(&active, stage.path())?;
        }
        let mut replaced = std::collections::HashSet::new();
        for &(name, bytes) in crate::island::FILES {
            let group = name.split('/').take(3).collect::<Vec<_>>().join("/");
            if replaced.insert(group.clone()) {
                let dir = stage.path().join(group);
                if dir.exists() {
                    fs::remove_dir_all(dir)?;
                }
            }
            let dest = stage.path().join(name);
            fs::create_dir_all(dest.parent().unwrap())?;
            fs::write(dest, bytes)?;
        }
    } else {
        if !id
            .strip_prefix("backup-")
            .is_some_and(|n| n.len() == 17 && n.bytes().all(|b| b.is_ascii_digit()))
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        copy(&history.join(id), stage.path())?;
    }
    let backup = history.join(
        chrono::Utc::now()
            .format("backup-%Y%m%d%H%M%S%3f")
            .to_string(),
    );
    let had = active.exists();
    if had {
        fs::rename(&active, &backup)?;
    }
    if let Err(e) = fs::rename(stage.path(), &active) {
        if had {
            fs::rename(backup, active)?;
        }
        return Err(e);
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restore_selected_and_keep_previous() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let title = root.join("data/7952987A");
        let save = title.join("saves");
        fs::create_dir_all(&save).unwrap();
        fs::write(save.join("progress"), b"mine").unwrap();
        switch(root, "island").unwrap();
        assert_eq!(
            crate::save_points(&save).first().map(|point| point.title.as_str()),
            Some("Island Dreams")
        );
        let points = crate::save_points(&save);
        assert_eq!(points.len(), 2);
        assert!(points.iter().all(|point| {
            point.progress.is_some_and(|progress| (progress - 9.9).abs() < 0.01)
        }));
        let backup = fs::read_dir(title.join("launcher-backups"))
            .unwrap()
            .flatten()
            .find(|e| e.file_name().to_string_lossy().starts_with("backup-"))
            .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(4));
        switch(root, &backup.file_name().to_string_lossy()).unwrap();
        assert_eq!(fs::read(save.join("progress")).unwrap(), b"mine");
        assert!(switch(root, "../saves").is_err());
    }
}
