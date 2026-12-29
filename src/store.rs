//! Local copies of imported statements, remembered layouts and settings.

use anyhow::{Context, Result, ensure};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process,
};

use crate::ledger;

/// The data folder made beside the executable when no other is chosen.
const DATA_DIR: &str = "ArvixData";
/// Beside the executable; `data=<folder>` names a data folder chosen in settings.
const CONFIG: &str = "Arvix.ini";

/// Imported statements live in `<root>\imports\<content hash>\<original name>`.
pub struct Store {
    pub root: PathBuf,
    /// How `root` was chosen.
    pub origin: Origin,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// Beside the executable.
    Default,
    /// Chosen in settings.
    Custom,
    /// `%APPDATA%\Arvix`, when the executable's folder is not writable.
    AppData,
    /// The `ARVIX_HOME` environment variable; settings cannot change it.
    Env,
}

#[derive(Default)]
pub struct Imported {
    pub added: Vec<String>,
    pub existing: Vec<String>,
    pub failed: Vec<String>,
}

fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3)
    })
}

fn collect(path: &Path, paths: &mut Vec<PathBuf>) -> Result<()> {
    if path.is_dir() {
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if !entry.file_type()?.is_symlink()
                && !name.starts_with(['.', '~'])
                && !matches!(&*name, "target" | "对账结果" | "node_modules")
            {
                collect(&entry.path(), paths)?;
            }
        }
    } else if path.extension().is_some_and(|s| {
        matches!(
            s.to_ascii_lowercase().to_str(),
            Some("csv" | "xls" | "xlsx")
        )
    }) {
        paths.push(path.canonicalize()?);
    }
    Ok(())
}

fn exe_dir() -> Option<PathBuf> {
    Some(env::current_exe().ok()?.parent()?.to_path_buf())
}

/// The data folder beside the executable.
pub fn default_root() -> Option<PathBuf> {
    Some(exe_dir()?.join(DATA_DIR))
}

/// The folder named by `Arvix.ini`, if any.
fn configured() -> Option<PathBuf> {
    let text = fs::read_to_string(exe_dir()?.join(CONFIG)).ok()?;
    text.lines()
        .find_map(|l| l.trim().strip_prefix("data="))
        .map(|s| PathBuf::from(s.trim()))
        .filter(|p| !p.as_os_str().is_empty())
}

/// Where versions before 0.3 kept their data.
fn legacy_roots() -> Vec<PathBuf> {
    let Some(base) = env::var_os("APPDATA").map(PathBuf::from) else {
        return vec![];
    };
    vec![base.join("Arvix"), base.join("Daybook")]
}

fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// Copies `from` to `to` whole or not at all.
fn copy_atomic(from: &Path, to: &Path) -> Result<()> {
    let name = to.file_name().context("无效路径")?.to_string_lossy();
    let temp = to.with_file_name(format!(".{name}.tmp-{}", process::id()));
    let _ = fs::remove_dir_all(&temp);
    copy_dir(from, &temp).inspect_err(|_| {
        let _ = fs::remove_dir_all(&temp);
    })?;
    fs::rename(&temp, to)?;
    Ok(())
}

impl Store {
    pub fn open() -> Result<Self> {
        if let Some(home) = env::var_os("ARVIX_HOME") {
            return Self::at(PathBuf::from(home), Origin::Env);
        }
        if let Some(root) = configured() {
            return Self::at(root, Origin::Custom);
        }
        if let Some(root) = default_root() {
            if !root.exists()
                && let Some(legacy) = legacy_roots()
                    .into_iter()
                    .find(|p| p.join("imports").is_dir())
            {
                let _ = copy_atomic(&legacy, &root);
            }
            if let Ok(store) = Self::at(root, Origin::Default) {
                return Ok(store);
            }
        }
        let root = legacy_roots()
            .into_iter()
            .next()
            .context("找不到可写的数据目录")?;
        Self::at(root, Origin::AppData)
    }

    fn at(root: PathBuf, origin: Origin) -> Result<Self> {
        fs::create_dir_all(root.join("imports"))
            .with_context(|| format!("无法创建 {}", root.display()))?;
        Ok(Self { root, origin })
    }

    /// Moves the saved data to `to` and remembers it for the next start.
    /// Statements already in `to` are kept; the old copies are removed.
    pub fn relocate(&mut self, to: &Path) -> Result<()> {
        ensure!(
            self.origin != Origin::Env,
            "数据目录由 ARVIX_HOME 环境变量指定，无法在这里修改"
        );
        let to = std::path::absolute(to)?;
        if to == self.root {
            return Ok(());
        }
        ensure!(!to.starts_with(&self.root), "新位置不能在当前数据目录里面");
        let imports = to.join("imports");
        fs::create_dir_all(&imports).with_context(|| format!("无法写入 {}", to.display()))?;
        for dir in fs::read_dir(self.imports())?.flatten() {
            let target = imports.join(dir.file_name());
            if !dir.file_name().to_string_lossy().starts_with('.') && !target.exists() {
                copy_atomic(&dir.path(), &target)?;
            }
        }
        let theme = self.root.join("theme.txt");
        if theme.is_file() && !to.join("theme.txt").exists() {
            fs::copy(&theme, to.join("theme.txt"))?;
        }
        let config = exe_dir().context("找不到程序所在文件夹")?.join(CONFIG);
        if Some(&to) == default_root().as_ref() {
            if config.exists() {
                fs::remove_file(&config)?;
            }
            self.origin = Origin::Default;
        } else {
            fs::write(&config, format!("data={}\n", to.display()))
                .with_context(|| format!("无法保存设置到 {}", config.display()))?;
            self.origin = Origin::Custom;
        }
        let old = std::mem::replace(&mut self.root, to);
        let _ = fs::remove_dir_all(old.join("imports"));
        let _ = fs::remove_file(old.join("theme.txt"));
        let _ = fs::remove_dir(&old);
        Ok(())
    }

