<div align="center">

<img src="assets/icon.ico" width="88" alt="Arvix">

# Arvix

**在本機對帳、彙總並查看微信、支付寶、銀行和證券流水**

[简体中文](README.md) · [繁體中文](README.zh-TW.md) · [English](README.en.md)

[![目前版本](https://img.shields.io/github/v/tag/CloverCLC/Arvix?label=%E7%9B%AE%E5%89%8D%E7%89%88%E6%9C%AC&color=2f80ed)](https://github.com/CloverCLC/Arvix/tags)
[![平台](https://img.shields.io/badge/%E5%B9%B3%E5%8F%B0-Windows-0078D4)](#-系統要求)
[![授權條款](https://img.shields.io/badge/%E6%8E%88%E6%AC%8A%E6%A2%9D%E6%AC%BE-AGPL--3.0-A42E2B?logo=gnu&logoColor=white)](LICENSE)

[特性](#-特性) · [支援的帳單](#-支援的帳單) · [使用](#-使用) · [隱私](#-隱私) · [建置](#-從原始碼建置) · [發布](#-發布)

</div>

Arvix 用 Rust 和 GPUI 做成 Windows 桌面程式。匯入各平台匯出的帳單後，它會去重、識別退款和內部劃轉，並把銀行流水與微信、支付寶、同花順記錄對上。交易記錄只保存在本機。介面可用简体中文、繁體中文或 English，預設跟隨系統。

## ✨ 特性

| | |
| --- | --- |
| **已知格式直接匯入**<br>微信支付、支付寶、工商銀行、建設銀行和同花順的匯出檔案按固定表頭讀取。 | **未知表格先預覽**<br>其他帶日期和金額列的表格會先猜測欄位，並顯示預覽。確認後記住這種表頭，下次直接匯入。 |
| **去重與合併**<br>同一來源按交易號去重；沒有交易號時按完整記錄去重。重複匯入同一時段不會重複計算。 | **退款與劃轉**<br>識別退款、儲值提領、本人互轉和投資劃轉，避免把內部資金移動算成收支。 |
| **銀行對帳**<br>按日期、方向、金額、渠道和卡號，把銀行流水與錢包、證券記錄一對一匹配。對不上的列入待核對。 | **日曆與趨勢**<br>按月或按年查看收支熱力圖、明細和趨勢。可按來源篩選，也可搜尋對方、商品或分類。 |
| **本機儲存**<br>匯入的帳單副本留在本機。下次開啟會自動載入，新帳單與已有資料合併。 | **外觀與語言**<br>淺色、深色或跟隨系統。視窗可以置頂。介面語言可跟隨系統，或固定為简体中文、繁體中文、English。帳單原文保持匯入時的樣子。 |

## 📑 支援的帳單

| 來源 | 格式 | 說明 |
| --- | --- | --- |
| 微信支付 | XLSX | 微信支付帳單流水。加密檔案需先解密。 |
| 支付寶 | CSV | 支付寶交易明細 |
| 工商銀行 | CSV | 金融卡帳戶明細 |
| 建設銀行 | XLS | 活期帳戶明細 |
| 同花順 | XLS | 資金流水 |
| 其他表格 | CSV、XLS、XLSX | 需要能識別出日期欄和金額欄 |

目前只處理人民幣記帳。

## 🚀 使用

1. 開啟 Arvix。
2. 選擇帳單檔案，或匯入整個資料夾。也可以把檔案或資料夾拖進視窗。
3. 已知格式會直接匯入。未知格式會先顯示預覽，核對來源名稱和欄位之後再匯入。欄位不對時，可以改選日期、金額、對方和摘要欄。
4. 在收支日曆中點擊某一天查看當天收支，再點一次返回整月或全年。
5. 在待核對中檢查尚未配對的銀行流水。

設定頁左側是分組，也可以搜尋設定項。可以切換外觀、介面語言和字號，記住視窗置頂，選擇開啟時按月或按年、熱力圖看支出、收入或淨額正負，變更資料儲存位置，並檢查更新。

## 📊 統計口徑

- 淨額 = 收入 + 退款 - 支出。
- 收入和支出包含普通轉帳、紅包，不能直接視為工資和生活消費。
- 支出按支付日計，退款按到帳日單列。
- 錢包存取、提領、已識別的本人互轉、小荷包轉入轉出和投資劃轉不計入收支。
- 平台標為不計收支的共享支付、他人代付不計入個人支出。
- 分類依據原始帳單和關鍵詞推斷，請以原始記錄為準。

建設銀行匯出裡的渠道經常被遮擋。對不上的刷卡消費仍按銀行記錄計入。

## 🔒 隱私

Arvix 在本機讀取和處理帳單。匯入的副本、識別規則和介面設定都保存在本機，程式不上傳交易記錄，也不做使用統計。檢查更新時會向 GitHub 查詢版本，不會傳送帳單。

便攜版的預設資料目錄在程式旁邊：

```text
Arvix.exe
Arvix.ini
ArvixData/
  imports/       已匯入帳單的本機副本
  formats.txt    已確認的表格識別規則
```

安裝版裝到 `Program Files\Arvix`。設定和帳單改存在 `%APPDATA%\Arvix`。可在設定的「關於」裡開啟解除安裝程式；帳單和設定預設保留，解除安裝時可以勾選一併刪除。

`Arvix.ini` 記錄外觀、介面語言、字號、置頂、預設統計範圍、預設熱力圖、是否檢查更新，以及另行指定的資料目錄。這些設定不放在帳單資料目錄裡。

資料目錄按下面的順序確定：

1. 環境變數 `ARVIX_HOME`。設定後不能再在軟體裡變更位置。
2. `Arvix.ini` 中的 `data=`。
3. 便攜版使用程式旁邊的 `ArvixData`；安裝版使用 `%APPDATA%\Arvix`。
4. 程式目錄不可寫時，使用 `%APPDATA%\Arvix`。

在軟體裡清空資料，只會刪除 Arvix 儲存的副本，原來匯出的帳單檔案仍在。請勿把帳單、`ArvixData` 或 `Arvix.ini` 提交到公開倉庫。

## 💻 系統要求

- **作業系統**：Windows
- **圖形**：支援 DirectX 11 的圖形裝置與驅動

## 🔑 快速鍵

| 操作 | 按鍵 |
| --- | --- |
| 匯入帳單 | Ctrl + O |
| 搜尋對方、商品或分類 | Ctrl + F |
| 置頂視窗 | 標題列上的置頂按鈕 |
| 在設定頁搜尋設定項 | 開啟設定後按 Ctrl + F |

## 🔧 從原始碼建置

建置前需要：

- Rust 工具鏈，需支援 2024 edition
- Visual Studio Build Tools，勾選「使用 C++ 的桌面開發」

在倉庫根目錄用 PowerShell 執行：

```powershell
cargo build --release
```

產生的程式位於 `target\release\arvix.exe`。

執行測試：

```powershell
cargo test --release
```

## 📦 發布

維護者按下面的順序發版：

1. 從 `main` 開分支，需要時執行 `.\scripts\release.ps1` 提高版本號，並填寫 `CHANGELOG.md`。
2. 提交拉取請求，等檢查通過後合併進 `main`。
3. 在合併後的提交上打標籤並推送：

```powershell
git checkout main
git pull
git tag v0.4.0
git push origin v0.4.0
```

把 `v0.4.0` 換成 `Cargo.toml` 裡的版本。標籤必須是 `v` 加上這個版本號。推送標籤後，GitHub Actions 會測試、建置便攜版 `Arvix_<版本>_x64.exe` 和安裝包 `Arvix_<版本>_x64-setup.exe`，並附上 SHA-256。

便攜版發現新版本後開啟下載頁，關閉程式再替換。安裝版會在應用內下載安裝包，點「重新啟動並更新」後授權安裝，完成後自動開啟。

## 🤝 參與貢獻

`main` 受分支保護。請從 `main` 新建分支，再提交拉取請求。

歡迎回報問題和提出改進。帳單檔案含有帳戶資訊，回饋時請勿附上原始流水。

## 🙏 致謝

| 專案 | 用途 |
| --- | --- |
| [GPUI](https://github.com/zed-industries/zed) | 原生視窗與介面 |
| [GPUI Component](https://github.com/longbridge/gpui-component) | 按鈕、輸入框等介面元件 |
| [calamine](https://github.com/tafia/calamine) | 讀取 XLS 和 XLSX |
| [Argus](https://github.com/Ray-lea/Argus) | 視窗版面與配色參考 |

## 📄 授權條款

Arvix 依據 [GNU Affero General Public License](LICENSE) 第 3 版發布。

<div align="center">

Arvix · 本機收支對帳 · Windows

</div>
