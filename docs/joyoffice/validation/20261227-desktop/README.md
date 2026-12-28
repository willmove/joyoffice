# UOS 25 桌面回归与兼容性续验

2026-12-27，基于 `9adb320a` 及上轮修复。实机仍为 [UOS 25 专业版、DDE / X11、125%](../20261227-061-uos/README.md)。JoyOffice 桌面自动化使用隔离的文稿和配置，WPS 使用本机已有配置和临时文稿。

## X Present 漏采

[原始样本、程序指纹和事件计数](presentation.json) 来自已发布的两版 Linux x86_64 程序。沿用原来的观察器并加日志，重现 Deck 校准或匹配超时。Sheet 的 100 行和 10 万行测试分别有 91 / 145 和 88 / 161 个事件因时间戳稍早于 UST 被丢弃，最大偏差为 0.211129 ms。原逻辑会等待后面的重绘，p95 达 1,822.39 和 1,410.98 ms。

[观察器](../../../../scripts/desktop_frames/xpresent.c) 同时发送 UST、收到事件时的单调时钟与像素哈希。[匹配器](../../../../scripts/desktop_frames/__init__.py) 仅在 UST 领先不超过 1 ms 时取收到时刻，拒绝更大偏差和超过 16 ms 的旧帧。跳过未呈现的 pixmap，保留每个命令的时间下界和目标像素哈希。Deck 用编辑后稳定画面校准，不再依赖查询状态触发新一帧。macOS 仍直接使用 WindowServer 时间，本次只验证解析分支。

| 正式版本 | Deck 媒体页 | Sheet 100 行 | Sheet 10 万行 |
| --- | ---: | ---: | ---: |
| 0.6.0 | 54.94 / 55.39 | 42.75 / 46.64 | 117.80 / 117.60 |
| 0.6.1 | 60.63 / 58.67 | 48.50 / 50.07 | 118.59 / 130.96 |

表中为两轮各 20 次的 p95（毫秒）。12 组 240 个样本均完成，最大修正量 0.218 ms，过期与无效事件均为 0。使用同一批二进制修正了观察偏差，未据此推断产品提速。窗口裁剪读取发生在事件交付后，无法证明物理面板响应时间。GPU 资源消耗、更多设备及物理输入仍待验证。

在有 X11、Xpresent 开发库和 xdotool 的环境，从仓库根目录重新编译观察器。环境变量 DECK、SHEET 分别指向待测 GUI 可执行文件。每次运行使用新输出目录。

```sh
out=$(mktemp -d)
cc -O2 -Wall -Wextra -Werror scripts/desktop_frames/xpresent.c -lXpresent -lX11 -o "$out/xpresent"
python3 scripts/joydeck/measure-presentation.py "$DECK" "$out/xpresent" "$out/deck"
for rows in 100 100000
do
    python3 scripts/joysheet/measure-presentation.py "$SHEET" "$out/xpresent" "$out/sheet-$rows" --rows "$rows"
done
```

## JoyDeck 文字与段落

[制表位编辑器](../../../../crates/joydeck-ui-gpui/src/tab_stops.rs)、[开始页](../../../../crates/joydeck-ui-gpui/src/chrome_edit.rs)、[高亮和字体颜色](../../../../crates/joydeck-ui-gpui/src/format_ui.rs) 与 [Tab 按键](../../../../crates/joydeck-ui-gpui/src/inline_text.rs) 复用现有编辑事务。选择文字时只改相应段落，选择文本框时应用于框内各段。只改默认间隔时保留各段不同的制表位。位置按磅输入，按导出后的 EMU 去重，最多 64 项。

用 python-pptx 新建一张空白页，添加 8 × 3 英寸、22 磅、两段各含两个 Tab 的文本框。实机 GPUI 窗口用系统按键和鼠标操作，分别用 ZIP/XML 和独立启动的 CLI 检查保存结果。[文件指纹和逐项读回](deck.json) 包含以下三份副本。

1. 在开始页的段落组中，给两类制表位同时填入 144 磅。[错误提示](deck-invalid.png) 出现，文档版本仍为 0，未产生修改。改为默认间隔 48 磅，左对齐 144、小数点对齐 330、居中 420、右对齐 510 磅。一次应用、撤销和重做分别到版本 1、2、3，撤销回到未修改状态。
2. 在开始页设置字距 1.25 磅、字偶距阈值 14 磅、黄色高亮、双栏和 12 磅栏距。版本 6 保存后为干净状态。[新进程重开](deck-reopen.png) 后清除高亮，在第二段末尾[实际按 Tab 并输入 Z](deck-tab.png)，再次保存并读回。两段均保留四个位置、字距、阈值与栏距。清除后高亮节点消失。表格的 Tab 仍走原有单元格导航分支，本轮未做表格实窗复验。
3. 用本机 WPS 演示 12.1.2.1130.AK.preload.sw 打开第一份副本，新增空白页并保存。JoyDeck 读回两页，原段落文字及上述格式均保留。开启双栏且正文禁止换行时，330 磅的制表位已超出单栏宽度，WPS 将后一段文字折到下一行，JoyDeck 保持同一行。此处的视觉对齐仍开放。

