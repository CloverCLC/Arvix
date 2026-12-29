//! Guess a column mapping for a statement whose headers Arvix does not already know.

use super::{Row, decode, parse_cents};
use anyhow::{Context, Result, bail, ensure};
use chrono::{NaiveDate, NaiveDateTime};
use std::path::Path;

const BANKS: &[&str] = &[
    "工商银行",
    "建设银行",
    "农业银行",
    "中国银行",
    "交通银行",
    "招商银行",
    "邮储银行",
    "邮政储蓄",
    "中信银行",
    "光大银行",
    "民生银行",
    "兴业银行",
    "浦发银行",
    "平安银行",
    "广发银行",
    "华夏银行",
    "北京银行",
    "上海银行",
    "宁波银行",
];

/// How to read one unrecognized statement layout. Column indexes are into the header row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Map {
    pub source: String,
    pub header: Vec<String>,
    pub date: usize,
    pub time: Option<usize>,
    pub amount: Option<usize>,
    pub income: Option<usize>,
    pub expense: Option<usize>,
    pub direction: Option<usize>,
    pub party: Option<usize>,
    pub summary: Option<usize>,
    pub balance: Option<usize>,
}

#[derive(Clone)]
pub struct Guess {
    pub map: Map,
    pub sure: bool,
    pub note: String,
    pub preview: Vec<Row>,
}

pub fn inspect(path: &Path) -> Result<Guess> {
    let table = decode(path)?;
    detect(&table)
}

pub fn fits(table: &[Vec<String>], map: &Map) -> bool {
    header_row(table).is_some_and(|i| table[i] == map.header)
}

pub fn detect(table: &[Vec<String>]) -> Result<Guess> {
    let hi = header_row(table).context("找不到表头")?;
    let header = table[hi].clone();
    let date = best(
        &header,
        &["交易日期", "记账日期", "入账日期", "交易时间", "日期"],
    )
    .context("认不出日期列")?;
    let time = best(&header, &["交易时间", "记账时间", "时间"]).filter(|&i| i != date);
    let income = best(
        &header,
        &[
            "记账金额(收入)",
            "收入金额",
            "贷方发生额",
            "贷方金额",
            "存入金额",
            "收入",
        ],
    );
    let expense = best(
        &header,
        &[
            "记账金额(支出)",
            "支出金额",
            "借方发生额",
            "借方金额",
            "取出金额",
            "支出",
        ],
    );
    let direction = best(&header, &["收/支", "借贷标志", "借贷", "收支", "方向"]);
    let amount = best(
        &header,
        &["交易金额", "发生额", "金额(元)", "金额", "记账金额"],
    )
    .filter(|&i| Some(i) != income && Some(i) != expense);
    ensure!(
        amount.is_some() || (income.is_some() && expense.is_some()),
        "认不出金额列"
    );
    let party = best(
        &header,
        &[
            "对方户名",
            "对方账号与户名",
            "交易对方",
            "对方名称",
            "对手信息",
            "商户名称",
            "对方",
        ],
    );
    let summary = best(
        &header,
        &[
            "摘要",
            "交易摘要",
            "交易类型",
            "用途",
            "备注",
            "商品说明",
            "商品",
        ],
    );
    let balance = best(&header, &["账户余额", "本次余额", "余额"]);
    let source = source_of(table, hi);
    let sure = !source.is_empty()
        && (amount.is_some() || direction.is_some() || (income.is_some() && expense.is_some()));
    let map = Map {
        source,
        header,
        date,
        time,
        amount,
        income,
        expense,
        direction,
        party,
        summary,
        balance,
    };
    let preview = apply(table, &map, 0).unwrap_or_default();
    ensure!(!preview.is_empty(), "按识别结果读不出流水");
    let note = if sure {
        "已自动识别，请核对下面几笔是否正确。".into()
    } else {
        "有的列不太确定，请核对预览；不对的话改一下来源名称或列。".into()
    };
    Ok(Guess {
        map,
        sure,
        note,
        preview: preview.into_iter().take(8).collect(),
    })
}

pub fn apply(table: &[Vec<String>], map: &Map, file: usize) -> Result<Vec<Row>> {
    let hi = table
        .iter()
        .position(|r| r == &map.header)
        .context("表头和保存的格式不一致")?;
    let (card, holder) = account(table, hi, &map.source);
    let mut rows = Vec::new();
    for (idx, fields) in table.iter().enumerate().skip(hi + 1) {
        if fields.iter().all(String::is_empty) {
            continue;
        }
        let cell = |i: Option<usize>| {
            i.and_then(|j| fields.get(j))
                .map(String::as_str)
                .unwrap_or("")
        };
        let date = cell(Some(map.date));
        if date.is_empty() || date.chars().all(|c| !c.is_ascii_digit()) {
            continue;
        }
        let time = stamp(date, cell(map.time))?;
        let (raw, amount) = money(map, &cell)?;
        let party = cell(map.party);
        let (party, method) = split_party(party);
        let summary = cell(map.summary);
        let mut row = Row {
            src: map.source.clone(),
            time,
            raw,
            amount,
            cat: summary.into(),
            party,
            method,
            desc: String::new(),
            file,
            line: idx + 1,
            ..Row::default()
        };
        let balance = parse_cents(cell(map.balance)).ok();
        row.finish_bank(card.clone(), holder.clone(), balance);
        rows.push(row);
    }
    ensure!(!rows.is_empty(), "文件无交易");
    assign_keys(&mut rows);
    Ok(rows)
}

