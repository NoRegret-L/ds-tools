//! Copy legacy data on the first invocation without replacing existing data.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

const LEGACY: &str = "seekfetch";
const CURRENT: &str = "ds-tools";

pub fn run() -> Result<()> {
    for base in [dirs::config_dir(), dirs::cache_dir(), dirs::data_dir()]
        .into_iter()
        .flatten()
    {
        migrate(&base).with_context(|| format!("cannot migrate {}", base.display()))?;
    }
    Ok(())
}

fn exists(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(err) => Err(err.into()),
    }
}

fn private_dir(path: &Path) -> std::io::Result<()> {
    #[allow(unused_mut)]
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path)
}

fn copy_tree(source: &Path, target: &Path) -> Result<()> {
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let destination = target.join(entry.file_name());
        if ty.is_dir() {
            private_dir(&destination)?;
            copy_tree(&entry.path(), &destination)?;
        } else if ty.is_file() {
            fs::copy(entry.path(), destination)?;
        }
        // Symlinks and special files are not followed or copied.
    }
    Ok(())
}

fn migrate(base: &Path) -> Result<()> {
    let source = base.join(LEGACY);
    let target = base.join(CURRENT);
    // Do not resurrect cleared credentials or overwrite existing data.
    if exists(&target)? || !exists(&source)? {
        return Ok(());
    }
    if !fs::symlink_metadata(&source)?.is_dir() {
        anyhow::bail!("legacy data path is not a regular directory");
    }

    // Stage in the same filesystem, then rename after a complete copy.
    let staging = base.join(format!(".ds-tools-migrate-{:016x}", rand::random::<u64>()));
    private_dir(&staging)?;
    let result = (|| -> Result<()> {
        copy_tree(&source, &staging)?;
        if exists(&target)? {
            return Ok(());
        }
        match fs::rename(&staging, &target) {
            Ok(()) => Ok(()),
            Err(_) if exists(&target)? => Ok(()),
            Err(err) => Err(err.into()),
        }
    })();
    // Only our own staging directory is removed; legacy data remains intact.
    if staging.is_dir() {
        fs::remove_dir_all(&staging)?;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_once_without_overwriting_or_removing_legacy() {
        let base = std::env::temp_dir().join(format!(
            "ds-tools-migration-test-{:016x}",
            rand::random::<u64>()
        ));
        private_dir(&base).unwrap();
        let source = base.join(LEGACY);
        let target = base.join(CURRENT);
        private_dir(&source).unwrap();
        fs::write(source.join("credentials"), b"encrypted-old").unwrap();
        private_dir(&source.join("search")).unwrap();
        fs::write(source.join("search").join("entry.json"), b"{}").unwrap();

        migrate(&base).unwrap();
        assert_eq!(
            fs::read(target.join("credentials")).unwrap(),
            b"encrypted-old"
        );
        assert_eq!(
            fs::read(target.join("search").join("entry.json")).unwrap(),
            b"{}"
        );
        fs::write(target.join("credentials"), b"new").unwrap();
        migrate(&base).unwrap();
        assert_eq!(fs::read(target.join("credentials")).unwrap(), b"new");
        fs::remove_file(target.join("credentials")).unwrap();
        migrate(&base).unwrap();
        assert!(!target.join("credentials").exists());
        assert_eq!(
            fs::read(source.join("credentials")).unwrap(),
            b"encrypted-old"
        );

        fs::remove_dir_all(base).unwrap();
    }
}
