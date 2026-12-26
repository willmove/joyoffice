# JoySheet 中文办公专项 · 地区格式

2026-12-26 在 Windows 上核对了 Microsoft Excel 16.0 Build 20625 与 WPS 表格 12.0 Build 30323。原来 `[$-804]dddd` 和 `[$-zh-CN]dddd` 会将 2024 年 2 月 29 日显示为 Thursday。现在单元格和 `TEXT()` 均显示星期四。

## 已覆盖的格式

在同一格式分段内解析十六进制 Windows LCID 或语言地区标记，地区信息用于月份、星期和上午下午文字。下表给出 2024 年 2 月 29 日 18 点在 Excel 上实测的 `mmm mmmm mmmmm`、`ddd dddd`、`h:mm AM/PM`。

| 标记 | 月份 | 星期 | 时间 |
| --- | --- | --- | --- |
| `[$-804]`、`[$-zh-CN]` | 2月 二月 二 | 周四 星期四 | 6:00 下午 |
| `[$-404]`、`[$-zh-TW]` | 二月 二月 二 | 週四 星期四 | 6:00 下午 |
| `[$-409]`、`[$-en-US]`、`[$-809]`、`[$-en-GB]` | Feb February F | Thu Thursday | 6:00 PM |
| `[$-411]`、`[$-ja-JP]` | 2 2月 2 | 木 木曜日 | 6:00 午後 |
| `[$-412]`、`[$-ko-KR]` | 2 2월 2 | 목 목요일 | 6:00 오후 |

也支持三位 LCID 前补零、标签大小写变化、`aaa` / `aaaa` 与 `A/P`。无地区标签时沿用原有英文月份、`ddd` / `dddd` 和 `A/P` 规则，东亚星期格式 `aaa` / `aaaa` 采用本机中文 Excel 实测的“四 / 星期四”。分段、双引号及反斜杠转义独立处理。

例如 `[$￥-zh-CN]#,##0.00` 显示 ￥1,234,567.89，`[$₩-412]#,##0` 显示 ₩1,234,568。保留半角 ¥、全角 ￥、$、₩、€ 和多字符货币符号的原始拼写。将全角 ￥ 识别为货币。地区标记本身不会强制改变本机数字分隔符。本次未扩展系统默认区域自动检测、其他语言的日期词表、农历、年号及 `DBNum`。未识别的地区标记保留原格式串，显示沿用默认规则。

## 文件导入、另存和重开实测

每个原生工作簿有 336 行。A 列写入日期或数值并设置 `NumberFormat`，B 列写入引用 A 列且使用同一格式码的 `TEXT` 公式。保存前分别读取两个单元格的 `Text`。Excel 的样本各使用 1900、1904 日期系统，日期序列号相差 1462。WPS 使用 1900。所有样本均由独立 COM 实例生成。

| 原生参照 | 修改前 JoySheet 每列匹配 | 修改后 JoySheet 每列匹配 | 另存时 A 列格式码一致 | 原软件重开并完整重算后每列匹配 |
| --- | ---: | ---: | ---: | ---: |
| Excel 1900 | 84 / 336 | 336 / 336 | 336 / 336 | 336 / 336 |
| Excel 1904 | 84 / 336 | 336 / 336 | 336 / 336 | 336 / 336 |
| WPS 1900 | 84 / 336 | 207 / 336 | 336 / 336 | 336 / 336 |

WPS 的 129 行差异主要是词形和时间缩写。例如 `[$-804]mmm ddd` 的二月周四，Excel 显示“2月 周四”，WPS 显示“二月 四”。本次采用 Excel 的结果。WPS 直接读取 JoySheet 另存文件并执行局部计算时，公式列有 129 行保留了 Excel 口径的缓存，执行 `CalculateFull` 后全部恢复成 WPS 的显示。上述重开测试比较的是各自与原文件的一致性，不代表两款软件的显示相同。

## 复验

1. 为上表标记准备样本。原生矩阵使用 11 个明确标签（上表除 `en-GB`）和无标签对照，各 26 行。覆盖 2024 年 12 个月、2023 年 1 月 1 至 7 日、带中文年月日的日期、转义文字、累计小时、负数、百分比和多分段格式。另加 8 个货币或数字格式各 3 种正、负、零值。
2. 运行 `joysheet-cli cat input.xlsx --range A1:B336 --csv` 比较两列显示，运行 `joysheet-cli check input.xlsx --json --max-report 500` 比较公式缓存和往返类别。用 `joysheet-cli convert input.xlsx output.xlsx` 另存。
3. 由工作表 A 列各单元格的样式索引查找 `xl/styles.xml` 中的 `cellXfs` 和自定义 `numFmt`，对比前后解析出的 `formatCode`。用原软件只读重开输出文件，调用 `CalculateFull` 并读取两列显示。
4. 脱离 Office 的自动化回归可运行 `cargo test --locked -p joysheet-numfmt regional_`。见 [地区格式测试](../../../crates/joysheet-numfmt/src/tests.rs)。上述原生样本为本机临时工作簿，未纳入仓库。未进行人工界面验收。

格式码与语言标识参考 Microsoft 的 [自定义数字格式指南](https://support.microsoft.com/en-us/excel/review-guidelines-for-customizing-a-number-format) 及 [LCID 结构](https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-lcid/63d3d639-7fd2-4afb-abbe-0d5b5551eef8)。词形和显示差异来自上述实测。
