# JD-305 多栏制表位与换行

2026-12-29，Windows x64。沿用 [UOS 样例](../../../joyoffice/validation/20261227-desktop/README.md) 的双栏宽度、文字和制表位，补测 Microsoft PowerPoint 16.0 build 20625、WPS 演示 12.1.0.30323 以及 JoyDeck 的基线 `910aa5db` 和本次修复。

## 原生行为与实现

[同一份三页样例](probe.py) 左侧为 576 磅双栏框，扣除两侧各 7.2 磅内边距和 12 磅栏距后，每栏可用 274.8 磅。右侧为 295.2 磅单栏对照。文字为 Calibri 22 磅，字距 1.25 磅，字偶距阈值 14 磅。第一、三页分别设置不自动调整和随文字调整形状，第二页改变制表位置、对齐方式和数字长度。

- 两款原生程序均对双栏正文按单栏宽度换行，即使 XML 保留 `wrap="none"`。单栏关闭换行仍允许文字越界。JoyDeck 原先会把双栏也当成可无限延伸的一行。
- 左制表位在 330 磅，或在 261 磅且行尾容不下后面的数字时，两款原生程序都将 Tab 和数字带到次行，重新对齐首个 144 磅制表位。修复了 JoyDeck 在栏外显示数字、换行后丢掉 Tab 宽度两种情况。
- 首框为 `Alpha\tBeta\t315.25`，第二个制表位按 330 磅小数点对齐。PowerPoint 将数字整体左移至栏内，WPS 折到次行的 144 磅位置。本次采用 PowerPoint 的处理。右对齐、居中和小数点对齐的字段受行尾约束，并给前文保留空间。换行后只用本行可见部分计算对齐位置。
- [排版](../../../../crates/joydeck-text/src/layout.rs)与[断行](../../../../crates/joydeck-text/src/breaking.rs)共用段落起点和制表设置。文件的制表位、换行开关及栏数保持原值。沿路径排版的艺术字仍保留整段单行约束。

## 比较结果

分别导出 1920 × 1080 PNG，按 3 页 × 8 行 × 2 个框取 [48 组原生数据](bounds.csv)。每个框内每行取 RGB 三通道均小于 110 的文字像素，依次记录左、上、右、下边界。行数相同且各边差值至多 2 像素视为通过。只比较页面内可见部分。单栏关闭换行时有文字超出页边，本表不评价页外字形、逐像素一致性或系统字体替换。

| 比较 | 行数相同 | 行数及边界均通过 | 同行数样本最大边差 |
| --- | ---: | ---: | ---: |
| JoyDeck 基线与 PowerPoint | 34/48 | 22/48 | 288 px |
| JoyDeck 修复后与 PowerPoint | 48/48 | 48/48 | 1 px |
| JoyDeck 修复后与 WPS | 32/48 | 30/48 | 7 px |

WPS 另有 16 框换行与 PowerPoint 不同。第一、三页第 6 行的双栏框使用 265 磅小数点制表位，WPS 的行尾比 JoyDeck 和 PowerPoint 靠左 7 像素。这些差异保留。跨平台、竖排与复杂双向文字尚未按本样例验收，JD-305 继续进行中。

## 复跑与保存验证

本次 Windows 无界面产品检查通过 1,151 项，0 失败、0 忽略，含 4 项新增文字回归。格式、严格 Clippy、来源指纹、工程门禁及文档检查均通过。原生程序的 PNG 导出和 JoyDeck CLI 的渲染比较单独计数。JoyDeck 交互窗口的验收由集成构建另记。

在仓库根目录使用安装有 Calibri 的 Windows 主机运行。生成器只依赖 Python 标准库和[仓库内模板](../../../../tests/fixtures/joydeck/r1-preview.pptx)，[边界比较](measure.py)需要 Pillow。输出文件和目录使用新路径。

```powershell
cargo xtask build joydeck --headless
cargo xtask check joydeck --headless
$proof = "docs/joydeck/evidence/R3-COLUMN-TABS"
python "$proof/probe.py" target/column-tabs.pptx
target/debug/joydeck-cli.exe render target/column-tabs.pptx --all --output target/column-tabs-render --scale 2
python "$proof/measure.py" target/column-tabs-render
```

复核原生基准时，在两款桌面程序分别打开同一份 PPTX，导出相同尺寸的三张 PNG，按 `MS-tab-1.png` 至 `MS-tab-3.png` 和 `WPS-tab-1.png` 至 `WPS-tab-3.png` 命名。运行 `python "$proof/measure.py" <导出目录> --record target/native-bounds.csv` 可生成独立副本。实测原始输入和脚本重建文件的全部 ZIP 部件解压后逐字节相同。

另用 CLI 将首框的 315.25 改为 316.25，撤销、重做后分别保存为 PPTX 和原生项目。新进程检查 48 个框的正文、段落属性、栏数、换行和制表位。独立读取 PPTX 的 XML，首框保留 144、330、420、510 磅制表位和两栏。两种重开文件与原样例的 PowerPoint 行数及边界对照均通过 48 组。[R3 回归](../../../../scripts/joydeck/verify-r3.py) 20 次 CLI 调用通过。[文字回归](../../../../crates/joydeck-text/src/tests.rs)另测原位插入点、命中、单栏控制和多词换行。
