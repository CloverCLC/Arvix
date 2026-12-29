<div align="center">

<img src="assets/icon.ico" width="88" alt="Arvix">

# Arvix

**Reconcile, total and review WeChat, Alipay, bank and brokerage statements on this computer**

[简体中文](README.md) · [繁體中文](README.zh-TW.md) · [English](README.en.md)

[![Current version](https://img.shields.io/github/v/tag/CloverCLC/Arvix?label=version&color=2f80ed)](https://github.com/CloverCLC/Arvix/tags)
[![Platform](https://img.shields.io/badge/platform-Windows-0078D4)](#-requirements)
[![License](https://img.shields.io/badge/license-AGPL--3.0-A42E2B?logo=gnu&logoColor=white)](LICENSE)

[Features](#-features) · [Statements](#-supported-statements) · [Usage](#-usage) · [Privacy](#-privacy) · [Build](#-build-from-source) · [Release](#-release)

</div>

Arvix is a Windows desktop app written in Rust and GPUI. After you import statements exported by each platform, it removes duplicates, recognizes refunds and internal transfers, and matches bank rows to WeChat, Alipay and Tonghuashun records. Transactions stay on this computer. The interface can follow the system language, or use Simplified Chinese, Traditional Chinese or English.

## ✨ Features

| | |
| --- | --- |
| **Known formats import directly**<br>WeChat Pay, Alipay, ICBC, CCB and Tonghuashun exports are read from their fixed headers. | **Unknown sheets are previewed first**<br>Other sheets with date and amount columns are guessed and previewed. After you confirm, that header is remembered and imported directly next time. |
| **Deduplicate and merge**<br>The same source is deduplicated by transaction id, or by the full row when there is no id. Importing the same period again does not count it twice. | **Refunds and transfers**<br>Refunds, top-ups, withdrawals, transfers between your own accounts and investment moves are recognized, so internal money movement is not counted as income or expense. |
| **Bank matching**<br>Bank rows are matched one-to-one with wallet and brokerage records by date, direction, amount, channel and card number. Unmatched rows go to Unmatched. | **Calendar and trends**<br>View the cash heatmap, details and trends by month or by year. Filter by source, or search party, item or category. |
| **Saved locally**<br>Imported copies stay on this computer. The next launch loads them automatically, and new statements merge with existing data. | **Appearance and language**<br>Light, dark, or follow the system. The window can stay on top. The interface can follow the system, or stay in Simplified Chinese, Traditional Chinese or English. Statement text stays as imported. |

## 📑 Supported statements

| Source | Format | Notes |
| --- | --- | --- |
| WeChat Pay | XLSX | WeChat Pay statement. Encrypted files must be decrypted first. |
| Alipay | CSV | Alipay transaction details |
| ICBC | CSV | Debit-card account details |
| CCB | XLS | Current-account details |
| Tonghuashun | XLS | Cash ledger |
| Other sheets | CSV, XLS, XLSX | A date column and an amount column must be recognizable |

Only CNY statements are supported.

## 🚀 Usage

1. Open Arvix.
2. Choose statement files, or import a whole folder. You can also drop files or a folder onto the window.
3. Known formats import directly. Unknown formats show a preview first. Confirm the source name and columns, then import. If a column is wrong, pick another date, amount, party or note column.
4. On the cash calendar, click a day to see that day's activity. Click again to return to the month or year.
5. Check unmatched bank rows on the Unmatched page.

Settings lists sections on the left and can search them. You can change appearance, interface language and text size, remember keeping the window on top, choose whether the calendar starts on the month or the year, choose whether the heatmap starts on expenses, income, or the daily net, move the data folder, and check for updates.

## 📊 How totals are counted

- Net = income + refunds - expense.
- Income and expense include ordinary transfers and gifts. They are not the same as salary and living costs.
- Expense is counted on the payment day. Refunds are listed separately on the day they arrive.
- Wallet deposits and withdrawals, recognized transfers between your own accounts, small-wallet moves and investment transfers are left out of totals.
- Shared payments and payments made by others that the platform marks as not counted are left out of personal expense.
- Categories are inferred from the original statement and keywords. Treat the original records as the source of truth.

CCB exports often hide the channel. Unmatched card spending is still counted from the bank record.

## 🔒 Privacy

Arvix reads and processes statements on this computer. Imported copies, recognized layouts and interface settings stay local. The program does not upload transactions or collect usage statistics. An update check asks GitHub for the latest version and does not send statements.

A portable copy keeps its default data beside the program:

```text
Arvix.exe
Arvix.ini
ArvixData/
  imports/       Local copies of imported statements
  formats.txt    Confirmed sheet layouts
```

The installer puts the program in `Program Files\Arvix`. Settings and statements then live in `%APPDATA%\Arvix`. An installed copy can start the uninstaller from Settings, About. Statements and settings stay unless the uninstaller is told to delete them.

`Arvix.ini` stores appearance, interface language, text size, keep-on-top, the default period, the default heatmap, whether to check for updates, and any data folder you chose. These settings are not stored with the statement copies.

The data folder is chosen in this order:

1. The `ARVIX_HOME` environment variable. After it is set, the folder cannot be changed in the app.
2. `data=` in `Arvix.ini`.
3. `ArvixData` beside a portable copy, or `%APPDATA%\Arvix` for an installed copy.
4. `%APPDATA%\Arvix`, when the program folder is not writable.

Clearing data in the app only deletes the copies Arvix saved. The original exported files stay where they are. Do not commit statements, `ArvixData` or `Arvix.ini` to a public repository.

## 💻 Requirements

- **Operating system**: Windows
- **Graphics**: A DirectX 11 capable device and driver

## 🔑 Shortcuts

| Action | Keys |
| --- | --- |
| Import statements | Ctrl + O |
| Search party, item or category | Ctrl + F |
| Keep the window on top | The pin button on the title bar |
| Search settings | Ctrl + F on the Settings page |

## 🔧 Build from source

You need:

- A Rust toolchain that supports the 2024 edition
- Visual Studio Build Tools, with Desktop development with C++

From the repository root, in PowerShell:

```powershell
cargo build --release
```

The program is written to `target\release\arvix.exe`.

Run tests:

```powershell
cargo test --release
```

## 📦 Release

Maintainers publish in this order:

1. Create a branch from `main`. If needed, run `.\scripts\release.ps1` to raise the version, then fill in `CHANGELOG.md`.
2. Open a pull request and merge it into `main` after checks pass.
3. Tag the merged commit and push the tag:

```powershell
git checkout main
git pull
git tag v0.4.0
git push origin v0.4.0
```

Replace `v0.4.0` with the version in `Cargo.toml`. The tag must be `v` plus that version. Pushing the tag makes GitHub Actions test, build the portable `Arvix_<version>_x64.exe` and the Setup package `Arvix_<version>_x64-setup.exe`, and publish SHA-256 sums.

A portable copy opens the download page when a newer version is found. Close Arvix, then replace the program. An installed copy downloads Setup in the app. Restart and update asks for permission, then opens Arvix again.

## 🤝 Contributing

`main` is protected. Create a branch from `main`, then open a pull request.

Bug reports and improvements are welcome. Statement files contain account details, so please do not attach original transactions.

## 🙏 Acknowledgements

| Project | Use |
| --- | --- |
| [GPUI](https://github.com/zed-industries/zed) | Native windows and interface |
| [GPUI Component](https://github.com/longbridge/gpui-component) | Buttons, inputs and other interface components |
| [calamine](https://github.com/tafia/calamine) | Reading XLS and XLSX |
| [Argus](https://github.com/Ray-lea/Argus) | Window layout and colour reference |

## 📄 License

Arvix is released under the [GNU Affero General Public License](LICENSE) version 3.

<div align="center">

Arvix · Local reconciliation · Windows

</div>
