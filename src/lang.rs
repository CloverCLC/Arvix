//! Interface language. Bill text stays in the language of the statement;
//! only the program's own labels, notices and errors are translated.

use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    System,
    Zh,
    ZhTw,
    En,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Resolved {
    Zh,
    ZhTw,
    En,
}

static CHOICE: AtomicU8 = AtomicU8::new(0);

impl Lang {
    pub const ALL: [Self; 4] = [Self::System, Self::Zh, Self::ZhTw, Self::En];

    pub fn key(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Zh => "zh",
            Self::ZhTw => "zh-tw",
            Self::En => "en",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value.trim() {
            "zh" => Self::Zh,
            "zh-tw" => Self::ZhTw,
            "en" => Self::En,
            _ => Self::System,
        }
    }

    /// Name shown in the language picker. Native names stay unchanged.
    pub fn native(self) -> &'static str {
        match self {
            Self::System => tr("跟随系统", "跟隨系統", "Follow system"),
            Self::Zh => "简体中文",
            Self::ZhTw => "繁體中文",
            Self::En => "English",
        }
    }
}

pub fn set(lang: Lang) {
    CHOICE.store(
        match lang {
            Lang::System => 0,
            Lang::Zh => 1,
            Lang::ZhTw => 2,
            Lang::En => 3,
        },
        Ordering::Relaxed,
    );
}

pub fn choice() -> Lang {
    match CHOICE.load(Ordering::Relaxed) {
        1 => Lang::Zh,
        2 => Lang::ZhTw,
        3 => Lang::En,
        _ => Lang::System,
    }
}

pub fn is_en() -> bool {
    matches!(resolved(), Resolved::En)
}

fn resolved() -> Resolved {
    match choice() {
        Lang::Zh => Resolved::Zh,
        Lang::ZhTw => Resolved::ZhTw,
        Lang::En => Resolved::En,
        Lang::System => system(),
    }
}

fn system() -> Resolved {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetUserDefaultUILanguage() -> u16;
        }
        let id = unsafe { GetUserDefaultUILanguage() };
        let primary = id & 0x3ff;
        let sub = id >> 10;
        if primary == 0x04 {
            // Traditional Chinese: Taiwan, Hong Kong, Macau.
            if matches!(sub, 0x01 | 0x03 | 0x05) {
                Resolved::ZhTw
            } else {
                Resolved::Zh
            }
        } else {
            Resolved::En
        }
    }
    #[cfg(not(windows))]
    {
        Resolved::En
    }
}

pub fn tr(zh: &'static str, tw: &'static str, en: &'static str) -> &'static str {
    match resolved() {
        Resolved::Zh => zh,
        Resolved::ZhTw => tw,
        Resolved::En => en,
    }
}

pub fn fill(template: &str, values: &[&str]) -> String {
    let mut out = template.to_owned();
    for value in values {
        out = out.replacen("{}", value, 1);
    }
    out
}

pub fn year_text(year: &str) -> String {
    if is_en() {
        year.to_owned()
    } else {
        format!("{year}年")
    }
}

pub fn month_text(month: u32) -> String {
    if is_en() {
        month.to_string()
    } else {
        format!("{month}月")
    }
}

pub fn year_month_text(ym: &str) -> String {
    if ym.len() < 7 {
        return ym.to_owned();
    }
    if is_en() {
        ym.to_owned()
    } else {
        format!("{}年{}月", &ym[..4], &ym[5..7])
    }
}

pub fn page_name(page: &str) -> &'static str {
    match page {
        "calendar" => tr("收支日历", "收支日曆", "Calendar"),
        "ledger" => tr("流水明细", "流水明細", "Transactions"),
        "trend" => tr("收支趋势", "收支趨勢", "Trends"),
        "pending" => tr("待核对", "待核對", "Unmatched"),
        "settings" => tr("设置", "設定", "Settings"),
        _ => tr("设置", "設定", "Settings"),
    }
}

pub fn metric_label(name: &str) -> &'static str {
    match name {
        "净额" => tr("净额", "淨額", "Net"),
        "流水" => tr("流水", "流水", "Rows"),
        other => kind_label(other),
    }
}

pub fn kind_label(kind: &str) -> &'static str {
    match kind {
        "收入" => tr("收入", "收入", "Income"),
        "支出" => tr("支出", "支出", "Expense"),
        "退款" => tr("退款", "退款", "Refund"),
        "划转" => tr("资金划转", "資金劃轉", "Transfer"),
        "待核" => tr("待核对", "待核對", "Unmatched"),
        "重复" => tr("银行配对", "銀行配對", "Bank match"),
        "不计" => tr("其他不计", "其他不計", "Excluded"),
        _ => tr("其他", "其他", "Other"),
    }
}