/// Dedup keys for guessed layouts: source, date, amount, party and the
/// occurrence of that signature in this file. Line numbers are not used.
fn assign_keys(rows: &mut [Row]) {
    let mut seen = std::collections::HashMap::<String, usize>::new();
    for row in rows {
        let date = row.time.get(..10).unwrap_or(row.time.as_str());
        let sig = format!("{}:{}:{}:{}", row.src, date, row.amount, row.party);
        let n = seen.entry(sig.clone()).or_insert(0);
        *n += 1;
        row.key = format!("{sig}#{n}");
    }
}

fn header_row(table: &[Vec<String>]) -> Option<usize> {
    table.iter().position(|row| {
        let labels = row.iter().filter(|c| !c.is_empty()).count();
        labels >= 3
            && row.iter().any(|c| c.contains("日期") || c.contains("时间"))
            && row.iter().any(|c| {
                ["金额", "收入", "支出", "借方", "贷方", "发生额"]
                    .iter()
                    .any(|k| c.contains(k))
            })
    })
}

fn best(header: &[String], keys: &[&str]) -> Option<usize> {
    let mut found = None;
    for key in keys {
        for (i, name) in header.iter().enumerate() {
            if name == key || name.contains(key) {
                if found.is_some_and(|j| j != i) && name != key {
                    continue;
                }
                if name == key {
                    return Some(i);
                }
                found = found.or(Some(i));
            }
        }
        if found.is_some() {
            return found;
        }
    }
    found
}

fn source_of(table: &[Vec<String>], header: usize) -> String {
    let text = table[..header]
        .iter()
        .flatten()
        .cloned()
        .collect::<Vec<_>>()
        .join(" ");
    BANKS
        .iter()
        .find(|b| text.contains(*b))
        .map(|b| (*b).to_string())
        .unwrap_or_default()
}

fn account(table: &[Vec<String>], header: usize, source: &str) -> (String, String) {
    let mut card = String::new();
    let mut holder = String::new();
    for cell in table[..header].iter().flatten() {
        if holder.is_empty()
            && let Some(name) = cell
                .strip_prefix("客户名称")
                .or_else(|| cell.strip_prefix("户名"))
                .or_else(|| cell.strip_prefix("账户名称"))
        {
            holder = name.trim_start_matches([':', '：', ' ']).to_owned();
        }
        if card.is_empty() && (cell.contains("卡号") || cell.contains("账号")) {
            let digits: String = cell.chars().filter(char::is_ascii_digit).collect();
            if digits.len() >= 4 {
                card = format!("{source}****{}", &digits[digits.len() - 4..]);
            }
        }
    }
    (card, holder)
}

fn stamp(date: &str, time: &str) -> Result<String> {
    let date = date.trim();
    let clock = time.trim();
    let joined = if clock.is_empty() || date.contains(':') {
        date.to_owned()
    } else {
        format!("{date} {clock}")
    };
    for fmt in [
        "%Y-%m-%d %H:%M:%S",
        "%Y/%m/%d %H:%M:%S",
        "%Y-%m-%d %H:%M",
        "%Y/%m/%d %H:%M",
    ] {
        if let Ok(t) = NaiveDateTime::parse_from_str(&joined, fmt) {
            return Ok(t.format("%Y-%m-%d %H:%M:%S").to_string());
        }
    }
    let digits: String = joined.chars().filter(char::is_ascii_digit).collect();
    if digits.len() >= 14
        && let Ok(t) = NaiveDateTime::parse_from_str(&digits[..14], "%Y%m%d%H%M%S")
    {
        return Ok(t.format("%Y-%m-%d %H:%M:%S").to_string());
    }
    for fmt in ["%Y-%m-%d", "%Y/%m/%d", "%Y.%m.%d", "%Y%m%d"] {
        let piece = if fmt == "%Y%m%d" {
            digits.get(..8).unwrap_or("")
        } else {
            joined.split_whitespace().next().unwrap_or("")
        };
        if let Ok(d) = NaiveDate::parse_from_str(piece, fmt) {
            return Ok(d.format("%Y-%m-%d").to_string());
        }
    }
    bail!("无法识别日期：{date}")
}

fn money<'a>(map: &Map, cell: &dyn Fn(Option<usize>) -> &'a str) -> Result<(String, i64)> {
    if let (Some(income), Some(expense)) = (map.income, map.expense) {
        let inc = parse_cents(cell(Some(income)))?;
        let out = parse_cents(cell(Some(expense)))?;
        ensure!(inc == 0 || out == 0, "同一笔同时有收入和支出");
        let raw = if inc != 0 { "收入" } else { "支出" };
        return Ok((raw.into(), inc + out));
    }
    let signed = parse_cents(cell(map.amount))?;
    let dir = cell(map.direction);
    let raw = if dir.contains('收') || dir.contains('贷') || dir.contains('入') {
        "收入"
    } else if dir.contains('支') || dir.contains('借') || dir.contains('出') {
        "支出"
    } else if signed > 0 {
        "收入"
    } else {
        "支出"
    };
    Ok((raw.into(), signed.abs()))
}