    fn imports(&self) -> PathBuf {
        self.root.join("imports")
    }

    pub fn maps(&self) -> Vec<crate::ledger::Map> {
        crate::ledger::guess::load_maps(&self.root.join("formats.txt"))
    }

    pub fn remember(&self, map: crate::ledger::Map) -> Result<()> {
        let mut maps = self.maps();
        maps.retain(|m| m.header != map.header);
        maps.push(map);
        crate::ledger::guess::save_maps(&self.root.join("formats.txt"), &maps)
    }

    pub fn files(&self) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for dir in fs::read_dir(self.imports()).into_iter().flatten().flatten() {
            if dir.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            for file in fs::read_dir(dir.path()).into_iter().flatten().flatten() {
                if file.path().is_file() {
                    out.push(file.path());
                }
            }
        }
        out.sort_by_key(|p| p.file_name().map(|n| n.to_os_string()));
        out
    }

    pub fn gather(inputs: &[PathBuf]) -> (Vec<PathBuf>, Vec<String>) {
        let mut paths = Vec::new();
        let mut failed = Vec::new();
        for p in inputs {
            if let Err(e) = collect(p, &mut paths) {
                failed.push(format!("{}：{e:#}", p.display()));
            }
        }
        paths.sort();
        paths.dedup();
        (paths, failed)
    }

    pub fn import(&self, inputs: &[PathBuf]) -> Imported {
        let mut result = Imported::default();
        let (paths, failed) = Self::gather(inputs);
        result.failed = failed;
        if paths.is_empty() && result.failed.is_empty() {
            result
                .failed
                .push("没有找到 CSV、XLS 或 XLSX 账单文件".into());
        }
        for path in paths {
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            match self.copy_in(&path, &name) {
                Ok(true) => result.added.push(name),
                Ok(false) => result.existing.push(name),
                Err(e) => result.failed.push(format!("{name}：{e:#}")),
            }
        }
        result
    }

    fn copy_in(&self, path: &Path, name: &str) -> Result<bool> {
        ledger::parse_any(path, 0, &self.maps())?;
        let bytes = fs::read(path)?;
        let dir = self.imports().join(format!("{:016x}", fnv(&bytes)));
        if dir.exists() {
            return Ok(false);
        }
        let temp = self.imports().join(format!(".tmp-{}", process::id()));
        let _ = fs::remove_dir_all(&temp);
        fs::create_dir_all(&temp)?;
        fs::write(temp.join(name), &bytes)?;
        fs::rename(&temp, &dir)?;
        Ok(true)
    }

    pub fn remove(&self, file: &Path) -> Result<()> {
        let dir = file.parent().context("无效路径")?;
        ensure!(
            dir.parent() == Some(&*self.imports()),
            "只能移除已导入的账单"
        );
        fs::remove_dir_all(dir)?;
        Ok(())
    }

    pub fn clear(&self) -> Result<()> {
        fs::remove_dir_all(self.imports())?;
        fs::create_dir_all(self.imports())?;
        Ok(())
    }

    pub fn theme(&self) -> Option<String> {
        fs::read_to_string(self.root.join("theme.txt")).ok()
    }

    pub fn save_theme(&self, mode: &str) {
        let _ = fs::write(self.root.join("theme.txt"), mode);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relocate_moves_imports_and_remembers_the_folder() {
        let base = env::temp_dir().join(format!("arvix-relocate-{}", process::id()));
        let (from, to) = (base.join("from"), base.join("to"));
        let mut store = Store::at(from.clone(), Origin::Custom).unwrap();
        fs::create_dir_all(from.join("imports").join("0001")).unwrap();
        fs::write(from.join("imports").join("0001").join("bill.csv"), "x").unwrap();
        fs::write(from.join("theme.txt"), "dark").unwrap();

        let moved = store.relocate(&to);
        let remembered = configured();
        let _ = fs::remove_file(exe_dir().unwrap().join(CONFIG));
        moved.unwrap();

        assert_eq!(store.root, to);
        assert!(to.join("imports").join("0001").join("bill.csv").is_file());
        assert!(to.join("theme.txt").is_file());
        assert!(!from.exists());
        assert_eq!(remembered, Some(to));
        let _ = fs::remove_dir_all(&base);
    }
}