## JoyDeck PDF 独立复核

[复核脚本](../../../../scripts/joydeck/check-pdf-exchange.py) 从空白 PPTX 生成七页中英双语样本，通过 [Shell](../../../../crates/joydeck-shell/src/output.rs) 和 [PDF 后端](../../../../crates/joydeck-pdf/src/lib.rs) 输出四种布局。[逐布局结果](pdf.json) 和 [19 页渲染总览](pdf-pages.png) 可独立检查。

- qpdf 检查四份文件结构。Poppler 与 pypdf 均提取到各页编号、中文和链接文字，只有备注页包含讲者备注。pdffonts 报告所有使用字体均已嵌入、子集化且有 Unicode 映射。
- 幻灯片 7 页为 960 × 540 磅，备注 7 页、每页三张和每页六张的讲义各 3、2 页，纸张均为 612 × 792 磅。每种布局检查 7 个外部地址、7 个内部跳转目标及全部链接边界。未访问外部地址。
- 将 72 dpi 幻灯片中的背景与正文按透明度重新合成，逐像素与同尺寸 PNG 比较。七页 RGB 各通道最大绝对差为 2（满量程 255）。经 Poppler 渲染检查页序、中文显示、备注位置和末页留白。未验 PDF/A、无障碍标签或所有复杂场景。JD-400 的统一场景工作仍在进行。

## JoyDeck 原生文件与后台导出

[原生模型解码](../../../../crates/joydeck-shell/src/document.rs) 和 [v2 包入口](../../../../crates/joydeck-shell/src/native.rs) 现拒绝将缺失嵌入媒体、缺失图表部件或替换为 PPTX 的模型作为完整项目打开。删除样本中的媒体后，修复前会建立可编辑会话。修复后拒绝且文件字节不变，单独读取同一份 .deckcraft 仍保留警告。链接媒体按既有规则处理。

[跨版本验证脚本](../../../../scripts/joydeck/check-native-exchange.py) 以仓库的 [PowerPoint 编辑过的图表](../../../../tests/fixtures/joydeck/m9-powerpoint-edited-chart.pptx) 为源文件。在修复版中添加一次文字并保存为原生项目，分别用 0.6.0 和 0.6.1 的正式 CLI 再次编辑。修复版重开仍能读到两次编辑和图表，五个嵌入部件与源包逐字节不变。两个旧读取器均拒绝未知必需能力。逐一移除五个部件后，修复版均拒绝编辑，保留输入且不生成目标文件。[指纹与结果](native.json) 按 0.6.0、0.6.1 的顺序记录。

[编辑与保存测试](../../../../crates/joydeck-shell/tests/editing.rs) 另覆盖未来版本、未知必需特性、源格式不符、缺模型、缺源包、递归源、损坏模型、压缩比和 1 MiB 清单上限。未知可选字段和独立部件保留，外部改写及并发保存冲突不覆盖胜出文件。[512 KiB 工作线程测试](../../../../crates/joydeck-shell/tests/r9_compat.rs) 在 UOS Debug 读回历史富文本样本，实际解码使用有独立栈的工作线程。macOS Debug 实窗复核仍开放。

[调度器](../../../../crates/joydeck-shell/src/automation.rs) 在桌面会话切换文稿后立即使旧作业编号失效，运行中的线程退出前仍占用配额。修复前，通过旧编号能读到上一个文稿的结果。[回归](../../../../crates/joydeck-shell/src/automation_tests.rs) 检查查询、取消、释放、请求重放和新编号。无界面会话则允许按原始文稿 ID 和版本查询任务终态。

[真实 MCP 进程验证](../../../../scripts/joydeck/verify-r6-r7.py) 连跑三轮，每轮 33 次 CLI 调用，分别收到 79、100、86 条 MCP 响应，轮询次数随调度变化。[终态摘要](deck.json) 中两次成功为 PDF、图片，三次取消分别由显式取消、关闭文稿和替换文稿触发。超预算编码返回失败。另在真实帧进度出现后关闭标准输入，进程正常退出且未发布 GIF。迟到取消保留已发布图片，旧请求重放不再启动任务。

## JoySheet 数值边界和交换

[概率分布](../../../../crates/joysheet-functions/src/stat/distributions.rs) 对可精确计数的小型二项分布使用包含等号的累积阈值，超几何分布在众数之后按较短区间求和并保留工作量上限。正态置信区间直接反求小尾概率，FISHER 使用反双曲正切。[证券](../../../../crates/joysheet-functions/src/financial/securities.rs) 保留近面值差额并避免长期国库券等价收益率相减损失精度。[ETS](../../../../crates/joysheet-functions/src/ets/input.rs) 以全跨度校准小数日期的步长，并避免重复时间戳取中位数时溢出。

