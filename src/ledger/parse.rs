//! Read csv, xls and xlsx statements and turn known layouts into rows.

use super::{ALI, BANK, CCB, Row, THS, WX};
use anyhow::{Context, Result, bail, ensure};
use calamine::{Data, DataType, Reader, Xls, Xlsx};
use chrono::{NaiveDate, NaiveDateTime};
use std::{collections::HashMap, fs, io::Cursor, path::Path};

pub(crate) fn parse_cents(value: &str) -> Result<i64> {
    cents(value)
}

fn cents(value: &str) -> Result<i64> {
    let clean = value
        .trim()
        .trim_start_matches(['\u{a5}', '￥'])
        .replace(',', "");
    if matches!(clean.as_str(), "" | "-" | "/") {
        return Ok(0);
    }
    let (int, frac) = clean
        .trim_start_matches('-')
        .split_once('.')
        .unwrap_or((clean.trim_start_matches('-'), ""));
    ensure!(
        frac.bytes().all(|b| b.is_ascii_digit()) && frac.bytes().skip(2).all(|b| b == b'0'),
        "金额精度不支持：{value}"
    );
    let units = int.parse::<i64>()?;
    ensure!((0..=1_000_000_000_000).contains(&units), "金额超出范围");
    let n = units * 100 + format!("{frac}00")[..2].parse::<i64>()?;
    Ok(if clean.starts_with('-') { -n } else { n })
}

fn sheet_rows(sheet: calamine::Range<Data>) -> Vec<Vec<String>> {
    sheet
        .rows()
        .map(|row| {
            row.iter()
                .map(|c| {
                    if c.is_datetime()
                        && let Some(t) = c.as_datetime()
                    {
                        return t.format("%Y-%m-%d %H:%M:%S").to_string();
                    }
                    c.to_string().trim().to_owned()
                })
                .collect()
        })
        .collect()
}

pub(crate) fn decode(path: &Path) -> Result<Vec<Vec<String>>> {
    let bytes = fs::read(path)?;
    if bytes.starts_with(b"PK") {
        let mut x: Xlsx<_> = Xlsx::new(Cursor::new(bytes))?;
        let sheet = x.worksheet_range_at(0).context("表格为空")??;
        return Ok(sheet_rows(sheet));
    }
    if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
        let mut x: Xls<_> = Xls::new(Cursor::new(bytes))?;
        let sheet = x.worksheet_range_at(0).context("表格为空")??;
        return Ok(sheet_rows(sheet));
    }
    let text = match std::str::from_utf8(&bytes) {
        Ok(s) => s.trim_start_matches('\u{feff}').to_owned(),
        Err(_) => encoding_rs::GB18030
            .decode_without_bom_handling_and_without_replacement(&bytes)
            .context("不是 UTF-8 或 GB18030 表格")?
            .into_owned(),
    };
    let sep = if text.starts_with("成交日期\t") {
        b'\t'
    } else {
        b','
    };
    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .delimiter(sep)
        .from_reader(text.as_bytes());
    rdr.records()
        .map(|r| {
            let record = r?;
            Ok(record.iter().map(|x| x.trim().to_owned()).collect())
        })
        .collect()
}

pub fn unknown_format(err: &anyhow::Error) -> bool {
    let text = format!("{err:#}");
    text.contains("不支持的表头") || text.contains("未识别账单格式")
}

pub fn parse_any(path: &Path, file: usize, maps: &[super::guess::Map]) -> Result<Vec<Row>> {
    match parse(path, file) {
        Ok(rows) => Ok(rows),
        Err(err) if unknown_format(&err) => {
            let table = decode(path)?;
            let map = maps
                .iter()
                .find(|m| super::guess::fits(&table, m))
                .cloned()
                .or_else(|| super::guess::detect(&table).ok().map(|g| g.map))
                .context("未识别账单格式")?;
            super::guess::apply(&table, &map, file)
        }
        Err(err) => Err(err),
    }
}

