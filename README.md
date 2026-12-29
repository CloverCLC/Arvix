<div align="center">

<img src="assets/icon.ico" width="88" alt="Arvix">

# Arvix

**在本机对账、汇总并查看微信、支付宝、银行和证券流水**

[简体中文](README.md) · [繁體中文](README.zh-TW.md) · [English](README.en.md)

[![当前版本](https://img.shields.io/github/v/tag/CloverCLC/Arvix?label=%E5%BD%93%E5%89%8D%E7%89%88%E6%9C%AC&color=2f80ed)](https://github.com/CloverCLC/Arvix/tags)
[![平台](https://img.shields.io/badge/%E5%B9%B3%E5%8F%B0-Windows-0078D4)](#-系统要求)
[![许可证](https://img.shields.io/badge/%E8%AE%B8%E5%8F%AF%E8%AF%81-AGPL--3.0-A42E2B?logo=gnu&logoColor=white)](LICENSE)

[特性](#-特性) · [支持的账单](#-支持的账单) · [使用](#-使用) · [隐私](#-隐私) · [构建](#-从源码构建)

</div>

Arvix 用 Rust 和 GPUI 做成 Windows 桌面程序。导入各平台导出的账单后，它会去重、识别退款和内部划转，并把银行流水与微信、支付宝、同花顺记录对上。交易记录只保存在本机。界面可用简体中文、繁體中文或 English，默认跟随系统。

## ✨ 特性

| | |
| --- | --- |
| **已知格式直接导入**<br>微信支付、支付宝、工商银行、建设银行和同花顺的导出文件按固定表头读取。 | **未知表格先预览**<br>其他带日期和金额列的表格会先猜测列，并显示预览。确认后记住这种表头，下次直接导入。 |
| **去重与合并**<br>同一来源按交易号去重；没有交易号时按完整记录去重。重复导入同一时段不会重复计算。 | **退款与划转**<br>识别退款、充值提现、本人互转和投资划转，避免把内部资金移动算成收支。 |
| **银行对账**<br>按日期、方向、金额、渠道和卡号，把银行流水与钱包、证券记录一对一匹配。对不上的列入待核对。 | **日历与趋势**<br>按月或按年查看收支热力图、明细和趋势。可按来源筛选，也可搜索对方、商品或分类。 |
| **本机保存**<br>导入的账单副本留在本机。下次打开会自动载入，新账单与已有数据合并。 | **外观与语言**<br>浅色、深色或跟随系统。窗口可以置顶。界面语言可跟随系统，或固定为简体中文、繁體中文、English。账单原文保持导入时的样子。 |

## 📑 支持的账单

| 来源 | 格式 | 说明 |
| --- | --- | --- |
| 微信支付 | XLSX | 微信支付账单流水。加密文件需先解密。 |
| 支付宝 | CSV | 支付宝交易明细 |
| 工商银行 | CSV | 借记卡账户明细 |
| 建设银行 | XLS | 活期账户明细 |
| 同花顺 | XLS | 资金流水 |
| 其他表格 | CSV、XLS、XLSX | 需要能识别出日期列和金额列 |

目前只处理人民币记账。

## 🚀 使用

1. 打开 Arvix。
2. 选择账单文件，或导入整个文件夹。也可以把文件或文件夹拖进窗口。
3. 已知格式会直接导入。未知格式会先显示预览，核对来源名称和列之后再导入。列不对时，可以改选日期、金额、对方和摘要列。
4. 在收支日历中点击某一天查看当天收支，再点一次返回整月或全年。
5. 在待核对中检查尚未配对的银行流水。

设置页可以切换外观和界面语言，并更改数据保存位置。

## 📊 统计口径

- 净额 = 收入 + 退款 - 支出。
- 收入和支出包含普通转账、红包，不能直接视为工资和生活消费。
- 支出按支付日计，退款按到账日单列。
- 钱包存取、提现、已识别的本人互转、小荷包转入转出和投资划转不计入收支。
- 平台标为不计收支的共享支付、他人代付不计入个人支出。
- 分类依据原始账单和关键词推断，请以原始记录为准。

建设银行导出里的渠道经常被遮挡。对不上的刷卡消费仍按银行记录计入。

## 🔒 隐私

Arvix 在本机读取和处理账单。导入的副本、识别规则、外观和语言设置都保存在本机，程序不上传交易记录，也不做使用统计。

默认数据目录在程序旁边：

```text
Arvix.exe
Arvix.ini
ArvixData/
  imports/       已导入账单的本地副本
  formats.txt    已确认的表格识别规则
```

`Arvix.ini` 记录外观主题、界面语言，以及另行指定的数据目录。主题和语言不放在 `ArvixData` 里。

数据目录按下面的顺序确定：

1. 环境变量 `ARVIX_HOME`。设置后不能再在软件里更改位置。
2. `Arvix.ini` 中的 `data=`。
3. 程序旁边的 `ArvixData`。
4. 程序目录不可写时，使用 `%APPDATA%\Arvix`。

在软件里清空数据，只会删除 Arvix 保存的副本，原来导出的账单文件仍在。请勿把账单、`ArvixData` 或 `Arvix.ini` 提交到公开仓库。

## 💻 系统要求

- **操作系统**：Windows
- **图形**：支持 DirectX 11 的图形设备与驱动

## 🔑 快捷键

| 操作 | 按键 |
| --- | --- |
| 导入账单 | Ctrl + O |
| 搜索对方、商品或分类 | Ctrl + F |
| 置顶窗口 | 标题栏上的置顶按钮 |

## 🔧 从源码构建

构建前需要：

- Rust 工具链，需支持 2024 edition
- Visual Studio Build Tools，勾选“使用 C++ 的桌面开发”

在仓库根目录用 PowerShell 运行：

```powershell
cargo build --release
```

生成的程序位于 `target\release\arvix.exe`。

运行测试：

```powershell
cargo test --release
```

## 🤝 参与贡献

`main` 受分支保护。请从 `main` 新建分支，再提交拉取请求。

欢迎报告问题和提出改进。账单文件含有账户信息，反馈时请勿附上原始流水。

## 🙏 致谢

| 项目 | 用途 |
| --- | --- |
| [GPUI](https://github.com/zed-industries/zed) | 原生窗口与界面 |
| [GPUI Component](https://github.com/longbridge/gpui-component) | 按钮、输入框等界面组件 |
| [calamine](https://github.com/tafia/calamine) | 读取 XLS 和 XLSX |
| [Argus](https://github.com/Ray-lea/Argus) | 窗口布局与配色参考 |

## 📄 许可证

Arvix 依据 [GNU Affero General Public License](LICENSE) 第 3 版发布。

<div align="center">

Arvix · 本机收支对账 · Windows

</div>