fn split_party(party: &str) -> (String, String) {
    match party.split_once('/') {
        Some((acct, name)) if !name.trim().is_empty() => (name.trim().into(), acct.trim().into()),
        _ => (party.trim().into(), String::new()),
    }
}

pub fn save_maps(path: &Path, maps: &[Map]) -> Result<()> {
    let mut out = String::new();
    for m in maps {
        out.push_str("---\n");
        out.push_str(&format!("source={}\n", m.source));
        out.push_str(&format!("header={}\n", m.header.join("\t")));
        out.push_str(&format!("date={}\n", m.date));
        push_opt(&mut out, "time", m.time);
        push_opt(&mut out, "amount", m.amount);
        push_opt(&mut out, "income", m.income);
        push_opt(&mut out, "expense", m.expense);
        push_opt(&mut out, "direction", m.direction);
        push_opt(&mut out, "party", m.party);
        push_opt(&mut out, "summary", m.summary);
        push_opt(&mut out, "balance", m.balance);
    }
    std::fs::write(path, out)?;
    Ok(())
}

pub fn load_maps(path: &Path) -> Vec<Map> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return vec![];
    };
    let mut maps = Vec::new();
    for block in text.split("---\n").skip(1) {
        if let Some(map) = read_map(block) {
            maps.push(map);
        }
    }
    maps
}

fn push_opt(out: &mut String, key: &str, value: Option<usize>) {
    if let Some(v) = value {
        out.push_str(&format!("{key}={v}\n"));
    }
}

fn read_map(block: &str) -> Option<Map> {
    let get = |key: &str| {
        block
            .lines()
            .find_map(|l| l.strip_prefix(key)?.strip_prefix('=').map(str::to_owned))
    };
    let num = |key: &str| get(key)?.parse().ok();
    Some(Map {
        source: get("source")?,
        header: get("header")?.split('\t').map(str::to_owned).collect(),
        date: num("date")?,
        time: num("time"),
        amount: num("amount"),
        income: num("income"),
        expense: num("expense"),
        direction: num("direction"),
        party: num("party"),
        summary: num("summary"),
        balance: num("balance"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guesses_a_signed_bank_sheet() {
        let table = vec![
            vec!["某某银行交易明细".into()],
            vec![
                "招商银行".into(),
                "卡号:6225880012345678".into(),
                "客户名称:张三".into(),
            ],
            vec![
                "交易日期".into(),
                "交易金额".into(),
                "余额".into(),
                "对方户名".into(),
                "摘要".into(),
            ],
            vec![
                "2026-12-03".into(),
                "-12.50".into(),
                "100.00".into(),
                "便利店".into(),
                "消费".into(),
            ],
            vec![
                "2026-12-04".into(),
                "200.00".into(),
                "300.00".into(),
                "张三".into(),
                "转账".into(),
            ],
        ];
        let guess = detect(&table).unwrap();
        assert!(guess.sure);
        assert_eq!(guess.map.source, "招商银行");
        assert_eq!(guess.preview.len(), 2);
        assert_eq!(guess.preview[0].raw, "支出");
        assert_eq!(guess.preview[0].amount, 1250);
        assert_eq!(guess.preview[1].raw, "收入");
        assert_eq!(guess.preview[0].key, "招商银行:2026-12-03:1250:便利店#1");
    }

    fn sheet(extra_blank: bool) -> Vec<Vec<String>> {
        let mut table = vec![
            vec!["某某银行交易明细".into()],
            vec!["招商银行".into(), "客户名称:张三".into()],
            vec![
                "交易日期".into(),
                "交易金额".into(),
                "对方户名".into(),
                "摘要".into(),
            ],
            vec![
                "2026-12-03".into(),
                "-12.50".into(),
                "便利店".into(),
                "消费".into(),
            ],
            vec![
                "2026-12-03".into(),
                "-12.50".into(),
                "便利店".into(),
                "消费".into(),
            ],
        ];
        if extra_blank {
            table.insert(3, vec![]);
            table.insert(0, vec![]);
        }
        table
    }

    #[test]
    fn guessed_keys_ignore_line_numbers() {
        let a = detect(&sheet(false)).unwrap();
        let b = detect(&sheet(true)).unwrap();
        assert_ne!(a.preview[0].line, b.preview[0].line);
        assert_eq!(a.preview[0].key, b.preview[0].key);
        assert_eq!(a.preview[0].key, "招商银行:2026-12-03:1250:便利店#1");
        assert_eq!(a.preview[1].key, "招商银行:2026-12-03:1250:便利店#2");
        assert_eq!(b.preview[1].key, a.preview[1].key);
    }
}
