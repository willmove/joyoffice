# JoyDeck 日常编辑与 Windows 原生对照

2026-12-29，Windows x64。基线 `910aa5db`，集成代码 `06e43986`。本次测试使用 0.6.1 发布之后的开发构建，未变更已发布的程序或版本号。[缺口清单 A 组](../../GAP-BACKLOG-20261225.md) · [当前任务](../../../joydeck/TASKS.md) · [命令矩阵](../../../joydeck/COMMANDS.csv)

## 环境与方法

- 本机 DeckCraft 0.20.0 空白文稿可见插入图表类型菜单、页眉和页脚、动画效果选项及动画窗格。JoyDeck 使用现有 GPUI 控件，未引入参考应用的代码或素材。
- Microsoft PowerPoint 16.0 build 20625 和 WPS 演示 12.1.0.30323 分别生成、打开、导出、另存 PPTX。通过本机文档对象模型执行，记录实际版本和构建号。此机通用 PowerPoint ProgID 默认可能打开 WPS，测试微软产品时先显式启动 Office16，并核实版本。
- JoyDeck 在独立配置目录运行。Windows 实际桌面通过键鼠和辅助功能接口操作。各功能开发构建完成编辑后，分别用 CLI、原生对象模型、独立 ZIP/XML、python-pptx 1.0.2 和 openpyxl 3.1.5 核对对应数据。[交叉读回记录](cross-check.json)中 MS 表示微软 PowerPoint，WPS 表示 WPS 演示。记录包括 12 份页脚样本的 24 次另存及另 8 份文稿的 16 次另存。散列只识别当次生成的文件。
- 最终集成桌面程序 SHA-256 为 `777b4569c202c39e8f789284e29e473f94c32e05a48fb6a996c7ba1e10f57d88`，CLI 为 `21062428a5178962470f6e5c5d96481af623916d25de3d31df5d0eac87f868a9`。最终版本重跑全部产品回归、命令行脚本和原生动画测试，并以桌面重新打开 PowerPoint 另存的动画文稿。

## JD-305 制表位与页脚

1. [三页制表位语料、测量脚本和逐框边界](../../../joydeck/evidence/R3-COLUMN-TABS/README.md)覆盖 48 框。按每行可见文字四边误差不超过 2 px 且行数相同计，与 PowerPoint 一致的框从 22 个增至 48 个，最大误差 1 px。与 WPS 一致 30 个，16 个行数不同，另 2 个行尾不同。采用 PowerPoint 行末回收规则，不修改原文档的换行开关。此处不评价页外字形或像素级完全相同。
2. 在 1210 × 820 实窗打开样例，首框的数字留在第一栏右缘，超宽左制表位带数字折行。选中首框，开始 → 段落 → 制表位，将左制表位从 144 改为 96 磅，Ctrl+Z 回到未修改，Ctrl+Y 恢复，Ctrl+S 保存。两个原生副本均读到左 96、小数点 330、居中 420、右 510 磅。
3. 在 1260 × 800 实窗打开 PowerPoint 两页样本。第一页是含不同语言片段的「研发中心 · 内部资料」，第二页没有页脚。通过插入 → 页眉和页脚隐藏当前页并保存。复显全稿、撤销、重做后再次保存。对应的显示和隐藏按钮随状态互换，文字与缩略图同步更新。两款软件读取隐藏版的对象 Visible 为 0，复显版为 −1，另存后文字不变，第二页仍无页脚。
4. 两个来源分别测试隐藏、恢复、补当前页、补全部、隐藏全部、显示全部，交由两款软件分别读回，共 24 次。逐页比对页脚文本及显隐，全部保持。原生程序关闭页脚时可能移除对象，JoyDeck 通过对象显隐保留文字，**隐藏不清除敏感内容**。补建条件和只读边界见[页脚验证](../../../joydeck/evidence/R3-FOOTER-VISIBILITY/README.md)。

## JD-503、508、308、804 图表和焦点

