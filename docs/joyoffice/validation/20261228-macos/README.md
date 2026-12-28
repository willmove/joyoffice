# JoyWord 与 JoyDeck 在 macOS 上的实测和修复

2026-12-28，Mac mini，Apple M4，24 GiB，macOS 27.2.1 arm64，1920 × 1080 单屏 1×。基线 `5878d275`，Rust 1.100.1。使用校验过的 0.6.1 正式发布包和本地 Debug 构建，交叉检查使用 Microsoft Word 与 PowerPoint 16.118.1、WPS Office 12.1.29181、Safari 27.2。

这是本机自动化实测。对隔离配置中的应用窗口发送鼠标和键盘事件，使用系统剪贴板，按窗口截屏。桌面控制接口辅助检查编辑状态和保存副本。用 python-docx、python-pptx、OOXML 部件及 pypdf 独立读回文件。只用自建文稿和仓库样本的副本。没有进行真人键盘或辅助技术验收。

## JoyWord

### 页眉、页脚与打印预览

在两页 DOCX 中进入页眉后，鼠标重新定位会把光标移回正文。输入 8 后出现了[正文被改为“检查8标题”](head-click8.png)。修复后单击、拖选按当前页眉或页脚命中。双击切换区域时沿用编辑引擎的分节、保护及退出逻辑。GPUI 回归在修复前捕获了正文与页眉选区不符的问题。

- 双击进入[页眉](word-head.png)，点击行首输入 7，撤销并重做。再由功能区进入页脚，点击行尾输入 8 并[插入 PAGE](word-pagenum.png)。保存、重开并让 Word 再保存副本。两份文件均读到“7页眉 Header”和“页脚 Footer 8 1”，仍含 PAGE 域，正文 5 段与输入一致。PDF 的两页分别读到页码 1、2。
- 未保存时按 Cmd+P 从第一页翻到[第二页](word-page2.png)，Esc 退出。重开后关闭和恢复标尺，再从文件页进入打印预览，前后翻页并退出。非 Windows 平台共用文档快照和单页栅格预算。自动测试覆盖当前页、越界、隐藏编辑标记及后续编辑不改变已有快照。
- 本机没有配置打印机。macOS 只验证应用内预览，尚未接入系统打印对话框和队列。未验证物理出纸、Windows 打印及 Linux 实窗。

### 公式修订

让 Word 另存 5 份 DOCX，在 JoyWord 打开、执行全部接受、保存和读回。4 份带修订的副本再由 Word 保存并检查标记。对照 [v0.6.1、当前构建、保存及 Word 再保存结果](equations.json)。

| 输入 | 0.6.1 中读到的公式 | 本次读回与修订处理 |
| --- | --- | --- |
| 混合作者 | 空白 | [显示 x+2](jw-mixed.png)，保留两位作者的两处标记 |
| 部分插入 | +2 | 显示 x+2，保留一处标记 |
| 含分数与根号的修订 | `()/(√())` | [显示 (x+2)/(√y)](jw-complex.png)，保留三处标记 |
| 同作者完整插入 | x+2 | 接受保留公式并移除修订，另从输入执行全部拒绝后公式消失 |
| 无修订对照 | `(x+2)/(√y)` | 内容不变 |

[修复前窗口](review-before.png)。按 ECMA-376 Part 1 §22.1 的 Office Math 结构，在 `m:r` 内递归读取插入和移入文字，沿用深度限制与符号字体映射。删除和移出文字不显示。只把支持的完整插入当作可接受或拒绝的修订。其余复杂标记保留原文，自动回归检查了接受、拒绝和保存。未覆盖任意局部修订编辑、MathType 和 OLE。

WPS 分别打开 JoyWord 输出的[混合作者](wps-mixed.png)、[部分修订](wps-partial.png)、[分数与根号](wps-complex.png)、[完整接受](wps-whole.png)副本。在正文输入并退格删除一个字符后保存，确认四份文件均被重写。WPS 把分子的两处同作者插入合并为一处，另保留根号内的插入。JoyWord 对这 4 份 WPS 副本分别执行全部接受和全部拒绝，共 8 份结果均保持输入的公式文字和修订。每条 WPS 标记记录父元素、作者、日期和文字。

### Markdown 原位编辑

0.6.1 中点击两个相同 `$x+2$` 中的第二个，追加 7 后 Esc 取消。再次修改并切到 [Mermaid](md-flow.png)，将 Alpha 改为 Alpha7，Cmd+Enter 应用。连续撤销两次再重做两次，勾选任务项并保存。[重新打开](md-reopen.png)后只改第一处为 `$x+28$`，在编辑过程中直接保存。第二处为 `$x+27$`，注释和其他内容逐字节保持。

## 两个产品的原生剪贴板

每个产品用 Cmd+V 跑 6 组，保存为 DOCX 或 PPTX。[12 份输出的文字、样式、图片数与 SHA-256](clipboard.json) 均符合预期。前三组另用 Word、PowerPoint 各打开并保存 3 份，独立读回 6 份均通过。

