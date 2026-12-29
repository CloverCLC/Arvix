//! Saved user corrections. Original statement copies are not rewritten.

use super::Row;
use anyhow::{Context, Result};
use std::{collections::HashMap, fs, path::Path};

/// One overlay on a classified row. Missing fields keep the rule result.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fix {
    pub cat: Option<String>,
    pub include: Option<bool>,
}

pub type Fixes = HashMap<(String, String), Fix>;

fn clean(value: &str) -> String {
    value.replace(['\t', '\n', '\r'], " ")
}

pub fn load(path: &Path) -> Fixes {
    let Ok(text) = fs::read_to_string(path) else {
        return HashMap::new();
    };
    let mut fixes = HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split('\t');
        let (Some(src), Some(key), Some(cat), Some(include)) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        if src.is_empty() || key.is_empty() {
            continue;
        }
        let fix = Fix {
            cat: (cat != "-")
                .then(|| cat.to_owned())
                .filter(|s| !s.is_empty()),
            include: match include {
                "1" => Some(true),
                "0" => Some(false),
                _ => None,
            },
        };
        if fix.cat.is_some() || fix.include.is_some() {
            fixes.insert((src.to_owned(), key.to_owned()), fix);
        }
    }
    fixes
}

pub fn save(path: &Path, fixes: &Fixes) -> Result<()> {
    let mut rows: Vec<_> = fixes.iter().collect();
    rows.sort_by(|a, b| a.0.cmp(b.0));
    let mut out = String::from("# src\tkey\tcat\tinclude\n");
    for ((src, key), fix) in rows {
        if fix.cat.is_none() && fix.include.is_none() {
            continue;
        }
        out.push_str(&format!(
            "{}\t{}\t{}\t{}\n",
            clean(src),
            clean(key),
            fix.cat.as_deref().map(clean).unwrap_or_else(|| "-".into()),
            match fix.include {
                Some(true) => "1",
                Some(false) => "0",
                None => "-",
            }
        ));
    }
    fs::write(path, out).with_context(|| format!("无法保存修正到 {}", path.display()))
}

pub fn apply(rows: &mut [Row], fixes: &Fixes) {
    for row in rows {
        let Some((src, key)) = row.edit_id() else {
            continue;
        };
        let Some(fix) = fixes.get(&(src.to_owned(), key.to_owned())) else {
            continue;
        };
        if let Some(cat) = &fix.cat {
            row.cat = cat.clone();
        }
        if fix.include.is_some() {
            row.include = fix.include;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ledger::Row;

    #[test]
    fn overlay_survives_reload_and_skips_empty_keys() {
        let dir = std::env::temp_dir().join(format!("arvix-fix-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("corrections.txt");
        let mut fixes = Fixes::new();
        fixes.insert(
            ("支付宝".into(), "p1".into()),
            Fix {
                cat: Some("餐饮美食".into()),
                include: Some(false),
            },
        );
        save(&path, &fixes).unwrap();
        let loaded = load(&path);
        let mut payment = Row {
            src: "支付宝".into(),
            key: "p1".into(),
            cat: "日用百货".into(),
            kind: "支出",
            amount: 1200,
            ..Row::default()
        };
        let mut bare = Row {
            src: "支付宝".into(),
            cat: "未分类".into(),
            kind: "支出",
            amount: 100,
            ..Row::default()
        };
        apply(std::slice::from_mut(&mut payment), &loaded);
        apply(std::slice::from_mut(&mut bare), &loaded);
        assert_eq!(payment.cat, "餐饮美食");
        assert_eq!(payment.include, Some(false));
        assert!(!payment.counted());
        assert_eq!(bare.cat, "未分类");
        assert_eq!(bare.include, None);
        let _ = fs::remove_dir_all(&dir);
    }
}
