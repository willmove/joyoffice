# JD-503 / JD-508 插入图表和编辑数据

2026-12-29，Windows x64，基线 `910aa5db`。本页记录图表分支自动回归，桌面、PowerPoint 与 WPS 对照按集成构建另记。

## 操作范围

1. 在「插入 → 图表」选择柱形图、折线图或饼图。图表根据当前页面尺寸放置。同页连续插入按五个位置循环错开。新对象自动选中并打开「图表设计」，一次撤销可移除新图表并恢复此前选区。
2. 「图表设计 → 编辑数据」的第一行是系列名，第一列是类别，其余格为数值。新柱形图与折线图含三个系列，饼图含一个系列，均有四个季度。改动多个名称和数字后点「应用」，一次撤销或重做整组改动。「图表标题」与「更改图表类型」沿用既有入口。
3. 表格适用于一至三个系列、一至八个类别的完整普通分类数据。名称不可为空或含控制字符，单项最多 4 KiB。数值必须有限，绝对值不超过 10¹²。较大、缺值、日期或多级类别沿用原单值入口。尚无新增行列、公式计算、完整 Excel 编辑器、图表样式和快速布局。

## 可复现验证

在 Windows 仓库根目录执行，独立读回依赖 Python 的 python-pptx。验证脚本在临时目录生成 `inserted-charts.pptx` 和 `edited-charts.pptx`。

```powershell
cargo xtask build joydeck
cargo xtask check joydeck
python scripts/joydeck/verify-r4-r5.py --cli target/debug/joydeck-cli.exe --evidence target/verify-chart.json
python scripts/check_docs.py
python scripts/check_gates.py
python scripts/joydeck/check_sources.py
```

- 产品构建、格式检查、全目标 Clippy（`-D warnings`）、文档和来源门禁通过。产品回归共 1,212 项通过、0 失败。另有 1 项安装升级测试默认忽略，需 NSIS 3.11 和对应 Visual Studio 运行库。
- [引擎](../../../../crates/joydeck-engine/src/content.rs)验证竖版页面、选区、插入前预检、撤销重做与拒绝无效输入。[网格](../../../../crates/joydeck-ui-gpui/src/chart_grid.rs)核对行列映射、中英文错误位置与单格回退。
- [画布](../../../../crates/joydeck-ui-gpui/src/chrome_nav.rs)在空占位符上插入图表后，原有提示按钮曾盖住图表并拦截点击。现在只在可见、位于前方的顶层图表与空占位符重叠时略去该提示。移开、隐藏或置后图表，提示恢复。占位符仍保留在文稿中。单元测试覆盖上述状态及已选中占位符。
- [保存回归](../../../../crates/joydeck-shell/tests/editing.rs)覆盖新文稿的三种图表、`.joydeck` 和 PPTX 保存重开、改名和修改数值后再次保存，以及外部工作簿的共享字符串和拒绝路径。编辑时保持原数据区域大小。
- [独立检查](../../../../scripts/joydeck/verify-r4-r5.py)对[三页样例](../../../../tests/fixtures/joydeck/r4-r5/independent-complex.pptx)实际执行 25 次 CLI 调用。每页插入一种图表，撤销、重做，修改标题和第二项数据。旧图表和内嵌附件字节保持不变。再次打开并同时修改第一页柱形图与第二页原有外部图表，核对系列名、类别缓存、关系目标和 XLSX。两张图的 B3 均为 92.5，第二页新折线图和第三页新饼图仍为 62.5 和 63.5。
- 另用 python-pptx 1.0.2 和 openpyxl 3.1.5 逐一比较两份演示文稿共八张图表的系列名、类别与全部数值，均与所属工作表一致。三种新图表分别切换至三种已有类型，九组公开文件均能独立读回。多系列改为饼图时文件仍保留多个系列，未据此验收其他程序对多系列饼图的显示。
- 向样例副本分别注入过期标签、公式、重复单元格、越界共享字符串索引、两个系列名指向同一单元格并要求不同改动。CLI 拒绝写出这五份 PPTX，未注入故障的对照组保存成功。原有实现对重复单元格和冲突引用会错误地报告成功。

## 保存边界

[PPTX 保留写回](../../../../crates/joydeck-pptx/src/preserve_chart.rs)沿用 DrawingML 图表的 `c:strRef`、`c:numRef` 与 SpreadsheetML 工作簿绑定。普通内联文本及共享字符串可写回，多个系列的类别缓存同步更新。共享字符串优先复用相同文本或追加新项，其他单元格的引用不变。标签不匹配、公式单元格、不能解析的引用或不支持的扩展会拒绝保留写回，仍可尝试另存原生文稿。此项不覆盖完整图表类型、任意外部数据源、共享链接刷新或完整旧控制协议。