| 输入 | 读回检查 |
| --- | --- |
| Word 默认多格式复制 | “JoyOffice 中文 Italic42”，开头为 22 磅粗体、颜色 CC1420，结尾为斜体 |
| 取同次 Word 复制的 public.rtf，另附纯文本，去掉 HTML | 中文与上述样式一致 |
| Word 单张图片 | 一张[内嵌图片](word-local-image-saved.png)，无附带文本 |
| AppKit 写入 HTML 和不同的纯文本 | Native HTML42，粗体、字号、颜色和斜体保留 |
| AppKit 写入 RTF 和不同的纯文本 | Native RTF42，同上 |
| Safari 本地页全选复制 | [JoyOffice 网页 Italic42](word-local-safari-saved.png)，保留不换行空格和上述样式 |

JoyWord 在 macOS 通过 NSPasteboard 读取同次复制的 HTML 和 RTF，检查变更计数及大小，识别 Word RTF 的尾部 NUL。RTF 文本需可按 UTF-8 读取，允许代码页转义。JoyDeck 过去用文档默认代码页解码 Word 指定的日文字体，把“中文”读成“拞暥”。修复后依次按字体显式代码页、字体字符集、文档代码页解析，分组结束恢复原设置。参照 [AppKit 类型](https://developer.apple.com/documentation/appkit/nspasteboard/pasteboardtype)和 [Microsoft RTF 规范](https://learn.microsoft.com/en-us/openspecs/sharepoint_protocols/ms-wordswcf/a9968e4b-4603-41a5-bfa6-280d4e4d0685)中的字体表。未覆盖完整 Office 对象及任意富文字内嵌资源。

## JoyDeck

### JD-305 格式刷、重置及大小写

在 0.6.1 打开单页 PPTX，标题占位符显式设置左边距为 2 英寸、宽 6 英寸，另有 6 个文本框和 2 × 2 表格。

- 双击格式刷，右击另一个文本框不应用格式。刷选[局部文字](jd-inline.png)和 B 单元格，Esc 退出，逐步撤销和重做检查范围。[保存重开](jd-reopen.png)并由 PowerPoint 再保存后，“two”和 B 为 25 磅粗体 C8141E，左右两段仍为 22 磅，右击对象仍为 21 磅，A、C、D 仍为 19 磅。再用[单次格式刷](jd-single.png)从 B 刷 C，点击 A 未扩散，撤销后 C 恢复。
- 重置标题到左侧 0.5 英寸、宽 9 英寸，验证撤销、重做和保存。大小写分别得到 `İ ı Kx Test` → `i̇ ı kx test`、`ΟΣ ΟΣΤ ΟΣ` → `ος οστ ος`、`éCLAIR DON'T` → `Éclair Don't`。组合重音保留。

### JD-307 原位粘贴及隐藏内容

本地 Debug 构建选中已有文本框，再选中 A 单元格内的文字，分别粘贴上述 Word RTF。核对撤销和重做，保存为 PPTX 和 [.joydeck](jd-rtf-cell.png)，新进程重开后再写出 PPTX。两处均读到正确的中文、字号、颜色、粗体及斜体，B、C、D 保持原值。

WPS 打开[格式刷与大小写样本](wps-format.png)和[原生重开后导出的 PPTX](wps-inline.png)，两者的局部粗体、颜色、表格和文字显示符合预期。此次 WPS 演示只检查打开及显示。

另用带有隐藏词的 RTF 和刻意含隐藏词的纯文本复验。纯隐藏 RTF 在画布和单元格内均未修改文稿。含可见文字和隐藏词的 RTF 在单元格文字编辑态只插入可见的 `Visible`、制表符和 `Other`，单步撤销恢复。单击选中单元格后再次粘贴同一内容，表格 TSV 路径[提示拒绝](jd-hidden-table.png)，文稿、修订号和撤销重做状态均未变。本次不覆盖任意 CSS 或未识别的隐藏语义。

[独立读回数据](readback.json)含格式刷和原位粘贴前后保存的副本、页眉页脚及 Markdown 摘要。PPTX 字符片段数组依次为文字、粗体、斜体、字号、RGB。空值表示未显式指定。

### JD-607 原生格式与保存冲突

- [历史富文字样本](../../../joydeck/evidence/R3-EXTERNAL-RICH/debug-reopen-sample.joydeck)在 CLI 和 macOS Debug 后台加载均成功。[另存后新进程重开](jd-debug-reopen.png)仍有两页、中文、emoji、链接文字和换行。当前解码器已有独立栈，旧栈溢出在此样本未复现。
- 另开临时副本，Cmd+M 增加一页，再从外部把磁盘副本替换为另一份有效文稿。Cmd+S 弹出[保存冲突](jd-conflict.png)，磁盘内容未被覆盖。取消后通过桌面控制另存，新进程读回三页和原富文字。
- 删除内层模型的图片部件，修复前仍可进入编辑并写出零字节图片。现在缺失或空的嵌入媒体、缺失的图表部件会阻止不完整的原生模型进入编辑器。独立 .deckcraft 仍可检查警告。内层误放公开格式的 .joydeck 会被拒绝。普通字体替代提示不触发该保护。
- [11 组 CLI 故障注入](native-files.json)逐个运行 inspect 和 edit。正常文稿及含未知可选字段和自定义部件的文稿可另存，未知字段和部件原字节保留。未来版本、未知必需能力、缺失媒体、空媒体、截断包、损坏 JSON、缺少模型、缺少来源以及内层格式错误均拒绝且无输出。11 份输入均未变。故障矩阵不涵盖所有压缩、图片预算或中途断电情况。

## Pages 与 Keynote 交叉显示

Pages 16.0 打开 JoyWord 的 DOCX。[第一页页脚和第二页页眉](pages-middle.png)以及[第二页页脚](pages-pg2.png)中的页码分别为 1、2。另一份 [RTF 粘贴结果](pages-rtf.png)的中文、红色粗体及斜体可见。

Keynote 16.0 打开[原始单页样本](keynote-original.png)、[格式刷输出](keynote-format.png)和[原位粘贴输出](keynote-inline.png)，核对局部文字、表格各格和中文。原始样本与原位粘贴输出均提示已移除不支持的媒体，指向未使用的 Picture with Caption 布局。当前页为 Title Only。三份文件的 `ppt/slideLayouts/slideLayout9.xml` 和对应关系部件逐字节相同，SHA-256 分别为 `4e9439878755a7faea188d684939b2fb7d26b7e09086e792789f9137ca353e15` 和 `7c1f290acd6ca3ce664fe95aaf0b129bbb3cbf2b75c8d09905a2821641981027`。保留原始版式，未删除源占位符以消除警告。

两款应用的脚本导出均遇到 AppleEvent 超时。Keynote 首个测试进程无响应，使用新进程复验。以上结论只覆盖实窗打开与显示，未验证这两款应用的 PDF 导出或另存往返。

## 构建与自动回归

| 命令 | 通过 | 失败 | 默认忽略 |
| --- | ---: | ---: | ---: |
| `cargo xtask check joyword` | 4,333 | 0 | 2 |
| `cargo xtask check joydeck --validation` | 1,198 | 0 | 0 |
| `cargo xtask check joysheet --validation` | 1,604 | 0 | 1 |
| `cargo test --workspace --locked --no-fail-fast` | 7,027 | 0 | 3 |

产品检查含重复的共享模块，按工作区行统计。另跑 JoyWord 的 `recovery_format::native_json_size_with_a_large_picture`，27 MiB 图片的恢复副本约 36.0 MiB，普通 JSON 约 36.1 MiB，均写出读回。JoySheet 的 `recalc_with_range_formulas_scales_linearly` 用 Release 单独通过。未找到本地授权的 `kaiu.ttf`，剩余楷体轮廓测试未执行。工作区 `cargo fmt --all -- --check`、`cargo clippy --workspace --lib --bins --locked -- -D warnings` 通过。JoyDeck 格式库单独构建显式使用工作区已有的 flate2 后端，未升级包版本。

实测应用二进制的 SHA-256 如下。开发构建使用 `cargo xtask build joyword` 和 `cargo xtask build joydeck --validation`，先后按发现的问题重建。应用文件散列与 JSON 内文档散列分开记录。

| 构建及主要用途 | SHA-256 |
| --- | --- |
| JoyWord 0.6.1，Markdown、公式对照 | `81aece2f18b6bb5c7d2d67b26e4f256bb57c1b7530840f3fa0d786ebe92726ab` |
| JoyWord Debug，公式实窗 | `04018d9ae8c34352b35c43efbf45512b5d2a35aadf30345b2e4f659ebfde66d9` |
| JoyWord Debug，Word 剪贴板、复现页眉误写 | `d2b96506209d87e51e866ed27caf994153e55956ae808eba1f7030c9192ed9b8` |
| JoyWord Debug，页眉修复、预览、Safari、图片及剪贴板复验 | `46559342a285e22e15132963dc05f2b120fe8f5cb3e45eeaa8933b4a9ffaeb0a` |
| JoyDeck 0.6.1，格式刷、重置和大小写 | `ee789d6c09d00b72b285bfffa6c09b10e0c9b72cc14bb899f6910f5d14fff769` |
| JoyDeck Debug，Word 剪贴板、历史样本重开 | `d945a63cffac4dbd2e319b0450698871b23dc392dc8890fde314730bc63f89e3` |
| JoyDeck Debug，保存冲突、Safari、原位粘贴及隐藏文字 | `9c31a68bc9c899254056b7f2d3c08f2a315095ee0867187cad5c5b743a1a4bf1` |
