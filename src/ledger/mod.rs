//! Statements: rows, known and guessed layouts, classification and bank matching.

pub(crate) mod fix;
pub(crate) mod guess;
mod parse;

pub(crate) use fix::{Fix, Fixes};
pub(crate) use guess::Map;
pub(crate) use parse::{decode, parse, parse_cents};
pub use parse::{parse_any, unknown_format};

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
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
    /// User overlay: `Some(true)` counts the row, `Some(false)` leaves it out.
    /// `None` keeps the classification rules.
    pub include: Option<bool>,
}

impl Row {
    pub(crate) fn finish_bank(&mut self, card: String, holder: String, balance: Option<i64>) {
        self.card = card;
        self.holder = holder;
        self.balance = balance;
    }

    /// Stable identity used to remember a user correction. Empty keys cannot be edited.
    pub(crate) fn edit_id(&self) -> Option<(&str, &str)> {
        if self.key.is_empty() {
            None
        } else {
            Some((self.src.as_str(), self.key.as_str()))
        }
    }

    /// Whether this row is added to income, expense or refund totals.
    pub fn counted(&self) -> bool {
        self.include
            .unwrap_or_else(|| matches!(self.kind, "收入" | "支出" | "退款"))
    }
}

/// Ordinary transfers and red packets, kept in the default totals.
pub fn is_xfer_gift(r: &Row) -> bool {
    let cat = r.cat.as_str();
    cat == "转账红包" || cat.contains("红包") || (cat.contains("转账") && !cat.contains("退款"))
}

/// Apply saved corrections after classification. Missing keys are ignored.
pub fn apply_fixes(rows: &mut [Row], fixes: &Fixes) {
    fix::apply(rows, fixes);
}

fn any(s: &str, keys: &[&str]) -> bool {
    keys.iter().any(|k| s.contains(k))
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
    for r in rows.iter_mut() {
        let group = category(r);
        if group != r.cat && r.desc.is_empty() {
            r.desc = r.cat.clone()
        }
        r.cat = group;
    }
    restore_refund_cats(rows);
}

/// Refunds that can be tied to an earlier expense take that expense's category.
/// Unmatched refunds stay in `退款退回` so they still appear in category analysis.
fn restore_refund_cats(rows: &mut [Row]) {
    let mut ali = HashMap::new();
    for r in rows.iter() {
        if r.src == ALI && r.kind == "支出" && !r.key.is_empty() && !r.key.contains('_') {
            ali.insert(r.key.clone(), r.cat.clone());
        }
    }
    let mut used = HashSet::new();
    for i in 0..rows.len() {
        if rows[i].kind != "退款" {
            continue;
        }
        if rows[i].src == ALI
            && let Some((orig, _)) = rows[i].key.split_once('_')
            && let Some(cat) = ali.get(orig)
        {
            rows[i].cat = cat.clone();
            if let Some(j) = rows.iter().position(|r| r.src == ALI && r.key == orig) {
                used.insert(j);
            }
            continue;
        }
        let party = rows[i].party.as_str();
        if party.is_empty() || party == "/" {
            continue;
        }
        let src = rows[i].src.clone();
        let amount = rows[i].amount;
        let time = rows[i].time.clone();
        let found: Vec<usize> = rows
            .iter()
            .enumerate()
            .filter(|(j, r)| {
                !used.contains(j)
                    && r.src == src
                    && r.kind == "支出"
                    && r.amount == amount
                    && r.party == party
                    && r.time <= time
            })
            .map(|(j, _)| j)
            .collect();
        if found.len() == 1 {
            let j = found[0];
            used.insert(j);
            rows[i].cat = rows[j].cat.clone();
        }
    }
}

pub fn build_with(paths: &[PathBuf], maps: &[Map]) -> Report {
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

    #[test]
    fn alipay_refund_restores_the_original_category() {
        let mut payment = row(ALI, "支出", 1299);
        payment.key = "p1".into();
        payment.cat = "餐饮美食".into();
        payment.party = "食堂".into();
        let mut refund = row(ALI, "不计收支", 1299);
        refund.key = "p1_1".into();
        refund.status = "退款成功".into();
        refund.cat = "餐饮美食".into();
        refund.party = "食堂".into();
        refund.time = "2026-12-04 01:15:00".into();
        let mut orphan = row(ALI, "不计收支", 500);
        orphan.key = "missing_1".into();
        orphan.status = "退款成功".into();
        orphan.cat = "交通出行".into();
        orphan.party = "地铁".into();
        orphan.time = "2026-12-05 08:00:00".into();
        let mut rows = [payment, refund, orphan];
        reconcile(&mut rows);
        assert_eq!(rows[1].kind, "退款");
        assert_eq!(rows[1].cat, "餐饮美食");
        assert_eq!(rows[2].kind, "退款");
        assert_eq!(rows[2].cat, "退款退回");
    }

    #[test]
    fn wechat_refund_keeps_a_visible_category() {
        let mut payment = row(WX, "支出", 1800);
        payment.key = "wx1".into();
        payment.party = "便利店".into();
        payment.cat = "商户消费".into();
        payment.desc = "便利店".into();
        let mut refund = row(WX, "收入", 1800);
        refund.key = "wx2".into();
        refund.party = "便利店".into();
        refund.cat = "商户消费-退款".into();
        refund.time = "2026-12-04 09:00:00".into();
        let mut rows = [payment, refund];
        reconcile(&mut rows);
        assert_eq!(rows[0].cat, "日用百货");
        assert_eq!(rows[1].kind, "退款");
        assert_eq!(rows[1].cat, "日用百货");
    }

    #[test]
    fn transfer_gifts_are_recognized_for_the_scope_switch() {
        let mut gift = row(WX, "支出", 100);
        gift.cat = "转账红包".into();
        assert!(is_xfer_gift(&gift));
        let mut meal = row(WX, "支出", 100);
        meal.cat = "餐饮美食".into();
        assert!(!is_xfer_gift(&meal));
    }
}