pub fn parse(path: &Path, file: usize) -> Result<Vec<Row>> {
    let table = decode(path)?;
    let i = table
        .iter()
        .position(|r| {
            matches!(
                r.first().map(String::as_str),
                Some("交易时间" | "交易日期" | "成交日期")
            ) || (r.iter().any(|k| k == "序号") && r.iter().any(|k| k == "对方账号与户名"))
        })
        .context("不支持的表头")?;
    let header = &table[i];
    let has = |name: &str| header.iter().any(|k| k == name);
    let src = if has("交易订单号") && has("收/付款方式") {
        ALI
    } else if has("交易单号") && has("金额(元)") {
        WX
    } else if has("记账金额(收入)") && has("交易场所") && has("记账金额(支出)") {
        BANK
    } else if has("对方账号与户名") && has("交易金额") && has("账户余额") {
        CCB
    } else if has("发生金额") && has("成交日期") {
        THS
    } else {
        bail!("未识别账单格式")
    };
    let preamble = |prefix: &str| {
        table[..i].iter().flatten().find_map(|v| {
            v.strip_prefix(prefix)
                .map(|s| s.trim_start_matches([':', '：']).trim().to_owned())
        })
    };
    let card = if src == CCB {
        let digits: String = preamble("卡号/账号")
            .unwrap_or_default()
            .chars()
            .filter(char::is_ascii_digit)
            .collect();
        let tail = digits.get(digits.len().saturating_sub(4)..).unwrap_or("");
        if tail.is_empty() {
            String::new()
        } else {
            format!("{CCB}****{tail}")
        }
    } else {
        table[..i]
            .iter()
            .flatten()
            .find(|v| v.starts_with("卡号"))
            .cloned()
            .unwrap_or_default()
    };
    let holder = preamble("客户名称").unwrap_or_default();
    let mut rows = Vec::new();
    let mut bank_total = None;
    let mut occurrences = HashMap::new();
    for (idx, fields) in table.iter().enumerate().skip(i + 1) {
        let get = |k: &str| {
            header
                .iter()
                .position(|x| x == k)
                .and_then(|j| fields.get(j))
                .map(String::as_str)
                .unwrap_or("")
        };
        let first = fields.first().map(String::as_str).unwrap_or("");
        if fields.iter().all(String::is_empty) {
            continue;
        }
        if src == BANK && first == "人民币合计" {
            bank_total = Some((cents(get("记账金额(收入)"))?, cents(get("记账金额(支出)"))?));
            continue;
        }
        if src == CCB && first.parse::<usize>().is_err() {
            continue;
        }
        let time = match src {
            BANK => NaiveDate::parse_from_str(first, "%Y-%m-%d")?.to_string(),
            CCB => ccb_date(get("交易日期"))?,
            THS => format!(
                "{} {}",
                NaiveDate::parse_from_str(first, "%Y%m%d")?,
                get("成交时间")
            ),
            _ => NaiveDateTime::parse_from_str(first, "%Y-%m-%d %H:%M:%S")?.to_string(),
        };
        let mut r = Row {
            src: src.into(),
            time,
            line: idx + 1,
            file,
            raw: get("收/支").into(),
            party: get("交易对方").into(),
            ..Default::default()
        };
        match src {
            WX => {
                r.amount = cents(get("金额(元)"))?;
                r.cat = get("交易类型").into();
                r.desc = get("商品").into();
                r.status = get("当前状态").into();
                r.method = get("支付方式").into();
                r.key = get("交易单号").into();
                if let Some(fee) = get("备注").strip_prefix("服务费") {
                    r.fee = cents(fee)?;
                    r.desc = get("备注").into();
                }
            }
            ALI => {
                r.amount = cents(get("金额"))?;
                r.cat = get("交易分类").into();
                r.desc = get("商品说明").into();
                r.method = get("收/付款方式").into();
                r.status = get("交易状态").into();
                r.key = get("交易订单号").into();
            }
            BANK => {
                let (inc, out) = (cents(get("记账金额(收入)"))?, cents(get("记账金额(支出)"))?);
                ensure!(inc == 0 || out == 0, "第 {} 条收支冲突", idx + 1);
                ensure!(get("记账币种") == "人民币", "仅支持人民币记账");
                r.raw = if inc != 0 { "收入" } else { "支出" }.into();
                r.amount = inc + out;
                r.balance = Some(cents(get("余额"))?);
                r.card = card.clone();
                r.party = get("对方户名").into();
                r.cat = get("摘要").into();
                r.method = get("交易场所").into();
                r.desc = get("交易详情").into();
            }
            CCB => {
                ensure!(
                    matches!(get("币别"), "人民币元" | "人民币"),
                    "仅支持人民币记账"
                );
                let signed = cents(get("交易金额"))?;
                r.raw = if signed > 0 { "收入" } else { "支出" }.into();
                r.amount = signed.abs();
                r.balance = Some(cents(get("账户余额"))?);
                r.card = card.clone();
                r.holder = holder.clone();
                let party = get("对方账号与户名");
                let (acct, name) = party.split_once('/').unwrap_or(("", party));
                r.party = if name.trim().is_empty() {
                    party.into()
                } else {
                    name.trim().into()
                };
                r.method = acct.trim().into();
                r.cat = get("摘要").into();
                let place = get("交易地点/附言");
                r.desc = if place == "***" { "" } else { place }.into();
                r.key = format!(
                    "{card}:{}:{}:{signed}:{}",
                    r.time,
                    get("序号"),
                    get("账户余额")
                );
            }
            _ => {
                let signed = cents(get("发生金额"))?;
                r.amount = signed.abs();
                r.cat = get("操作").into();
                r.raw = r.cat.clone();
                r.party = get("证券名称").into();
                r.key = get("定位串").into();
            }
        }
        ensure!(r.amount >= 0, "负数金额缺少对应方向");
        if r.key.is_empty() || r.key == "/" {
            let signature = format!("{card}:{fields:?}");
            let count = occurrences.entry(signature.clone()).or_insert(0);
            *count += 1;
            r.key = format!("{signature}#{count}");
        }
        rows.push(r);
    }
    ensure!(!rows.is_empty(), "文件无交易");
    if let Some(totals) = bank_total {
        let sum = |dir: &str| {
            rows.iter()
                .filter(|r| r.raw == dir)
                .map(|r| r.amount)
                .sum::<i64>()
        };
        ensure!(
            (sum("收入"), sum("支出")) == totals,
            "{}合计校验不通过",
            if src == CCB { "建行" } else { "工行" }
        );
    }
    if src == CCB
        && let Some(text) = table[..i].iter().flatten().find(|t| t.contains("总支出"))
    {
        let grab = |label: &str| {
            text.split_once(label)
                .and_then(|(_, rest)| rest.split_whitespace().next())
                .map(cents)
                .transpose()
        };
        if let (Some(out), Some(inc)) = (grab("总支出：")?, grab("总收入：")?) {
            let sum = |dir: &str| {
                rows.iter()
                    .filter(|r| r.raw == dir)
                    .map(|r| r.amount)
                    .sum::<i64>()
            };
            ensure!(
                (sum("收入"), sum("支出")) == (inc, out),
                "建行合计校验不通过"
            );
        }
    }
    if let Some(n) = table[..i].iter().flatten().find_map(|t| {
        t.strip_prefix('共')?
            .split_once("笔记录")?
            .0
            .parse::<usize>()
            .ok()
    }) {
        ensure!(rows.len() == n, "账单笔数校验不通过");
    }
    Ok(rows)
}

fn ccb_date(value: &str) -> Result<String> {
    let digits: String = value.chars().filter(char::is_ascii_digit).collect();
    let date = if digits.len() >= 8 {
        NaiveDate::parse_from_str(&digits[..8], "%Y%m%d")
    } else {
        NaiveDate::parse_from_str(value, "%Y-%m-%d")
    }?;
    Ok(date.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amounts_are_exact() {
        assert_eq!(cents("2,000.00").unwrap(), 200000);
        assert_eq!(cents("-638.340").unwrap(), -63834);
        assert_eq!(cents("\u{a5}0.01").unwrap(), 1);
        assert!(cents("0.009").is_err());
    }
}
