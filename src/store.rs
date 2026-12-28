use anyhow::{Context, Result, ensure};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process,
};

use crate::ledger;

/// Imported statements live in `%APPDATA%\Arvix\imports\<content hash>\<original name>`.
pub struct Store {
    pub root: PathBuf,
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

impl Store {
    pub fn open() -> Result<Self> {
        let root = match env::var_os("ARVIX_HOME") {
            Some(home) => PathBuf::from(home),
            None => {
                let base = env::var_os("APPDATA")
                    .map(PathBuf::from)
                    .or_else(|| Some(env::current_exe().ok()?.parent()?.to_path_buf()))
                    .context("找不到可写的数据目录")?;
                let root = base.join("Arvix");
                // Data saved before the rename to Arvix.
                let legacy = base.join("Daybook");
                if !root.exists() && legacy.is_dir() {
                    let _ = fs::rename(&legacy, &root);
                }
                root
            }
        };
        fs::create_dir_all(root.join("imports"))?;
        Ok(Self { root })
    }

    fn imports(&self) -> PathBuf {
        self.root.join("imports")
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

    pub fn import(&self, inputs: &[PathBuf]) -> Imported {
        let mut result = Imported::default();
        let mut paths = Vec::new();
        for p in inputs {
            if let Err(e) = collect(p, &mut paths) {
                result.failed.push(format!("{}：{e:#}", p.display()));
            }
        }
        paths.sort();
        paths.dedup();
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
        ledger::parse(path, 0)?;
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