pub fn src_label(src: &str) -> &str {
    match src {
        "微信" => tr("微信", "微信", "WeChat"),
        "支付宝" => tr("支付宝", "支付寶", "Alipay"),
        "工商银行" => tr("工商银行", "工商銀行", "ICBC"),
        "建设银行" => tr("建设银行", "建設銀行", "CCB"),
        "同花顺" => tr("同花顺", "同花順", "Tonghuashun"),
        other => other,
    }
}

pub fn src_short(src: &str) -> &str {
    match src {
        "工商银行" => tr("工行", "工行", "ICBC"),
        "建设银行" => tr("建行", "建行", "CCB"),
        other => src_label(other),
    }
}

pub fn reason(text: &str) -> String {
    if text == "银行同日同额匹配" {
        return tr(
            "银行同日同额匹配",
            "銀行同日同額匹配",
            "Matched a bank row on the same day and amount",
        )
        .into();
    }
    if let Some(src) = text
        .strip_prefix("按")
        .and_then(|s| s.strip_suffix("记录计算"))
    {
        return format!(
            "{}{}{}",
            tr("按", "按", "Counted from the "),
            src_label(src),
            tr("记录计算", "記錄計算", " record")
        );
    }
    if let Some(channel) = text.strip_suffix("账期内，未找到同日同额记录") {
        return format!(
            "{}{}",
            src_label(channel),
            tr(
                "账期内，未找到同日同额记录",
                "帳期內，未找到同日同額記錄",
                " period has no row with the same day and amount"
            )
        );
    }
    text.to_owned()
}

/// Translate a parser or storage error. Matching against the original
/// Chinese text stays stable; only the displayed sentence changes.
pub fn show_error(text: &str) -> String {
    if matches!(resolved(), Resolved::Zh) {
        return text.to_owned();
    }
    let mut out = text.to_owned();
    for (zh, tw, en) in ERRORS {
        let repl = tr(zh, tw, en);
        if out.contains(zh) {
            out = out.replace(zh, repl);
        }
    }
    out
}

const ERRORS: &[(&str, &str, &str)] = &[
    (
        "找不到程序所在文件夹",
        "找不到程式所在資料夾",
        "Cannot find the program folder",
    ),
    (
        "无法保存设置到",
        "無法儲存設定到",
        "Cannot save settings to",
    ),
    (
        "找不到可写的数据目录",
        "找不到可寫的資料目錄",
        "No writable data folder",
    ),
    ("无法创建", "無法建立", "Cannot create"),
    (
        "数据目录由 ARVIX_HOME 环境变量指定，无法在这里修改",
        "資料目錄由 ARVIX_HOME 環境變數指定，無法在這裡修改",
        "The data folder is set by ARVIX_HOME and cannot be changed here",
    ),
    (
        "新位置不能在当前数据目录里面",
        "新位置不能在目前資料目錄裡面",
        "The new folder cannot be inside the current data folder",
    ),
    ("无法写入", "無法寫入", "Cannot write"),
    (
        "没有找到 CSV、XLS 或 XLSX 账单文件",
        "沒有找到 CSV、XLS 或 XLSX 帳單檔案",
        "No CSV, XLS or XLSX statement found",
    ),
    (
        "只能移除已导入的账单",
        "只能移除已匯入的帳單",
        "Only imported statements can be removed",
    ),
    ("无效路径", "無效路徑", "Invalid path"),
    (
        "金额精度不支持：",
        "金額精度不支援：",
        "Unsupported amount precision: ",
    ),
    ("金额超出范围", "金額超出範圍", "Amount is out of range"),
    ("表格为空", "表格為空", "The sheet is empty"),
    (
        "不是 UTF-8 或 GB18030 表格",
        "不是 UTF-8 或 GB18030 表格",
        "The file is neither UTF-8 nor GB18030",
    ),
    ("不支持的表头", "不支援的表頭", "Unsupported header"),
    (
        "未识别账单格式",
        "未識別帳單格式",
        "Unrecognized statement format",
    ),
    ("第 ", "第 ", "Row "),
    (" 条收支冲突", " 條收支衝突", " has both income and expense"),
    (
        "仅支持人民币记账",
        "僅支援人民幣記帳",
        "Only CNY statements are supported",
    ),
    (
        "负数金额缺少对应方向",
        "負數金額缺少對應方向",
        "A negative amount has no direction",
    ),
    ("文件无交易", "檔案無交易", "The file has no transactions"),
    ("合计校验不通过", "合計校驗不通過", "total check failed"),
    ("建行", "建行", "CCB "),
    ("工行", "工行", "ICBC "),
    (
        "账单笔数校验不通过",
        "帳單筆數校驗不通過",
        "Transaction count check failed",
    ),
    ("找不到表头", "找不到表頭", "Cannot find a header row"),
    ("认不出日期列", "認不出日期列", "Cannot find a date column"),
    (
        "认不出金额列",
        "認不出金額列",
        "Cannot find an amount column",
    ),
    (
        "按识别结果读不出流水",
        "按識別結果讀不出流水",
        "The guessed columns produced no transactions",
    ),
    (
        "表头和保存的格式不一致",
        "表頭和儲存的格式不一致",
        "The header does not match the saved layout",
    ),
    ("无法识别日期：", "無法識別日期：", "Cannot read date: "),
    (
        "同一笔同时有收入和支出",
        "同一筆同時有收入和支出",
        "One row has both income and expense",
    ),
    (
        "已自动识别，请核对下面几笔是否正确。",
        "已自動識別，請核對下面幾筆是否正確。",
        "Recognized automatically. Check that these rows look right.",
    ),
    (
        "有的列不太确定，请核对预览；不对的话改一下来源名称或列。",
        "有的列不太確定，請核對預覽；不對的話改一下來源名稱或列。",
        "Some columns are uncertain. Check the preview, then fix the source name or columns if needed.",
    ),
    (
        "已按你改过的列重新识别，请再核对预览。",
        "已按你改過的列重新識別，請再核對預覽。",
        "Recognized again with the columns you chose. Check the preview.",
    ),
    (
        "这组列读不出流水，请继续改。",
        "這組列讀不出流水，請繼續改。",
        "These columns produced no transactions. Keep adjusting them.",
    ),
    ("无法连接 GitHub", "無法連線 GitHub", "Cannot reach GitHub"),
    (
        "GitHub 返回错误",
        "GitHub 傳回錯誤",
        "GitHub returned an error",
    ),
    (
        "GitHub 返回的发布信息无法读取",
        "GitHub 傳回的發布資訊無法讀取",
        "The GitHub release response could not be read",
    ),
    (
        "没有找到发布信息",
        "沒有找到發布資訊",
        "No release information found",
    ),
    (
        "没有稳定流水键，不能保存修正",
        "沒有穩定流水鍵，不能儲存修正",
        "This row has no stable key, so the correction cannot be saved",
    ),
    (
        "无法保存修正到",
        "無法儲存修正到",
        "Cannot save corrections to",
    ),
    (
        "找不到卸载程序",
        "找不到解除安裝程式",
        "Cannot find the uninstaller",
    ),
    (
        "无法启动卸载程序",
        "無法啟動解除安裝程式",
        "Could not start the uninstaller",
    ),
];