- 930 × 760 深色实窗，打开 PowerPoint 的第二页，插入 → 图表 → 柱形图。新对象自动选中并切至图表设计。编辑数据打开 3 系列 × 4 类别的网格。把类别 2、系列 1 的 2.8 改为 9，继续输入 x。中文输入法处于组合状态时「应用」提示先结束组合输入，提交 9x 后错误提示准确指向类别 2、系列 1。退格改回 9 后成功应用。Ctrl+Z、Ctrl+Y、Ctrl+S 后独立重开，数据格仍为 9，Esc 可退出网格。实窗观察到输入框光标和实际输入一致，但辅助功能接口曾返回备注焦点，完整读屏和焦点通报仍待复核。
- 实测发现空内容占位符的提示和边框遮住新柱形图。修复后在同尺寸、同文稿重开，提示消失，点击原重叠位置后能选中图表并再次编辑。保留底层占位符。测试也覆盖移开图表、隐藏与层级变化。
- 另用三页样本新增柱形、折线、饼图并修改已有图表。四份工作簿的 B3 分别为 92.5、92.5、62.5、63.5。加上实窗图表，两款软件共另存 10 个图表实例。系列、类别、所有数值逐项与原缓存及内嵌工作簿比对通过。WPS 给饼图加写 `c:explosion val="0"`，python-pptx 会据此报分离饼图，分离量为零。
- 网格适用范围为 1–3 系列、1–8 个完整普通类别。稀疏、日期、多级及超出网格范围的图表保留既有单值入口。其他图表类型、多系列饼图的外部显示、公式与完整 Excel 数据编辑未验收。[故障注入和图表回归](../../../joydeck/evidence/R5-INSERT-CHART/README.md)

## JD-701 逐段动画与路径方向

在 PowerPoint 的两页样本选择第一张的三段正文，添加淡入并在动画窗格选「按段落」。给标题添加弧形并选向下，撤销、重做、保存。启动预览，第一步只显示第一条正文，继续用空格和方向键推进，第四步三段均已出现，标题沿弧形向右移动约四分之一页宽。Esc 返回编辑。PowerPoint 和 WPS 均报告三个淡入和一个向下弧形。用最终程序在 1060 × 780 窗口重开微软另存副本，横向滚动功能区后打开动画窗格，仍选中按段落、向下，时长分别为 500 与 2000 毫秒。

两款原生程序各自创建的 12 条路径表明，方向由 `presetID` 区分，`presetSubtype` 为 0。直线为右 63、下 42、左 35、上 64，弧形为右 58、下 37、左 51、上 44，转弯为右 36、下 50、先上后右 57、上 43。JoyDeck 独立计算显式路径并保留旧子类型的读回。不保证曲线每个控制点与外部程序相同。两套原生输入各经 JoyDeck 添加 3 段淡入和 12 条路径，再分别用两个程序读回，四次均识别 15 个单击效果。JoyDeck 重读每份副本，均还原为一个分段效果和 12 条路径。

回归曾复现第三段后新加第四段时旧时序无法保存。现按段落层级和有效内容更新目标，保留普通文字修改时的原始时序；遇到无法完整重建的复杂时序继续拒绝覆盖。写出前按展开后的节点计算每页 10,000 个效果的预算。[编辑与时序测试](../../../../crates/joydeck-shell/tests/editing.rs) · [写出预算测试](../../../../crates/joydeck-pptx/src/write/timing.rs)

## 回归与复跑

Windows x64 的 JoyDeck 产品检查共 1,228 项通过，0 失败，1 项安装升级演练默认忽略，需 NSIS 3.11 和对应的 Visual Studio 运行库。含格式、全目标严格 Clippy、来源、依赖和任务引用检查。独立 R1、R2、R3、R4/R5、R6/R7 分别执行 28、20、20、25、35 次 CLI 检查，最后一组收到 76 个 MCP 响应，进度通知条数会随运行变化。注册表复核 329 个上游 ID、32 个类型化编辑、24 个方法和 11 个旧编辑入口。此次[命令表](../../../joydeck/COMMANDS.csv)更新 11 行，保留 329 个原始 ID，213 行仍待分类。

在仓库根目录按[产品开发指南](../../../joydeck/DEVELOPMENT.md)准备工具链，独立脚本使用[语料依赖](../../../joydeck/evidence/R9/corpus-tools-versions.txt)。下方两次原生调用要求本机已安装对应程序，测试生成自己的临时文稿。[PowerPoint 结果](PowerPoint.json) · [WPS 结果](WPS.json) · [复跑脚本](animation.ps1)

```powershell
cargo xtask build joydeck
cargo xtask check joydeck
$cli = 'target/debug/joydeck-cli.exe'
$evidence = Join-Path $env:TEMP ([guid]::NewGuid().ToString())
New-Item -ItemType Directory -Path $evidence
foreach ($id in 'r1-registry','r1','r2','r3','r4-r5','r6-r7') {
    python "scripts/joydeck/verify-$id.py" --cli $cli --evidence "$evidence/$id.json"
}
$check = 'docs/joyoffice/validation/20261229-joydeck/animation.ps1'
pwsh.exe -NoProfile -File $check -Product PowerPoint -Cli $cli
pwsh.exe -NoProfile -File $check -Product WPS -Cli $cli
python scripts/check_docs.py
python scripts/check_gates.py
```

此次未验证 macOS、Linux 或 Windows 其他 DPI 的实窗、真实读屏语音、自由路径、切换声音、反向转场以及 CPU、GPUI 与放映的同时间逐帧一致性。以上用例只更新对应子项。
