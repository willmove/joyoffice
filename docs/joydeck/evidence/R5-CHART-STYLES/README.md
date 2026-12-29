# JD-503 / JD-508 经典图表样式

2026-12-29，Windows x64，基线 `64960643`。本页记录图表分支的自动回归与 JoyDeck 离屏渲染。桌面、PowerPoint 及 WPS 的原生操作由集成验证另记。

JoyDeck 产品构建、格式检查、全目标 Clippy、来源指纹、分层与文档检查通过。产品测试 1,236 项通过，0 失败，安装升级测试按原配置忽略 1 项，需 NSIS 3.11 和对应 Visual Studio 运行库。

## 操作与范围

在「插入 → 图表」选择柱形图、折线图或饼图，或选中一个已有的普通分类图表。打开「图表设计」，可以直接选取常用样式，或展开「全部样式」。中间一格会显示刚选中的其他样式。选中的图表只产生一条样式历史记录，支持撤销与重做。重复选取同一样式不会新增历史记录。

[图库](../../../../crates/joydeck-ui-gpui/src/chart_styles.rs)与[渲染器](../../../../crates/joydeck-render/src/chart/classic_style.rs)共用主题配色。六行依次为纯色、描边、渐变、阴影、浅色边框、深色背景。每行依次展示灰度、彩色和六组主题强调色。号码、效果和配色均有中英文辅助功能名称。图库以示意柱形预览配色，实际图表仍使用原来的数据和类型。

[引擎](../../../../crates/joydeck-engine/src/content.rs)复用既有分类图表类型和预算检查。多选、锁定对象、扩展图表、独立样式或调色板部件不开放该入口。保留序列、数据点和文字的直接格式时，实际颜色可能与示意不同。颜色、渐变与阴影为近似呈现，未验收逐像素一致、现代独立样式部件、快速布局、独立配色编辑和完整工作簿编辑。

## 公开文件

[PowerPoint ChartStyle](https://learn.microsoft.com/en-us/office/vba/api/powerpoint.chart.chartstyle) 的经典编号为 1–48。[MS-ODRAWXML §2.7.3.5](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-odrawxml/d3a2d9da-8f0b-4086-89a2-5906d2d87f96) 规定扩展值比基础值大 100。[读写实现](../../../../crates/joydeck-pptx/src/chart_style.rs)将 `c14:style=142` 读成模型样式 42，同时写入 `mc:Choice` 的 142 和 `mc:Fallback` 的 42。保留保存也支持补齐原本没有样式的图表，遇到重复、未知或有歧义的样式分支则拒绝写回。

[保留写回](../../../../crates/joydeck-pptx/src/preserve_chart.rs)复制原图表部件并更新当前对象的关系。只改样式时，原图表、关系与嵌入工作簿继续保留，数据缓存、独立引用及其他扩展沿用原有内容。一起修改数值或标签时仍校验工作簿绑定和扩展。仅识别带图表 ID 且无嵌套内容的 WPS `chartProps` 标识，未知扩展继续阻止数据改写。

WPS 保存的样式 42 将默认文字色 `lt1` 明写进标题、两根坐标轴和图例。早期样本切换到浅色样式后留下了白底白字。现在对带上述 WPS 标识、无直接图表背景属性的样本，在深浅切换时同步默认段落文字颜色 `lt1` 和 `tx1`。自定义颜色、带变换的颜色和直接应用到文字的格式保留。以下是修正后两份公开 PPTX 经 JoyDeck CLI 重新打开并导出的第 2 页。

| 由样式 42 改为样式 3 | 由样式 2 改为样式 42 |
| --- | --- |
| ![浅色图表上的深色标签](style-03.png) | ![深色图表上的白色标签](style-42.png) |

## 复验

在仓库根目录运行，独立读取使用 python-pptx 1.0.2。CLI 的编辑脚本为 schema 2 命令数组。

```powershell
cargo xtask build joydeck
cargo xtask check joydeck
python -X utf8 scripts/joydeck/verify-r4-r5.py --cli target/debug/joydeck-cli.exe --evidence target/verify-styles.json
python -X utf8 scripts/check_gates.py
python -X utf8 scripts/check_docs.py
```

用仓库内的独立文稿在第 2 页切换样式，另存路径须未占用。

```powershell
@'
[
  {"command":"select","page":2,"shapes":[5]},
  {"command":"content","action":{"kind":"chart-style","style":42}},
  {"command":"undo"},
  {"command":"redo"}
]
'@ | Set-Content -Encoding utf8NoBOM target/style.json
$source = 'tests/fixtures/joydeck/r4-r5/independent-complex.pptx'
target/debug/joydeck-cli.exe edit $source --script target/style.json --output target/styled.pptx
target/debug/joydeck-cli.exe edit $source --script target/style.json --output target/styled.joydeck
target/debug/joydeck-cli.exe render target/styled.pptx --all --output target/style-render
```

- [格式回归](../../../../crates/joydeck-pptx/src/chart_exchange_tests.rs)逐个读写 1–48，校验兼容分支、命名空间别名、原始工作簿再导出、WPS 默认文字与显式颜色分离。引擎回归拒绝 0、49、142、超范围值和非图表选区，检查预检、重复选择及撤销重做。
- [渲染回归](../../../../crates/joydeck-render/src/chart/classic_style.rs)分别对柱形图、折线图和饼图读取实际像素。每种图表的 48 次结果互不相同，共 144 张，另查主题色变化、显式填充优先和深色背景像素。
- [两格式与保留保存](../../../../crates/joydeck-shell/tests/editing.rs)重开 `.joydeck` 和 PPTX，并在切换样式时一起修改标签和数值。另验含未知扩展的输入只改样式，原有工作簿和图表部件字节不变，更新后的图表仍含该扩展。
- [独立脚本](../../../../scripts/joydeck/verify-r4-r5.py)通过 25 次 CLI 调用，对三种插入图表分别写入 42、5、34，保存重开后把第一张改为 3 并编辑数据，检查两条样式分支、标签、全部数值、缓存和 XLSX。
- CLI 另拒绝了样式号 0、49、142、−1、字符串 `"2"` 和小数 2.5。再向样本副本分别插入重复样式和未知的扩展样式命名空间，保留保存均被拒绝。八次失败都未产生目标 PPTX，源文件散列未变。
- 另用 WPS 输出的两份普通柱形图验证 2 → 42 和 42 → 3，均经撤销、重做、两格式保存与独立重开。再做两份同时更新数据的 PPTX，python-pptx 1.0.2 和 openpyxl 3.1.5 均读回首系列第二个数值与工作簿 B3 为 81.25。
