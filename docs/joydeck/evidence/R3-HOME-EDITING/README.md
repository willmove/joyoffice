# JoyDeck 开始页编辑复验

2026-12-26，Windows x64。基于 `feat/joydeck-ui-parity-a` 的 `f8a55c7f` 加本次修改，使用 `cargo xtask build joydeck` 的 Debug 构建。为区别已安装版本，实测程序副本名为 `JoyDeckReview.exe`，与 `target/debug/joydeck.exe` 的 SHA-256 均为 `4016594cbb19cd7310e19223e6d9a3ffe346b8b60fb28e98b95b5e86ac098025`。

## 实窗操作与文件读回

用 python-pptx 生成单页 PPTX，含偏移的标题占位符、四个文本框和 2×2 表格。用原生文件对话框打开，以下记录来自鼠标与键盘操作。

1. [初始页面](01-before.jpg)中选中红色粗体 25 pt 的 SOURCE，双击格式刷。右键单击 Right click，[弹出菜单](02-context.jpg)且标题栏未出现修改标记。关闭菜单后单击 Cell B 两次，[第二次提示格式相同](03-cell-noop.jpg)，其余三个单元格仍为原格式。
2. 此时没有重新启用格式刷。拖选 [two](04-range.jpg)，再在同一文本框内拖选 [one](05-inline.jpg)。Esc 取消格式刷，Ctrl+Z 只撤销对 one 的操作。最终 two 是红色粗体，左右两段仍为深色常规体。
3. 双击含 `İ ı Kx Test` 的文本框，Ctrl+A 后在 Aa 菜单选择小写。[转换后选区仍然覆盖完整文字](08-lower.jpg)。点击「重置」，标题恢复版式位置。Ctrl+Z [还原标题位置](10-reset-undo.jpg)，Ctrl+Y 再次重置。
4. Ctrl+S 保存，关闭进程，重新启动并从最近文件打开。[重开结果](12-reopen.jpg)保留先前的文字、格式及标题位置。python-pptx 独立读回得到 `i̇ ı kx test`，首字为 U+0069 和 U+0307。two 与 Cell B 为 25 pt 粗体，one 和 three 为 22 pt 常规体，Cell A/C/D 为 19 pt 常规体，Right click 仍为 21 pt 常规体。标题左边距由 2 英寸恢复到 0.5 英寸。
5. 选中 Cell B，单击格式刷，依次单击 Cell C、Cell A。[仅 Cell C 应用格式](13-single.jpg)。撤销后关闭文稿。

## 自动回归与边界

本机运行 `cargo xtask check joydeck`（1,172 通过、1 忽略）、`cargo xtask check joyword`（4,283 通过、3 忽略），均含格式和产品严格 Clippy 检查。两套检查都包含公共组件，计数分别记录。来源指纹、文档、命令清单及 `scripts/check_gates.py` 均通过。

- [引擎测试](../../../../crates/joydeck-engine/tests/r9_formatting.rs)覆盖变长 Unicode、光标和反向选区、跨段字段、空范围、超预算失败、跨对象混合格式，以及锁定和缺少可继承几何的占位符。
- [界面测试](../../../../crates/joydeck-ui-gpui/src/format_painter.rs)覆盖表格目标核对、单次与连续模式、命令失败后重试、选区边界和非目标段落。右键、连续刷、拖选和取消另见上方实窗记录。
- [会话测试](../../../../crates/joydeck-shell/tests/editing.rs)覆盖变长转换后的局部格式、相同内容不追加历史、撤销重做及 PPTX 和原生 `.joydeck` 重开。整页重置另有 PPTX 回归。
- 混合属性、超预算失败、无父级占位符与原生格式读回由自动测试覆盖。实窗范围限于本次 Windows Debug PPTX 场景。未验收 macOS、Linux、发布包、完整 JD-305 或 JD-500。

## 合并前复审

2026-12-26，在 PR #171 复审时，新增 Unicode 词边界与希腊语词尾西格玛处理，覆盖组合字符、撇号、跨 run、字段边界和局部选区。格式刷同步处理项目符号跟随文字与显式字号、字体和颜色的互斥关系，混合源保留目标设置。新增会话回归覆盖这三项设置的撤销、重做及 PPTX / `.joydeck` 保存重开。

Windows x64 Debug 构建 SHA-256 为 `ab04da12abc7f11dbe7eb8436cac62530c17f64e2e31b6b3fe2462782dcab2a6`。实窗中将 `éCLAIR DON'T` 转为 `Éclair Don't`，将 `ΟΣ ΟΣΤ ΟΣ` 转为 `ος οστ ος`。从跟随文字的蓝色项目符号复制格式到原有红色显式项目符号，目标项目符号随文字变蓝；单步撤销恢复红色，重做再次变蓝。[保存后截图](14-audit-saved.jpg) · [退出并重开截图](15-audit-reopen.jpg)。python-pptx 独立读回两处文字，并确认目标段落包含 `buClrTx`、`buSzTx`、`buFontTx` 且不含显式项目符号颜色、字号或字体。

本次 `cargo xtask check joydeck` 共 1,177 通过、1 忽略，并通过 fmt、严格 Clippy、文档和来源指纹检查。实窗范围为 Windows x64 Debug。

