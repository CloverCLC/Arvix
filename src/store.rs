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

fn config_path() -> Option<PathBuf> {
    Some(exe_dir()?.join(CONFIG))
}

fn read_config() -> String {
    config_path()
        .and_then(|path| fs::read_to_string(path).ok())
        .unwrap_or_default()
}

fn config_field(text: &str, key: &str) -> Option<String> {
    let prefix = format!("{key}=");
    text.lines()
        .find_map(|line| line.trim().strip_prefix(&prefix))
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

/// The folder named by `Arvix.ini`, if any.
fn configured() -> Option<PathBuf> {
    config_field(&read_config(), "data").map(PathBuf::from)
}

fn write_config(data: Option<&Path>, theme: Option<&str>, lang: Option<&str>) -> Result<()> {
    let path = config_path().context("找不到程序所在文件夹")?;
    let mut body = String::new();
    if let Some(data) = data {
        body.push_str(&format!("data={}\n", data.display()));
    }
    if let Some(theme) = theme.filter(|mode| !mode.is_empty()) {
        body.push_str(&format!("theme={theme}\n"));
    }
    if let Some(lang) = lang.filter(|mode| !mode.is_empty()) {
        body.push_str(&format!("lang={lang}\n"));
    }
    if body.is_empty() {
        if path.exists() {
            fs::remove_file(&path)?;
        }
        return Ok(());
    }
    fs::write(&path, body).with_context(|| format!("无法保存设置到 {}", path.display()))
}

fn saved_lang() -> Option<String> {
    config_field(&read_config(), "lang")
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
        let store = Self { root, origin };
        store.take_theme_out_of_data();
        Ok(store)
    }

    /// Older versions kept the appearance in the data folder. Move it beside the program.
    fn take_theme_out_of_data(&self) {
        let old = self.root.join("theme.txt");
        if !old.is_file() {
            return;
        }
        let text = read_config();
        if config_field(&text, "theme").is_none()
            && let Ok(mode) = fs::read_to_string(&old)
        {
            let mode = mode.trim();
            if !mode.is_empty() {
                let data = config_field(&text, "data").map(PathBuf::from);
                let lang = config_field(&text, "lang");
                let _ = write_config(data.as_deref(), Some(mode), lang.as_deref());
            }
        }
        if config_field(&read_config(), "theme").is_some() {
            let _ = fs::remove_file(old);
        }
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
        let theme = config_field(&read_config(), "theme");
        let lang = saved_lang();
        if Some(&to) == default_root().as_ref() {
            write_config(None, theme.as_deref(), lang.as_deref())?;
            self.origin = Origin::Default;
        } else {
            write_config(Some(&to), theme.as_deref(), lang.as_deref())?;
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
        config_field(&read_config(), "theme")
            .or_else(|| fs::read_to_string(self.root.join("theme.txt")).ok())
    }

    pub fn save_theme(&self, mode: &str) {
        let data = config_field(&read_config(), "data").map(PathBuf::from);
        let lang = saved_lang();
        let _ = write_config(data.as_deref(), Some(mode), lang.as_deref());
        let _ = fs::remove_file(self.root.join("theme.txt"));
    }

    pub fn lang(&self) -> crate::lang::Lang {
        crate::lang::Lang::parse(saved_lang().as_deref().unwrap_or("system"))
    }

    pub fn save_lang(&self, lang: crate::lang::Lang) {
        let data = config_field(&read_config(), "data").map(PathBuf::from);
        let theme = config_field(&read_config(), "theme");
        let _ = write_config(data.as_deref(), theme.as_deref(), Some(lang.key()));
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
        assert!(!to.join("theme.txt").exists());
        assert!(!from.exists());
        assert_eq!(remembered, Some(to));
        let _ = fs::remove_dir_all(&base);
    }
}
