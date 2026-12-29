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
/// Written by the installer beside `arvix.exe`. Portable copies do not have it.
const INSTALL_MARK: &str = "Arvix.install";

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

/// True when this copy was installed by Setup.
pub fn installed() -> bool {
    exe_dir()
        .map(|dir| dir.join(INSTALL_MARK).is_file())
        .unwrap_or(false)
}

/// Uninstaller written beside an installed copy.
pub fn uninstaller() -> Option<PathBuf> {
    if !installed() {
        return None;
    }
    let path = exe_dir()?.join("uninstall.exe");
    path.is_file().then_some(path)
}

fn appdata_root() -> Option<PathBuf> {
    env::var_os("APPDATA").map(|base| PathBuf::from(base).join("Arvix"))
}

/// Portable copies keep data beside the executable. Installed copies use AppData.
pub fn default_root() -> Option<PathBuf> {
    if installed() {
        appdata_root()
    } else {
        Some(exe_dir()?.join(DATA_DIR))
    }
}

fn config_path() -> Option<PathBuf> {
    if installed() {
        appdata_root().map(|dir| dir.join(CONFIG))
    } else {
        Some(exe_dir()?.join(CONFIG))
    }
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

/// Settings kept beside the program. Missing keys keep the defaults.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prefs {
    pub data: Option<PathBuf>,
    pub theme: Option<String>,
    pub lang: Option<String>,
    pub pinned: bool,
    pub font: u8,
    pub yearly: bool,
    /// Heatmap metric: `支出`, `收入`, or `总览`.
    pub heat: String,
    pub updates: bool,
    /// When true, analysis totals leave out transfers and red packets.
    pub exclude_xfer: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            data: None,
            theme: None,
            lang: None,
            pinned: false,
            font: 13,
            yearly: false,
            heat: "支出".into(),
            updates: true,
            exclude_xfer: false,
        }
    }
}

impl Prefs {
    pub fn load() -> Self {
        parse_prefs(&read_config())
    }

    pub fn save(&self) -> Result<()> {
        let path = config_path().context("找不到程序所在文件夹")?;
        let body = format_prefs(self);
        if body.is_empty() {
            if path.exists() {
                fs::remove_file(&path)?;
            }
            return Ok(());
        }
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).with_context(|| format!("无法创建 {}", dir.display()))?;
        }
        fs::write(&path, body).with_context(|| format!("无法保存设置到 {}", path.display()))
    }
}

fn flag(text: &str, key: &str) -> Option<bool> {
    match config_field(text, key).as_deref() {
        Some("1" | "true" | "on" | "yes") => Some(true),
        Some("0" | "false" | "off" | "no") => Some(false),
        _ => None,
    }
}

fn parse_prefs(text: &str) -> Prefs {
    let mut prefs = Prefs {
        data: config_field(text, "data").map(PathBuf::from),
        theme: config_field(text, "theme"),
        lang: config_field(text, "lang"),
        ..Prefs::default()
    };
    if let Some(on) = flag(text, "pin") {
        prefs.pinned = on;
    }
    if let Some(font) = config_field(text, "font").and_then(|s| s.parse().ok()) {
        prefs.font = clamp_font(font);
    }
    if let Some(on) = flag(text, "yearly") {
        prefs.yearly = on;
    } else if config_field(text, "period").as_deref() == Some("year") {
        prefs.yearly = true;
    }
    if let Some(heat) = config_field(text, "heat") {
        prefs.heat = if heat == "收入" || heat.eq_ignore_ascii_case("income") {
            "收入".into()
        } else if heat == "总览" || heat.eq_ignore_ascii_case("overview") {
            "总览".into()
        } else {
            "支出".into()
        };
    }
    if let Some(on) = flag(text, "updates") {
        prefs.updates = on;
    }
    if let Some(on) = flag(text, "noxfer") {
        prefs.exclude_xfer = on;
    }
    prefs
}

fn format_prefs(prefs: &Prefs) -> String {
    let mut body = String::new();
    if let Some(data) = &prefs.data {
        body.push_str(&format!("data={}\n", data.display()));
    }
    if let Some(theme) = prefs.theme.as_deref().filter(|mode| !mode.is_empty()) {
        body.push_str(&format!("theme={theme}\n"));
    }
    if let Some(lang) = prefs.lang.as_deref().filter(|mode| !mode.is_empty()) {
        body.push_str(&format!("lang={lang}\n"));
    }
    if prefs.pinned {
        body.push_str("pin=1\n");
    }
    if prefs.font != 13 {
        body.push_str(&format!("font={}\n", clamp_font(prefs.font)));
    }
    if prefs.yearly {
        body.push_str("yearly=1\n");
    }
    if prefs.heat == "收入" {
        body.push_str("heat=收入\n");
    } else if prefs.heat == "总览" {
        body.push_str("heat=总览\n");
    }
    if !prefs.updates {
        body.push_str("updates=0\n");
    }
    if prefs.exclude_xfer {
        body.push_str("noxfer=1\n");
    }
    body
}

fn clamp_font(font: u8) -> u8 {
    font.clamp(12, 16)
}

