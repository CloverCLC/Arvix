use anyhow::{Context, Result, bail, ensure};
use calamine::{Data, DataType, Reader, Xls, Xlsx};
use chrono::{NaiveDate, NaiveDateTime};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::Cursor,
    path::{Path, PathBuf},
};

pub const WX: &str = "微信";
pub const ALI: &str = "支付宝";
pub const BANK: &str = "工商银行";
pub const CCB: &str = "建设银行";
pub const THS: &str = "同花顺";

pub fn is_bank(src: &str) -> bool {
    !matches!(src, WX | ALI | THS)
}

#[derive(Default)]
pub struct Report {
    pub rows: Vec<Row>,
    pub skipped: Vec<String>,
    pub duplicates: usize,
    pub files: Vec<String>,
    pub paths: Vec<PathBuf>,
}

#[derive(Clone, Default)]
pub struct Row {
    pub src: String,
    pub time: String,
    pub raw: String,
    pub amount: i64,
    pub kind: &'static str,
    pub cat: String,
    pub party: String,
    pub desc: String,
    pub method: String,
    pub status: String,
    pub reason: String,
    pub file: usize,
    pub line: usize,
    pub(crate) key: String,
    pub(crate) card: String,
    /// Account holder on a bank statement, used to spot transfers to oneself.
    pub(crate) holder: String,
    pub(crate) balance: Option<i64>,
    pub(crate) fee: i64,
}