pub fn weekday(day: usize) -> &'static str {
    match day {
        0 => tr("周一", "週一", "Mon"),
        1 => tr("周二", "週二", "Tue"),
        2 => tr("周三", "週三", "Wed"),
        3 => tr("周四", "週四", "Thu"),
        4 => tr("周五", "週五", "Fri"),
        5 => tr("周六", "週六", "Sat"),
        _ => tr("周日", "週日", "Sun"),
    }
}

pub fn weekday_short(day: usize) -> &'static str {
    match day {
        0 => tr("一", "一", "Mon"),
        2 => tr("三", "三", "Wed"),
        4 => tr("五", "五", "Fri"),
        _ => "",
    }
}

pub fn cat_label(cat: &str) -> &str {
    match cat {
        "未分类" => tr("未分类", "未分類", "Uncategorized"),
        "退款退回" => tr("退款退回", "退款退回", "Refund"),
        "转账红包" => tr("转账红包", "轉帳紅包", "Transfer / gift"),
        "教育培训" => tr("教育培训", "教育培訓", "Education"),
        "住房租赁" => tr("住房租赁", "住房租賃", "Housing"),
        "交通出行" => tr("交通出行", "交通出行", "Transport"),
        "餐饮美食" => tr("餐饮美食", "餐飲美食", "Dining"),
        "医疗健康" => tr("医疗健康", "醫療健康", "Health"),
        "日用百货" => tr("日用百货", "日用百貨", "Shopping"),
        "文化休闲" => tr("文化休闲", "文化休閒", "Leisure"),
        other => other,
    }
}

pub fn raw_label(raw: &str) -> &str {
    match raw {
        "收入" => kind_label("收入"),
        "支出" => kind_label("支出"),
        "不计收支" => tr("不计收支", "不計收支", "Not counted"),
        other => other,
    }
}

/// Display name of a pie slice or filter. `name` stays the stored key.
pub fn group_label(name: &str, by_source: bool) -> String {
    if let Some(n) = name
        .strip_prefix("其余 ")
        .and_then(|s| s.strip_suffix(" 类"))
    {
        return fill(tr("其余 {} 类", "其餘 {} 類", "{} more"), &[n]);
    }
    if by_source {
        src_label(name).to_owned()
    } else {
        cat_label(name).to_owned()
    }
}

pub fn scope_metric(scope: &str, name: &str) -> String {
    if is_en() {
        format!("{scope} {}", metric_label(name))
    } else {
        format!("{scope}{}", metric_label(name))
    }
}