fn write_prefs(prefs: &Prefs) -> Result<()> {
    prefs.save()
}

fn update_prefs(edit: impl FnOnce(&mut Prefs)) -> Result<()> {
    let mut prefs = Prefs::load();
    edit(&mut prefs);
    write_prefs(&prefs)
}

fn saved_lang() -> Option<String> {
    Prefs::load().lang
}

/// Saves one preference without dropping the others.
pub fn save_prefs(edit: impl FnOnce(&mut Prefs)) {
    let _ = update_prefs(edit);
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
            let origin = if installed() {
                Origin::AppData
            } else {
                Origin::Default
            };
            if let Ok(store) = Self::at(root, origin) {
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
        let mut prefs = Prefs::load();
        if prefs.theme.is_none()
            && let Ok(mode) = fs::read_to_string(&old)
        {
            let mode = mode.trim();
            if !mode.is_empty() {
                prefs.theme = Some(mode.to_owned());
                let _ = prefs.save();
            }
        }
        if Prefs::load().theme.is_some() {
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
        for name in ["formats.txt", "corrections.txt"] {
            let from = self.root.join(name);
            let dest = to.join(name);
            if from.is_file() && !dest.exists() {
                fs::copy(&from, &dest)?;
            }
        }
        update_prefs(|prefs| {
            prefs.data = if Some(&to) == default_root().as_ref() {
                None
            } else {
                Some(to.clone())
            };
        })?;
        self.origin = if Some(&to) == default_root().as_ref() {
            Origin::Default
        } else {
            Origin::Custom
        };
        let old = std::mem::replace(&mut self.root, to);
        let _ = fs::remove_dir_all(old.join("imports"));
        let _ = fs::remove_file(old.join("theme.txt"));
        let _ = fs::remove_file(old.join("formats.txt"));
        let _ = fs::remove_file(old.join("corrections.txt"));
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

    pub fn fixes(&self) -> crate::ledger::Fixes {
        crate::ledger::fix::load(&self.root.join("corrections.txt"))
    }

    pub fn save_fix(&self, src: &str, key: &str, fix: crate::ledger::Fix) -> Result<()> {
        anyhow::ensure!(
            !src.is_empty() && !key.is_empty(),
            "没有稳定流水键，不能保存修正"
        );
        let mut fixes = self.fixes();
        if fix.cat.is_none() && fix.include.is_none() {
            fixes.remove(&(src.to_owned(), key.to_owned()));
        } else {
            fixes.insert((src.to_owned(), key.to_owned()), fix);
        }
        crate::ledger::fix::save(&self.root.join("corrections.txt"), &fixes)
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
        let _ = fs::remove_file(self.root.join("corrections.txt"));
        Ok(())
    }

    pub fn theme(&self) -> Option<String> {
        config_field(&read_config(), "theme")
            .or_else(|| fs::read_to_string(self.root.join("theme.txt")).ok())
    }

    pub fn save_theme(&self, mode: &str) {
        save_prefs(|prefs| prefs.theme = Some(mode.to_owned()));
        let _ = fs::remove_file(self.root.join("theme.txt"));
    }

    pub fn lang(&self) -> crate::lang::Lang {
        crate::lang::Lang::parse(saved_lang().as_deref().unwrap_or("system"))
    }

    pub fn save_lang(&self, lang: crate::lang::Lang) {
        save_prefs(|prefs| prefs.lang = Some(lang.key().to_owned()));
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

    #[test]
    fn prefs_keep_unrelated_keys() {
        let text = format_prefs(&Prefs {
            data: Some(PathBuf::from(r"D:\books")),
            theme: Some("dark".into()),
            lang: Some("en".into()),
            pinned: true,
            font: 15,
            yearly: true,
            heat: "收入".into(),
            updates: false,
            exclude_xfer: true,
        });
        let mut prefs = parse_prefs(&text);
        prefs.theme = Some("light".into());
        let again = parse_prefs(&format_prefs(&prefs));
        assert_eq!(again.data, Some(PathBuf::from(r"D:\books")));
        assert_eq!(again.theme.as_deref(), Some("light"));
        assert_eq!(again.lang.as_deref(), Some("en"));
        assert!(again.pinned);
        assert_eq!(again.font, 15);
        assert!(again.yearly);
        assert_eq!(again.heat, "收入");
        assert!(!again.updates);
        assert!(again.exclude_xfer);
        assert_eq!(parse_prefs("theme=dark\n").font, 13);
        assert!(parse_prefs("").updates);
        assert!(!parse_prefs("").exclude_xfer);
        let kept = format_prefs(&parse_prefs(
            "theme=dark\nlang=zh\ndata=D:\\books\npin=1\nfont=15\nyearly=1\nheat=收入\nupdates=0\n",
        ));
        assert!(kept.contains("theme=dark"));
        assert!(kept.contains("lang=zh"));
        assert!(kept.contains("data=D:\\books"));
        assert!(kept.contains("pin=1"));
        assert!(kept.contains("font=15"));
        assert!(kept.contains("yearly=1"));
        assert!(kept.contains("heat=收入"));
        assert!(kept.contains("updates=0"));
    }
}