[独立基准脚本](../../../../scripts/joysheet/check-numeric-boundaries.py) 使用整数计数、有理数、60 位十进制、Python 统计函数、已知线性序列及错误类型。基准针对边界选样，不用于估计普通工作簿的出错率。[逐函数结果与指纹](numeric.json) 在 1900、1904 日期系统分别验证 774 个公式，检查日期系统、公式内容和带类型的缓存。两轮保存之间另改无关单元格。

| 每个日期系统 | 首次与基准不同 | JoySheet 重开重算后不同 |
| --- | ---: | ---: |
| 正式版 0.6.1 | 207 | 207 |
| 本次修复版 | 0 | 0 |
| WPS 表格另存，修复版读回 | 224 | 0 |

每套原有差异包括 BINOM.INV 155 项、CONFIDENCE 与 CONFIDENCE.NORM 各 5 项、FISHER 4 项、HYPGEOM.DIST 2 项、TBILLEQ 8 项、DISC 和 YIELDDISC 各 12 项、FORECAST.ETS 和 FORECAST.ETS.STAT 各 2 项。例如 BINOM.INV(4,0.5,5/16) 在第一个命中点应为 1，旧版返回 2。

本机 WPS 表格在独立 Xvfb 会话中打开两份生成的工作簿，发送 Ctrl+Alt+F9 和 Ctrl+S。每套保存结果有 220 项为 `#NAME?`，另有 4 项 FISHER 数值差异。WPS 将 30 个公式中的科学记数改写为十进制，按精确数字令牌核对，函数、引用和运算符均未放宽。JoySheet 再读两份 WPS 文件并重算后，各 774 项全部符合基准。该轮为本机软件互操作，桌面锁屏后未向锁屏会话发送按键。Excel 实时重算和其他函数族待补。

参数、定义域和错误语义参考 Microsoft 公开的 [BINOM.INV](https://support.microsoft.com/en-us/excel/functions/binom-inv-function)、[HYPGEOM.DIST](https://support.microsoft.com/en-us/excel/functions/hypgeom-dist-function)、[CONFIDENCE.NORM](https://support.microsoft.com/en-us/excel/functions/confidence-norm-function)、[FISHER](https://support.microsoft.com/en-us/excel/functions/fisher-function)、[DISC](https://support.microsoft.com/en-us/excel/functions/disc-function)、[YIELDDISC](https://support.microsoft.com/en-us/excel/functions/yielddisc-function)、[TBILLEQ](https://support.microsoft.com/en-us/excel/functions/tbilleq-function)、[FORECAST.ETS](https://support.microsoft.com/en-us/excel/functions/forecast-ets-function)、[FORECAST.ETS.STAT](https://support.microsoft.com/en-us/excel/functions/forecast-ets-stat-function)。边界期望值由脚本独立计算。

## 复跑与总计

仓库根目录运行。CLI 使用本轮 Debug 构建，BASE 指向 0.6.1 正式版 JoySheet CLI，DECK_060 和 DECK_061 分别指向两版 JoyDeck 正式 CLI。Python 环境需要 python-pptx、openpyxl、Pillow、pypdf，另需 qpdf、Poppler、可用中文字体及媒体工具。

```sh
out=$(mktemp -d)
python3 scripts/joydeck/check-pdf-exchange.py target/debug/joydeck-cli "$out/pdf"
python3 scripts/joydeck/check-native-exchange.py target/debug/joydeck-cli "$out/native" --previous "$DECK_060" "$DECK_061"
python3 scripts/joydeck/verify-r6-r7.py --cli target/debug/joydeck-cli --evidence "$out/protocol.json"
python3 scripts/joysheet/check-numeric-boundaries.py "$BASE" target/debug/joysheet-cli "$out/numeric"
# 将 numeric-1900.xlsx 与 numeric-1904.xlsx 复制到独立目录，在外部应用重算并保存为 recalc-1900.xlsx 与 recalc-1904.xlsx
python3 scripts/joysheet/check-numeric-boundaries.py "$BASE" target/debug/joysheet-cli "$out/exchange" --external "$EXTERNAL"
```

- `cargo xtask check joydeck --validation` 1,216 项通过，`cargo xtask check joysheet --validation` 1,610 项通过，1 项默认忽略。两项产品检查包含 fmt 和严格 Clippy。
- `cargo test --workspace --locked --features joydeck/validation,joysheet/automation,joyword/agent --no-fail-fast` 最终串行执行各构建命令，7,044 项通过、0 失败、3 默认忽略。各组均扣除更新器子进程的一次重复输出。较早一次重叠构建导致 ureq 临时产物缺失，单独完整复跑通过。
- 另跑 Release 区间公式重算和大图恢复格式测量，两项通过。缺本机授权的 kaiu.ttf，相关轮廓测试未执行。Python 四组测试合计 282 项，280 项通过、2 项跳过。