impl Row {
    pub(crate) fn finish_bank(&mut self, card: String, holder: String, balance: Option<i64>) {
        self.card = card;
        self.holder = holder;
        self.balance = balance;
        self.key = format!(
            "{}:{}:{}:{}:{}",
            self.src, self.time, self.amount, self.party, self.line
        );
    }
}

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
fn any(s: &str, keys: &[&str]) -> bool {
    keys.iter().any(|k| s.contains(k))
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

pub fn parse_any(path: &Path, file: usize, maps: &[crate::guess::Map]) -> Result<Vec<Row>> {
    match parse(path, file) {
        Ok(rows) => Ok(rows),
        Err(err) if unknown_format(&err) => {
            let table = decode(path)?;
            let map = maps
                .iter()
                .find(|m| crate::guess::fits(&table, m))
                .cloned()
                .or_else(|| crate::guess::detect(&table).ok().map(|g| g.map))
                .context("未识别账单格式")?;
            crate::guess::apply(&table, &map, file)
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
            ensure!((sum("收入"), sum("支出")) == (inc, out), "建行合计校验不通过");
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

fn classify(r: &Row, returns: &HashSet<String>, owners: &HashSet<String>) -> &'static str {
    let desc = format!("{} {} {} {}", r.cat, r.desc, r.method, r.party);
    if r.amount == 0 {
        return "不计";
    }
    match r.src.as_str() {
        THS => return "划转",
        WX => {
            if r.cat.contains("退款") {
                return "退款";
            }
            if r.raw == "/" {
                return "划转";
            }
        }
        ALI => {
            if r.status.contains("失败")
                || (r.status.contains("关闭") && !(r.raw == "支出" && returns.contains(&r.key)))
            {
                return "不计";
            }
            if r.cat == "投资理财"
                || r.desc.contains("买入退款")
                || r.desc.starts_with("支付宝小荷包-")
                || r.cat == "账户存取"
                || r.status == "还款成功"
            {
                return "划转";
            }
            if r.raw == "不计收支" && any(&r.method, &["小荷包", "他人代付"]) {
                return "不计";
            }
            if r.status == "退款成功" {
                return "退款";
            }
        }
        src if is_bank(src) => {
            if any(
                &desc,
                &[
                    "银证",
                    "理财",
                    "基金",
                    "提现",
                    "还款",
                    "白条",
                    "账户充值",
                    "零钱充值",
                    "余额宝",
                    "支付宝款项",
                    "支付宝转账",
                    "ATM存款",
                    "京东金融",
                    "支付宝小荷包",
                ],
            ) || matches!(&*r.cat, "支付宝" | "充值" | "金融付款" | "支付机构提现")
                || owners.contains(&r.party)
                || (!r.holder.is_empty() && r.party == r.holder)
            {
                return "划转";
            }
            if matches!(&*r.cat, "退货" | "退款" | "消费退货") {
                return "退款";
            }
        }
        _ => {}
    }
    match &*r.raw {
        "收入" => "收入",
        "支出" => "支出",
        _ => "不计",
    }
}

fn category(r: &Row) -> String {
    if r.kind == "退款" {
        return "退款退回".into();
    }
    if !matches!(r.kind, "收入" | "支出") {
        return r.cat.clone();
    }
    if r.src == ALI {
        return r.cat.clone();
    }
    if r.src == WX && any(&r.cat, &["红包", "转账", "收款"]) {
        return "转账红包".into();
    }
    let description = format!("{} {} {}", r.party, r.desc, r.method);
    for (name, keys) in [
        ("教育培训", &["学院", "驾校", "学费", "大学"][..]),
        ("住房租赁", &["租房", "房租", "贝壳平台"]),
        (
            "交通出行",
            &[
                "出行",
                "公共交通",
                "铁路",
                "单车",
                "打车",
                "滴滴",
                "哈啰",
                "青奇",
                "地铁",
            ],
        ),
        (
            "餐饮美食",
            &[
                "外卖", "餐饮", "奶茶", "冰城", "鸡排", "火锅", "饭店", "烧烤", "汉堡", "咖啡",
                "凉皮",
            ],
        ),
        ("医疗健康", &["药房", "医院", "诊所", "大药"]),
        (
            "日用百货",
            &["超市", "便利店", "商店", "百货", "拼多多", "京东商城"],
        ),
        (
            "文化休闲",
            &["腾讯天游", "游戏", "电影", "滑雪", "钻石", "Valve"],
        ),
    ] {
        if any(&description, keys) {
            return name.into();
        }
    }
    r.cat.clone()
}

// Reconcile using calendar dates, not the clock time of a bank's midnight placeholder.
fn reconcile(rows: &mut [Row]) {
    let refunds: HashSet<_> = rows
        .iter()
        .filter(|r| r.src == ALI && r.status == "退款成功")
        .filter_map(|r| r.key.split_once('_').map(|p| p.0.to_owned()))
        .collect();
    let mut owners: HashSet<_> = rows
        .iter()
        .filter(|r| {
            is_bank(&r.src)
                && r.desc.contains("支付宝余额提现")
                && r.desc.starts_with(&r.party)
                && !r.party.is_empty()
        })
        .map(|r| r.party.clone())
        .collect();
    owners.extend(
        rows.iter()
            .filter(|r| !r.holder.is_empty())
            .map(|r| r.holder.clone()),
    );
    let mut ranges = HashMap::new();
    for r in rows.iter_mut() {
        r.kind = classify(r, &refunds, &owners);
        let range = ranges
            .entry(r.src.clone())
            .or_insert((r.time[..10].to_string(), r.time[..10].to_string()));
        range.1 = r.time[..10].to_string();
    }
    let mut used = HashSet::new();
    for i in 0..rows.len() {
        let b = &rows[i];
        if !is_bank(&b.src) || b.amount == 0 {
            continue;
        }
        let text = format!("{} {} {} {}", b.cat, b.method, b.desc, b.party);
        let channel = if text.contains("银证") {
            THS
        } else if text.contains("QQ钱包") {
            continue;
        } else if any(&text, &["财付通", "微信"]) {
            WX
        } else if any(&text, &["支付宝", "余额宝"]) {
            ALI
        } else if b.src == BANK
            && matches!(b.cat.as_str(), "无卡支付" | "退货" | "网转" | "他行汇入")
        {
            ""
        } else if b.src == CCB
            && matches!(
                b.cat.as_str(),
                "消费" | "消费退货" | "充值" | "支付机构提现" | "缴费" | "还款"
            )
        {
            // CCB masks the channel; match any wallet row paid with this card.
            ""
        } else if b.src != BANK {
            // Other banks often hide the channel too; pair by card, day and amount.
            ""
        } else {
            continue;
        };
        let day = &b.time[..10];
        let inflow = b.raw == "收入";
        let found = rows
            .iter()
            .enumerate()
            .find(|(j, r)| {
                if is_bank(&r.src)
                    || (!channel.is_empty() && channel != r.src)
                    || r.time.get(..10) != Some(day)
                    || r.amount - r.fee != b.amount
                    || used.contains(j)
                    || r.kind == "不计"
                {
                    return false;
                }
                if channel == THS {
                    return r.cat
                        == if inflow {
                            "证券转银行"
                        } else {
                            "银行转证券"
                        };
                }
                if r.src == THS {
                    return false;
                }
                let to_card =
                    r.cat == "零钱提现" || any(&r.desc, &["提现-实时提现", "转出到银行卡"]);
                let card = format!("{} {}", r.method, r.party);
                let named = card.contains(&b.src)
                    || b.card
                        .split_once("****")
                        .is_some_and(|(_, tail)| !tail.is_empty() && card.contains(tail.trim()));
                if !named && !(channel == ALI && r.desc == "充值-普通充值") {
                    return false;
                }
                if let Some((_, tail)) = b.card.split_once("****")
                    && card.contains('(')
                    && !card.contains(tail.trim())
                {
                    return false;
                }
                if inflow {
                    to_card || r.kind == "退款"
                } else {
                    !to_card && (r.raw == "支出" || r.kind == "划转")
                }
            })
            .map(|(j, _)| j);
        if let Some(j) = found {
            used.insert(j);
            rows[j].reason = "银行同日同额匹配".into();
            rows[i].reason = format!("按{}记录计算", rows[j].src);
            rows[i].kind = "重复";
        } else if !channel.is_empty()
            && ranges
                .get(channel)
                .is_some_and(|(a, z)| a.as_str() <= day && day <= z.as_str())
        {
            rows[i].reason = format!("{}账期内，未找到同日同额记录", channel);
            rows[i].kind = "待核";
        }
    }
    for r in rows {
        let group = category(r);
        if group != r.cat && r.desc.is_empty() {
            r.desc = r.cat.clone()
        }
        r.cat = group;
    }
}

pub fn build_with(paths: &[PathBuf], maps: &[crate::guess::Map]) -> Report {
    let mut report = Report::default();
    let mut keys = HashSet::new();
    for path in paths {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        match parse_any(path, report.files.len(), maps) {
            Ok(rows) => {
                report.files.push(name);
                report.paths.push(path.clone());
                for r in rows {
                    if keys.insert((r.src.clone(), r.key.clone())) {
                        report.rows.push(r)
                    } else {
                        report.duplicates += 1
                    }
                }
            }
            Err(e) => report.skipped.push(format!("{name}：{e:#}")),
        }
    }
    report
        .rows
        .sort_by(|a, b| a.time.cmp(&b.time).then(b.line.cmp(&a.line)));
    reconcile(&mut report.rows);
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(src: &str, raw: &str, amount: i64) -> Row {
        Row {
            src: src.into(),
            amount,
            raw: raw.into(),
            time: "2026-12-03 12:30:00".into(),
            ..Row::default()
        }
    }

    #[test]
    fn amounts_are_exact() {
        assert_eq!(cents("2,000.00").unwrap(), 200000);
        assert_eq!(cents("-638.340").unwrap(), -63834);
        assert_eq!(cents("\u{a5}0.01").unwrap(), 1);
        assert!(cents("0.009").is_err());
    }

    #[test]
    fn paid_closed_order_and_refund_are_not_double_deducted() {
        let mut payment = row(ALI, "支出", 1299);
        payment.key = "p1".into();
        payment.status = "交易关闭".into();
        let mut refund = row(ALI, "不计收支", 1299);
        refund.key = "p1_1".into();
        refund.status = "退款成功".into();
        refund.time = "2026-12-04 01:15:00".into();
        let mut rows = [payment, refund];
        reconcile(&mut rows);
        assert_eq!(rows[0].kind, "支出");
        assert_eq!(rows[1].kind, "退款");
        assert_eq!(rows[0].amount, rows[1].amount);
    }

    #[test]
    fn withdrawal_uses_net_value_and_only_one_bank_row() {
        let mut wallet = row(WX, "/", 10010);
        wallet.cat = "零钱提现".into();
        wallet.method = BANK.into();
        wallet.fee = 10;
        let bank = || Row {
            cat: "微信零钱提现".into(),
            ..row(BANK, "收入", 10000)
        };
        let mut rows = [bank(), bank(), wallet];
        reconcile(&mut rows);
        assert_eq!(rows[0].kind, "重复");
        assert_eq!(rows[1].kind, "待核");
        assert_eq!(rows[2].kind, "划转");
    }

    #[test]
    fn card_and_direction_must_match() {
        let mut payment = row(WX, "支出", 40000);
        payment.method = "建设银行储蓄卡".into();
        let mut bank = row(BANK, "支出", 40000);
        bank.method = "财付通-微信转账".into();
        let mut security = row(THS, "证券转银行", 40000);
        security.cat = "证券转银行".into();
        let mut outgoing = row(BANK, "支出", 40000);
        outgoing.cat = "银证转账".into();
        let mut rows = [payment, bank, security, outgoing];
        reconcile(&mut rows);
        assert_eq!(rows[0].kind, "支出");
        assert_eq!(rows[1].kind, "待核");
        assert_eq!(rows[3].kind, "待核");
    }

    #[test]
    fn ccb_card_payment_matches_the_wallet_row() {
        let mut payment = row(ALI, "支出", 1467);
        payment.method = "建设银行储蓄卡(2970)".into();
        payment.time = "2026-11-05 12:00:00".into();
        let mut bank = row(CCB, "支出", 1467);
        bank.cat = "消费".into();
        bank.card = "建设银行****2970".into();
        bank.time = "2026-11-05".into();
        let mut cash = row(CCB, "支出", 500);
        cash.cat = "消费".into();
        cash.card = "建设银行****2970".into();
        cash.time = "2026-11-05".into();
        let mut rows = [payment, bank, cash];
        reconcile(&mut rows);
        assert_eq!(rows[0].kind, "支出");
        assert_eq!(rows[1].kind, "重复");
        assert_eq!(rows[2].kind, "支出");
    }
}
