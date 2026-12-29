# JoyDeck 当前状态

## 2026-12-29 图表布局与现代样式、自由路径和专项验收

[集成验证](../joyoffice/validation/20261229-joydeck-layout/README.md)覆盖 JD-308、503、508、701、704、804。新增三类图表共 23 个快速布局、4 种现代样式及 3 组配色。修复布局切换后原生程序回退到样式 2 的问题。46 份组合稿及 92 份原生另存稿通过。实窗绘制的自定义路径在 JoyDeck、PowerPoint、WPS 均到达预期终点。修复「编辑数据」鼠标移入时名称重复播报。中文 NVDA 网格导航和回焦、Windows 切换声输出电平、Linux x64 和 ARM64 媒体后端测试已通过。12 月 30 日补上 macOS 辅助程序嵌套路径的查找与回归。Windows 产品回归 1,270 项通过、0 失败、1 默认忽略。保留实体外放、其他平台真机、其余读屏器、复杂图表及曲线控点等未验范围。98 个父任务计数不变。

## 2026-12-29 Windows 媒体、图表样式与网格焦点

[集成验证](../joyoffice/validation/20261229-joydeck-media/README.md)覆盖 JD-308、503、508、701、704、804。新增本地音视频插入、独立切换声及 48 种经典图表样式。修复同一 WAV 兼作插入音频和切换声时 PowerPoint 无法打开的问题。两款原生应用交叉另存 20/20 通过。图表网格退出后回到「编辑数据」，Windows UIA 实窗 8 步通过。产品测试 1,250 通过、0 失败、1 默认忽略。实际读屏、声卡输出、现代样式与其他平台仍待验，98 个父任务状态合计不变。

## 2026-12-29 Windows 日常编辑与 Office 对照

[Windows 实窗与交叉验证](../joyoffice/validation/20261229-joydeck/README.md)覆盖 JD-305、503、508、701 及部分 JD-308、804。多栏制表参照 PowerPoint，WPS 的换行差异已记录。普通页脚可隐式继承并可逆隐藏。新增三种图表及小型数据网格，修复空占位提示盖住图表。动画窗格支持「作为整体」与「按段落」切换，三类路径的 12 种方向组合已由两款原生应用读回。产品回归 1,228 通过、0 失败、1 默认忽略。98 个父任务状态合计不变。

## 2026-12-28 macOS 富粘贴与原生文稿

[本机实测](../joyoffice/validation/20261228-macos/README.md)覆盖格式刷、重置、大小写、Word 与 Safari 剪贴板、隐藏文字保护及 PowerPoint 再保存。修复 Word RTF 字体代码页解码和原生文稿缺失图片后仍可编辑写出的问题。JD-607 的 Debug 富文字重开旧例、11 组 CLI 故障注入和保存冲突已复验，仍需覆盖资源预算及其他损坏组合。

## 2026-12-27 macOS 补验

[macOS arm64 实测](../joyoffice/validation/20261227-macos/README.md)覆盖发布包标签页、异常退出恢复、跨进程表格与图片剪贴板、六个深色上下文页、820 点宽窗口、R6/R7 和三种 PDF 版式。开发构建另验系统拼音备注。JD-806 已开始，固定场景下从桌面命令到 WindowServer 呈现的 p95 为 78.83 ms。尚缺显存、大文稿和多机数据。[命令清单](COMMANDS.csv)补记 13 个延期项，仍有 226 个待分类。

## 2026-12-27 UOS 25 文字、兼容性与导出续验

[本轮实测、脚本和截图](../joyoffice/validation/20261227-desktop/README.md) 基于 9adb320a。开始页接通制表位、字距、字偶距、高亮与分栏。已验重开、撤销重做、独立 XML 读回和 WPS 演示另存。超出栏宽的制表位仍有换行差异，页脚隐式继承与显示开关继续开放。

- JD-604 的四种 PDF 布局共 19 页，文字、字体、几何与链接通过独立检查。JD-707 已修复桌面控制切换文稿后仍可访问旧作业的问题，真实 MCP 断连、关闭、替换、迟到结果与失败回归连续三轮通过。两项转为已实现待验收，保留 JD-400、JD-706 前置范围。98 项中完成 41、进行中 51、已实现待验收 6。
- JD-607 拒绝资源缺失或以外来文档替换原生模型，增加 10 种包级故障用例，另验两代正式程序图表往返和逐个移除五个部件的拒绝行为。历史富文本在 UOS 的 512 KiB 调用线程重开通过，macOS Debug 同样例已在上节 macOS 补验中复核。
- JD-806 修正 X Present 校准和时钟偏差后，0.6.1 两轮媒体页各 20 次，p95 为 60.63 和 58.67 ms。原采样器的超时已复现并定位。产品检查 1,216 项通过，含格式与严格 Clippy。

## 2026-12-27 UOS 25 实机复核

[0.6.1 验证记录](../joyoffice/validation/20261227-061-uos/README.md) 已补跑 R1 至 R7，含先前缺 Pillow 和 python-pptx 的 R6/R7。X11 窗口通过搜狗中文备注、外部 HTML / RTF 粘贴和双文稿隔离保存重开。双标签和双窗口进程强制结束后，界面和 CLI 均已分别恢复两份备注。已将 [插入和录制](UI-PARITY.md) 11 个禁用入口逐项登记。JD-806 转为进行中，已有正式包 X Present 采样及两组 Vulkan 转场对照。物理输入、多屏、其他硬件和完整性能预算仍待验证。

## 2026-12-27 联合复核

0.6.1 已核对[定时换片、批注与旋转](evidence/R9-TIMING-REVIEW/README.md)和[富文字跨文稿粘贴](evidence/R9-CLIPBOARD-CANVAS/README.md)。[Windows 集成验证](../joyoffice/validation/20261226-061/README.md) 包括 PowerPoint、WPS 输出重开和独立进程真实剪贴板。JD-505、JD-603 改列进行中，当前 98 项为完成 41、进行中 51、已实现待验收 6、待开始 0。

## 2026-12-26 JD-305 / JD-500 开始页编辑复验

PR #171 合并前复审：词首大小写使用 Unicode 词边界并处理希腊语词尾小写；格式刷正确处理项目符号随文字变化和显式属性的互斥关系。覆盖跨 run、混合来源、撤销及两种文件格式的自动回归。[复审记录](evidence/R3-HOME-EDITING/README.md#合并前复审)

格式刷按左键命中的对象、单元格或拖选文字提交，右键选择不应用。连续模式在目标格式相同时仍保持，失败时保留错误。混合属性判断覆盖全部复制字段。大小写转换跟踪 UTF-8 光标和选区，拒绝超预算结果。整页重置只清除有可继承几何的未锁定形状占位符覆盖。Windows x64 Debug 已操作并独立读回 PPTX，详见[复验记录](evidence/R3-HOME-EDITING/README.md)。其他平台实窗及完整父任务仍开放。

标签页路径解析移回各产品已有的文件访问层，保留路径解析失败时按原路径比较的行为。文件系统门禁已通过，未扩大白名单。

## 2026-12-25 JD-305 格式刷、幻灯片重置与更改大小写（feat/joydeck-ui-parity-a）

- 「开始」剪贴板组的**格式刷**由禁用改为可用：单击复制所选文字/对象的有效字符与段落格式后点击目标应用一次；双击进入连续应用；Esc 或再次单击取消。应用走既有 `SetTexts` 事务，单次撤销；仅复制视觉属性（引擎 `formatting::paint_run/paint_para`），保留目标链接、语言与校对语义。混合源格式仅复制一致字段。
- 「开始」幻灯片组的**重置**由禁用改为可用：新引擎动作 `content.reset-slide-placeholders` 一次清除当前页全部已移动且未锁定占位符的几何覆盖，恢复版式继承；无覆盖时明确拒绝，不产生空撤销；文字、格式与非占位符对象不变。
- 引擎新增 `text::change_case`（句首/小写/大写/词首/反转五种预设），按 run 原地转换并保留各 run 格式，句界与词界从段首跟踪；非法 UTF-8 边界拒绝且不改原文。「开始」字体组的**更改大小写（Aa）**按钮已由禁用接线为弹出五预设菜单：选区为空时作用于整个文本对象，原位编辑中只改选中文段并走既有草稿/撤销路径。
- 自动验证：引擎 formatting 2 项、`r9_formatting` 17 项（含 change_case 正反例）、shell `editing` 24 项（含 slide_reset 撤销/重做/保存重开/二次拒绝）、UI 27 项（含中英目录奇偶校验）全部通过；`cargo xtask check joydeck` 全量通过（fmt、`--all-targets` 严格 Clippy、**1,164 通过 / 0 失败**，日志 `artifacts/ui-parity-a/check.log`）；`scripts/joydeck/check_sources.py` 通过（254 现行 / 39 退役，file-map 与 source-map 已登记本次适配）；`scripts/check_docs.py` 通过。
- Windows x64 实窗冒烟：Debug 构建启动正常，开始页「格式刷」「重置」以可用样式渲染（截图 `artifacts/ui-parity-a/home-ribbon.png`）。格式刷/重置的实窗交互、macOS/Linux 实机与完整 JD-305 范围仍开放。
- 已知既有问题（非本次引入）：`scripts/check_gates.py` 对 main `1b98ddfb` 引入的 `joydeck-ui-gpui/src/tabs.rs:116`、`joyword-ui-gpui/src/tabs.rs:170` 报 FS 白名单缺口。12 月 26 日已修复，见上方复验记录。

## 2026-12-24 GPUI Kit 1.1.0

适配异步开窗、共享文稿、演示者窗口和不可变绘图路径。Windows 实窗覆盖画布、放映、演示者窗口与关闭共享视图。详见[升级与回归](../joyoffice/GPUI-KIT-1.1.0-UPGRADE.md)。

## 2026-12-16 Ubuntu 24.04 x86_64 实窗复测（0.5.0 / 4b1867a2）

`verify_linux_desktop.py` 批次 `20261216-100905-36idyc3j` 通过。3 页 PPTX 完成图形移动缩放、撤销重做、编辑后与重开后 1100×740 `scrot` 窗口截图（目视确认 64 段曲线、缩略图与备注正常）、另存与新进程重开。`joydeck-cli inspect` 独立读回 3 页及 `(+5, +3, +17, +9)` pt 几何变换，原 `source.pptx` 未改动。无 `/dev/dri`，日志仅见预期的 DRI3 软件渲染回退提示。硬件 GPU、放映、物理键鼠、系统输入法、原生文件选择器及 JD-802、JD-906 状态不变。[验证记录](../joyoffice/validation/20261215-v050-ubuntu/README.md)

## 2026-12-15 Ubuntu 24.04 x86_64 本机验证（0.5.0 / b66b719b）

离线子集通过 857 项。Mesa llvmpipe 软件 Vulkan 与 CPU 对比两档共 1,850 帧，起止帧完全一致。诊断 CLI 完成 R1–R7 脚本，含强杀恢复、原件保护与独立读回。首窗失败时改为进入 Linux 事件循环后退出。诊断 CLI 另行验证共享曲线变换与保存。锁定构建及启动错误检查通过。桌面打开 3 页，控制接口验证图形变换、撤销和重做，随后查找 X11 可见窗口超时。截图、保存重开、硬件 GPU 和放映待验，JD-802、JD-906 状态不变。[验证记录](../joyoffice/validation/20261215-v050-ubuntu/README.md)

## 2026-12-15 UOS Desktop 25 x86_64 实机验证（0.5.0 / 24df66ea + 097f0669）

- **工程检查、门禁与 CLI**：提交 `097f0669` 消除 `camera.rs`、`light.rs`、`file_ui.rs` 中 4 处新增测试 `.unwrap()` 并更新 `licenses/deckcraft/file-map.json` 后，`scripts/check_gates.py`、`scripts/tests`（215 通过 / 3 跳过）与 `cargo xtask check joydeck --validation` 全部通过（源码 `254` 现行 / `39` 退役、依赖与文档检查、`fmt`、`--all-targets` 严格 Clippy、**1,154 通过 / 0 失败**）；`verify-r1.py`（28 项）、`verify-r2.py`（20 条命令与强杀恢复）及 `joydeck-cli media-inspect` 通过。因宿主缺少 `PIL` 与 `python-pptx`，跳过 `verify-r6-r7.py`。
- **Vulkan GPU 与实窗交互**：`AMD Radeon 890M Graphics (RADV GFX1150)` 下 `transition_pixels` 离屏 `64x36` 与 `193x109` 对比（各 925 帧，`maxDiff=1`、`pixelsOver1=0`）及 X11 放映实窗 `cube/l`、`orbit/u` 棱镜读回（3,864 采样 `outlyingSamples=0`）通过；搜狗中文选词与候选框显示、DDE 原生另存与过期结果拒绝、外部改写保存冲突副本默认补全 `.pptx`（`deck-conflict-copy.pptx`，5 页）、`updates.conf = manual` 持久化，以及 Release 打包与仓库外启动联网检查通过。[完整实机记录](../joyoffice/validation/20261215-v050-uos/README.md)

## 2026-12-14 默认保存为 PPTX

新建演示文稿首次保存、另存为和冲突后另存副本时，默认使用 PowerPoint 演示文稿（`.pptx`）。仍可指定 `.joydeck` 保留原生格式。直接保存已打开的文件时沿用原格式。

## 2026-12-12 母版、版式和对象动画编辑

- 在“视图”中可重命名当前母版和版式、设置背景、恢复版式或当前页的背景继承，并切换当前版式的母版图形。移动或缩放单个普通占位符后，可以把几何设置应用到版式或母版。应用到母版时，当前版式和本页对应的占位符恢复继承，其他页面的局部覆盖不变。重置本页只清除本页的几何覆盖。
- 在“动画”中选择单个未锁定的顶层对象，支持出现、淡入、飞入、百叶窗、陀螺旋、放大/缩小、淡出、飞出和消失。窗格可设置开始方式、持续时间和延迟，点击所选对象触发或解除触发，同一触发组内可移序、删除。预览从当前页放映。出现和消失为瞬时效果，只设置延迟。
- 沿用编辑会话的撤销、重做和保存校验。已有 PPTX 只对可由当前模型完整重建的时序树写回动画修改。遇到不支持的时序扩展会拒绝此次 PPTX 写回，可另存为 `.joydeck` 保留编辑。尚未覆盖任意母版对象编辑、段落动画和路径动画创作。
- Windows 开发构建和产品检查通过，含格式、严格 Clippy 和 1,128 项测试。[编辑回归](../../crates/joydeck-shell/tests/editing.rs)覆盖三页占位符继承、版式未知属性保留、PPTX 和原生格式时序重开、未知时序拒绝覆盖及触发放映。实窗检查了母版名称框、图形开关、拖动标题后应用到母版、添加淡入与旋转、调整顺序和撤销。未做第三方 Office 互操作及其他平台实机验收。

2026-11-27 UOS Desktop 25 Professional x86_64：源码 `d68bb22b` 的 Debug validation 桌面／CLI 构建、产品 fmt／严格 Clippy 和 **1,107 项测试**通过。Radeon 890M Vulkan／CPU 的 1,850 帧最大通道差 1、首尾一致；立方体、轨道、风吹和魔术升幕的真实窗口及 CPU 回退通过。搜狗中文输入、原生另存取消／过时结果拒绝／重开，以及限定 WMF／EMF 对照通过。R1–R7 共 124 次 CLI 与 41 次 MCP 交互通过；修正了脚本对 Linux FFmpeg 探测的过时预期。JD-802／803、完整阶段 4 平台条件及阶段 5 来源／许可继续开放。[本轮证据与范围](../joyoffice/validation/20261127-uos-native-refactor/README.md)

2026-11-24：工作区与内部精确版本约束统一为 0.3.0；拉齐三产品全六平台发布包格式（Windows EXE/ZIP、macOS DMG/ZIP、Linux DEB/TAR.GZ/ZIP），Linux x86_64/ARM64 切换至 Debian 10（glibc 2.28）基线与 xz 压缩 DEB 以兼容 UOS 20/25（含 ARM64）。[发布规则与平台扩展](../joyoffice/RELEASE-PLATFORMS.md)

2026-11-24 Windows 11 x64：放映 GPU 合成沿用 CPU 的像素覆盖规则，按图层顺序在计算着色器中合成，并保留每层 8 位舍入。Intel Arc 140T 的 Vulkan 与 DX12、NVIDIA RTX 5060 Laptop 的 Vulkan 均通过 64×36 和 193×109 的 925 帧矩阵。Intel Vulkan 另通过 321×181 矩阵。合计 6,475 帧最大通道差 1，起止帧逐字节相同，336 次缺失图层检查也在门槛内。Intel Vulkan 实屏确认立方体和轨道转场中间帧、终态和退出，绘制尺寸为 3200×1801。GPU 几何超预算或设备不可用时继续走 CPU 回退。本轮结果覆盖 Windows Debug 构建，Release 性能和其他平台的计算着色器后端仍待复测。

2026-11-23 UOS 25 x86_64：源码 `22036e02` 的产品检查 **1,041 通过、0 失败**，fmt、严格 Clippy 与 Debug validation 桌面／CLI 构建通过。Radeon 890M Vulkan 两尺寸 1,850 帧满足现有门槛（最大通道差 2、端点完全一致）；剩余 17 类／48 选项的 192 组两版 PPTX 往返通过，四种转场在真实窗口与 CPU 回退对照通过。默认搜狗中文模式的备注选词／取消／撤销／保存重开及文件页原生另存、取消重试和过时结果拒绝通过。本机 Ctrl+Shift+S 被外部全局热键截获，首测和修正单列。JD-802/803/804 与完整界面／旧功能验收保持开放。[本轮证据](../joyoffice/validation/20261123-uos-refactor/README.md)

2026-11-17 UOS Desktop 25 Professional x86_64：当前 R9 Debug 构建在 X11／DDE、125% 缩放下通过中文路径 PPTX 打开、复制页、系统键盘撤销重做、独立页数读回、深色重开及「文件 → 另存为」原生 DDE 保存。产品 check 988 项通过，fmt、all-targets 严格 Clippy 通过。备注中的搜狗／Fcitx5 拼音直通且无候选，系统 IME 未通过；JD-802／803 转为进行中，Wayland、ARM／其他信创架构和完整平台条件不关闭。[本轮证据与边界](../joyoffice/validation/20261117-uos-desktop/README.md)

2026-11-16：工作区与内部精确版本约束统一为 0.2.0；后续按正常 GitHub Release 发布，不再标记预览版。保留独立产品标签、六平台产物校验和已有验收边界；本次未创建发布标签或公开新包。[发布规则与平台扩展](../joyoffice/RELEASE-PLATFORMS.md)

2026-11-16：公共 GPUI Kit 0.9.1 / Pre 0.3.12 基线已接入，诊断和来源/版本门禁同步。产品 check 988 项通过，fmt、all-targets 严格 Clippy、GUI/CLI 构建和 X11 实际窗口 5 组通过，含撤销重做、独立 PPTX 读回及深色重开。联合 6 项 Word 基线失败另行保留；本轮不关闭 JD-905 的完整跨平台/CI 条件。[公共升级与验证](../joyoffice/GPUI-KIT-0.9.1-UPGRADE.md)。

2026-11-14：JD-807/808 增加 Windows x64/ARM64 Setup EXE，共用 JoyOffice NSIS 3.11 安装/卸载实现；v0.1.4 补充安装器使用原公开 ZIP 载荷，不移动产品标签。Windows x64 已实屏启动并核对当前用户登记/安全卸载，ARM64 按原生 runner 自动验证；完整签名、升级回滚和文件关联验收继续开放。[安装器验证](../joyoffice/validation/20261114-windows-installers/README.md)

2026-11-13：接入 Ribbon 当前标签（含文件）双击收起/展开；编辑模式上/下键复用上一页/下一页，放映窗口复用已有后退/前进动作，保留输入框和原位文字的方向键。完整产品检查 974 项、fmt/严格 Clippy 和普通构建通过；Windows 实屏已验证开始/文件标签收展、编辑与放映上下键翻页及备注输入框保护。[记录与边界](../joyoffice/validation/20261113-ribbon-navigation/README.md)

2026-11-13：修复放映固定 1 倍底图放大造成的模糊，按窗口实际像素和 DPI 请求画面，并补齐缩放/字体/导航的失效校验、后台任务合并、媒体静态底图缓存及常见矩形转场快速合成。Windows 实屏验证清晰度、全屏 DPI 切换、动画终态和演示者媒体暂停/定位/继续；982 项产品测试通过。保留现有动画、转场和媒体语义，物理 4K/多屏、其它平台和完整高帧率视频管线未验收。[实现与本机证据](evidence/R7-HIDPI/README.md)

2026-11-11：新增三产品共享界面主题，Deck 将原中性灰风格归为「素雅」，在「文件 → 选项」提供青岚、素雅、晴空、暖砂的亮暗八个预设。选择持久化，新窗口继承完整风格；主题不修改幻灯片内容。[主题说明](../joyoffice/THEMES.md) · [本机验证与边界](../joyoffice/validation/20261111-themes/README.md)

2026-11-09 Windows P1 续验 JD-305、JD-307、JD-602 与 JD-608。插入功能区新增清空全稿已有页脚文字，实屏验证确认、取消、单步撤销和重做。PPTX 保留写回保留形状树非可视组属性和扩展位置。Microsoft Word 的粗体、斜体和颜色经系统剪贴板粘贴，PowerPoint 直接打开另存的三页 PPTX。[本机验证](../joyoffice/validation/20261109-p1-followup/README.md)

2026-11-16 工作区版本为 v0.2.0，2026-11-24 已更新为 v0.3.0，当前为 v0.5.0。JoyDeck 桌面、CLI 和组件统一继承 JoyOffice 工作区版本，仍使用 `joydeck-v*` 标签独立打包。历史重构包 0.8.0 的换版边界见 [R9 交接](../joyoffice/JOYDECK-R9-HANDOFF.md)。

2026-11-09 推进 JD-305。「插入」页脚支持当前缺失页、全部缺失页和更新已有页脚三种事务。Windows 已通过重复拒绝、单页与批量补建、混合值更新、撤销和 PPTX 另存读回。页眉、隐式继承、显示开关及其他文字能力继续开放。[本机验收](../joyoffice/validation/20261109-v012/README.md#p1)

2026-11-08 按用户要求将 PPTX 文件读取上限从 300 MiB 进一步提高到 500 MiB，ZIP 预检同步为单部件 500 MiB、总解压 1 GiB；4096 成员、压缩比、路径和 XML 安全预算保留，旧 `.joydeck` 迁移和新原生格式仍限 64 MiB。自动回归使用 129 MiB 有效 PPTX 完成 `Document` 与编辑器无界面打开，并验证 500 MiB 以上文件在读取前拒绝；JoyDeck 完整产品检查 973 项通过、0 失败。上限提高会增加大文稿打开时的峰值内存，但仍受总解压和单部件预算约束。[读取预算](PLAN.md#文件与旧数据策略)

2026-11-08 按用户要求将 PPTX 文件读取上限从 64 MiB 提升至 300 MiB，PPTX ZIP 预检同步调整为单部件 300 MiB、总解压 600 MiB；4096 成员、压缩比、路径和 XML 安全预算保留，旧 `.joydeck` 迁移和新原生格式仍限 64 MiB。自动回归使用 129 MiB 有效 PPTX 完成 `Document` 与编辑器无界面打开，并验证 300 MiB 以上文件在读取前拒绝；JoyDeck 无界面产品检查 962 项通过、0 失败。[读取预算](PLAN.md#文件与旧数据策略)

2026-11-06 增加已有页脚只读状态查询，区分统一/混合/空文字并返回目标与页面覆盖数，避免使用文稿摘要掩盖导入页脚差异；复用命令的结构校验。未新增 UI 或占位符，新增页脚策略仍需明确。[接口、测试与产品选项](evidence/R3-FOOTER-PREFLIGHT/README.md)

2026-11-06 复核剩余五项许可来源，仍未获得可补入的精确正文。已修复发布矩阵门禁接受越界路径与符号链接的缺口，ZIP/TAR 成员在内容读取前校验，三产品合法矩阵及恶意输入回归通过。[来源限制与归档评估](evidence/R9-LICENSE-INTEGRITY/README.md#剩余来源复核与下一发布验证项)

2026-11-27 复验 Windows 独立打印对话框，修复打印驱动取消误报。核查 Windows 打包二进制、SPDX 491 项依赖与 Craft 来源记录，并用冻结版 `14cbb296` 完成文件互读和回退演练。macOS Metal、UOS Vulkan 待可用设备复测。阶段 5 的剩余来源路径及许可原件限制继续跟踪。[阶段 5 验收](../joyoffice/validation/20261127-craft-stage5-deck/README.md)

2026-11-27 已在 Windows 打印保存窗录入中文文件名并验证三页 PDF 实际写盘。PPTX 保留另存切换关系目标重定位，WMF／EMF 切换自研位图模块。继续使用 `14cbb296` 验收，补验 PowerPoint 16 的 3D 保留另存和回退，并更新三项依赖的来源记录。[阶段 5 本轮验收](../joyoffice/validation/20261127-craft-stage5-deck-followup/README.md)

2026-11-27 PPTX 通用 XML 与生成关系写出切换到独立实现。WMF／EMF 的向量记录、设备坐标、矩形裁剪与文字记录已切换并完成冻结渲染对照。阶段 5 剩余 PPTX 专用保留分支、EMF+ 及其他生产来源继续跟踪。[XML、关系与图元验证](../joyoffice/validation/20261127-craft-stage5-deck-xml-vector/README.md)

2026-11-27 图表保留编辑沿原图表和嵌入工作簿的绑定更新，共用原部件继续保留。占位符换版使用与导入相同的母版、版式关系映射。EMF+ 对象、设备状态、路径几何、凸裁剪和 Windows 码页通过冻结对照。阶段 5 剩余来源与平台实机验证继续跟踪。[保留编辑与 EMF+](../joyoffice/validation/20261127-craft-stage5-deck-preserve-emfplus/README.md)

2026-11-27 切换 PPTX 表格、媒体及包写出，并以 PowerPoint 16 回存验证表格格式、音视频关系及旧稿 WAV 恢复。EMF+ 基本画笔、区域解码、绘图记录与多基线字形已切换并完成冻结图元回归。复杂区域、物理字体索引及其他生产来源继续核查。[表格、媒体与 EMF+](../joyoffice/validation/20261127-craft-stage5-deck-table-media-emfplus/README.md)

2026-11-27 EMF+ 接入非凸及布尔区域裁剪、复杂笔刷描边和物理字体字形索引。冻结回归和 PowerPoint 16 回存验证通过。逐文件核查剩余生产来源，后续继续处理高级端帽和网纹、图元场景适配、其他运行路径及平台实机。[裁剪、描边与物理字形](../joyoffice/validation/20261127-craft-stage5-deck-complex-emfplus/README.md)

2026-11-27 EMF+ 自定义路径端帽、余下 47 种网纹和凸区文字轮廓裁剪通过定向验证。位图仿射及嵌套图元切换到自研场景投影，6 份 PPTX 保留另存与 PowerPoint 16 回存重开通过。图像属性、传统 GDI 合成和其余生产来源继续跟踪。[图元场景和回存证据](../joyoffice/validation/20261127-craft-stage5-deck-metafile-scene/README.md)

2026-11-27 EMF+ 图像属性、序列化效果和位图透明合成已接入绘制。传统 GDI 的带掩码位图、色键和 DIB 位运算使用当前目标像素完成合成。冻结回归及 PowerPoint 16 回存重开通过。空间滤镜的原生差异、传统 GDI 矢量 ROP2 和其余生产来源仍继续跟踪。[图像效果与合成](../joyoffice/validation/20261127-craft-stage5-deck-image-composite/README.md)

2026-11-27 已按原生 GDI+ 实测修正模糊轴向和最近邻采样。矢量 ROP2、WMF Bitmap16 和嵌套图元透明覆盖已接入，4 份 PPTX 保留另存及 PowerPoint 16 回存重开通过。旧式设备调色板、高半径滤镜、其余生产来源和平台实机继续跟踪。[矢量合成与原生模糊](../joyoffice/validation/20261127-craft-stage5-deck-vector-copy/README.md)

2026-11-27 复核 GDI+ 大半径模糊和预乘 Alpha，补齐 WMF 4／8 位 Bitmap16 及字符／物理字形的透明画笔与覆盖。冻结回归和 9 份 PPTX 保留另存及 PowerPoint 16 回存重开通过。原生旧调色板设备、滤镜长尾和其他生产来源继续跟踪。[滤镜、调色板与字形验证](../joyoffice/validation/20261127-craft-stage5-deck-filter-palette/README.md)

2026-11-27 以原生 GDI+ 复核模糊扩展和缩小采样，修正色调滤镜、红眼区域和锐化轴向，补齐物理字形的透明纹理。冻结回归及 7 份 PPTX 保留另存和 PowerPoint 16 回存通过。剩余双三次边缘、偏心红眼、生产来源及实机项目继续跟踪。[滤镜与纹理字形验证](../joyoffice/validation/20261127-craft-stage5-deck-effects-texture/README.md)

2026-12-02 自定义几何从 DeckCraft 导入模块切换到 JoyDeck DrawingML 编解码器，PPTX 输出与渲染共用原生路径解析。冻结样本的自由形状模型与页面像素一致，PowerPoint 16 的四份定向往返通过。[验收记录](../joyoffice/validation/20261202-craft-stage5-deck-custom-geometry/README.md)

2026-11-06 推进 JD-807/808。SBOM 生成现在核对补充许可来源清单的文件哈希及复制结果，拒绝被改动、缺失、越界或未登记文件。后续已按精确提交补入 6 项上游正文：Linux 559 包剩 3 项缺口，Windows 452 包剩 2 项，严格许可门禁均拒绝；macOS 跨目标 SBOM 的 host 构建依赖身份缺失已修复，Linux 主机盘点 463 包剩 5 项正文缺口。未作合规结论。[核查与回归](evidence/R9-LICENSE-INTEGRITY/README.md)

2026-11-06 本地整合五个 R3 切片：剪贴板隐藏内容、字符输入优先、清除格式保留语义、页脚摘要与批量已有页脚命令。首轮组合核心 203 项、Linux 适配器 5 项及按键分流 3 项通过；随后合入最新 main `aac15f2f`，三产品定向回归 852 项通过，严格 Clippy 与工程门禁通过。新增缺失页脚与完整 UI 仍开放，尚未进行本批真实桌面验收；未发布 PR。[整合证据与接入边界](evidence/R3-LOCAL-INTEGRATION/README.md)

2026-11-06 推进 JD-307 的 RTF 隐藏文字兼容性。修复外部 RTF 的 `\v` 内容在粘贴解析后变成可见文字：组内继承和恢复、`\v0`、`\plain`、Unicode 及隐藏换行均有回归。纯隐藏 RTF 已增加终止粘贴的回退边界，保留选区且不创建空对象。表格入口对所选 HTML／RTF 中的显式隐藏内容拒绝 TSV 回退，避免混合隐藏文字重新出现。Linux 无桌面自动验证通过，当前修复的系统剪贴板与真实桌面复验仍待完成；JD-307 保持进行中。[范围与证据](evidence/R3-EXTERNAL-RICH/README.md#rtf-隐藏文字自动回归)

2026-11-06 推进 JD-308。原始按键回调尊重平台字符输入优先标记，并放行 Ctrl/Command+Alt 组合，避免字符输入误触发画布粘贴、剪切或格式命令。按键分流自动测试与 Linux 桌面严格 Clippy 通过；真实键盘和焦点切换仍待验收。[证据与范围](evidence/R3-KEYBOARD-PRIORITY/README.md)

2026-11-06 推进 JD-305。「清除字符格式」改为保留点击链接、悬停动作及语言／校对设置，避免外观操作删除文本行为；沿用原格式事务。回归覆盖撤销重做、原生与 PPTX 保留保存读回，真实桌面操作仍待验收。[范围与证据](evidence/R3-CLEAR-CHARACTER-FORMAT/README.md)

2026-11-06 推进 JD-305 页脚基础。PPTX 导入补全页眉状态和自动日期格式摘要；两页不同页脚、固定／动态日期混合及只改一页后的保留写回有自动回归，完整文稿页脚 UI 与真实桌面仍待完成。[模型评估与证据](evidence/R3-FOOTER-IMPORT/README.md)

2026-11-06 推进 JD-305。引擎新增批量更新所有页面已有普通页脚文字的命令，保留各页位置／样式和无页脚页面，复杂或锁定页脚整次拒绝。自动回归覆盖单步撤销重做及原生／PPTX 保留保存；新增占位符和完整桌面界面仍开放。[命令范围与证据](evidence/R3-EXISTING-FOOTER-COMMAND/README.md)


2026-11-06 推进 P2。JD-605 修正 GIF 帧延时并提前拒绝图片输出重复页。JD-707 增加页／帧进度和结束任务释放。R4／R5 的复杂文稿、检查点恢复和 CPU 对照，以及 R6／R7 的文件输出和 MCP 实际进程均复验通过。实际呈现、物理设备及完整发布矩阵继续开放。[P2 验证](../joyoffice/validation/20261106-p2/README.md)

2026-11-06 推进 JD-305、JD-602、JD-307 和 JD-905。Windows 实屏在现有文本框插入固定日期和页内链接显示文字，一次撤销仅移除链接。发现并修复正文与链接同时变化时的 PPTX 保留写回拒绝。相同语料的另存重开回归确认日期为普通文字、链接解析到目标页、源文件字节保持。Linux 富剪贴板辅助程序已按文件登记进程门禁，7 个测试断言登记基线。完整日常编辑、旧格式及自动化矩阵和 Wayland 实屏仍开放。[工程门禁](../joyoffice/JOYDECK-R9-GATE-AUDIT.md)

2026-11-05 推进 JD-307。macOS Release 通过系统剪贴板读取外部 HTML／RTF，保留常用字符格式、安全网页链接和段落。原位粘贴与画布新建文本框均单步撤销，另存和独立读回复验通过。JoyDeck 产品检查 924 项通过。[外部富文本证据](evidence/R3-EXTERNAL-RICH/README.md)

2026-11-05 推进 JD-307。修复富文字和对象跨文稿粘贴时的页内链接误绑定。同文稿的两个窗口实测保留页内动作，跨文稿在保留样式和网页链接的同时移除源文稿引用。旧对象剪贴板与单步撤销／重做已复验，JoyDeck 产品检查 921 项通过。[链接范围证据](evidence/R3-CLIPBOARD-LINKS/README.md)

2026-11-05 推进 JD-307。macOS Release 实测系统纯文本、内部富文字、外部 PNG、跨文稿图片和表格，以及单次粘贴的撤销。修复 PPTX 保留保存时重复写入相同图片部件，公开格式独立读回证实两张图复用原部件。跨文稿页内链接误绑定已复现并继续跟踪。JoyDeck 产品检查 920 项通过。[剪贴板证据](evidence/R3-CLIPBOARD/README.md)

2026-11-05 完成 JD-306。macOS Release 实测插入表格、行列增删、合并与拆分、矩形选区、样式和底色。系统拼音单次提交，Tab 跳过覆盖格，Shift+Tab 返回合并锚格。另存两种格式后从独立桌面进程重开，包内 CLI 与公开 PPTX 独立读取一致。[表格验收](evidence/R3-TABLE-QUALIFICATION/README.md)

2026-11-05 推进 JD-305。「插入」支持在文本框内新增动态幻灯片编号和日期／时间字段。macOS Release 实测字段整体移动、删除与撤销、两种格式另存，以及重排后页码更新。PPTX 保留保存维持已有字段原始 XML 与 ID。JoyDeck 产品检查 919 项通过，JD-305 继续开放。[动态字段证据](evidence/R3-TEXT-FIELDS/README.md)

2026-11-05 推进 JD-305。文字选区可新增、编辑和移除网页、邮件与页内链接。PPTX 保留保存维持原有字符样式、其他链接和未知扩展。macOS Release 实测放映点击从第 1 页直接跳至第 3 页，页序改变后的目标也有自动回归。JD-305 继续开放。[文字链接证据](evidence/R3-TEXT-LINKS/README.md)

2026-11-05 推进 JD-305。「形状格式」新增文字方向、分栏、垂直对齐、边距、换行和溢出缩小。macOS Release 已复验实屏操作、单步撤销和两种格式保存。PPTX 保留保存只更新布局属性，保留段落、链接关系和未知扩展。命令矩阵登记已验证的范围，JD-305 继续开放。[文字布局证据](evidence/R3-TEXT-LAYOUT/README.md)

2026-11-05 完成 JD-304。修复点击缩略图时原生拼音草稿被写入原页的问题。macOS Release 实测系统拼音与 ABC 重音组合的提交、取消、切页、失焦、撤销和重做。组合中强制终止后，包内 CLI 只恢复已提交的修订。JoyDeck 产品检查 915 项通过。[组合生命周期证据](evidence/R3-IME-LIFECYCLE/README.md)

2026-11-05 完成 JD-303。macOS Release 实测非 BMP、组合字素、emoji ZWJ 删除替换及两处系统拼音候选。组合期间的忙态查询保留草稿，每次选词只提交一次，保存后独立读回。JoyDeck 产品检查 914 项通过。[原生输入证据](evidence/R3-NATIVE-UNICODE/README.md)

2026-11-05 完成 JD-302。macOS Release 实测旋转与竖排选区、指针命中、方向键、插入点滚动和 PPTX 另存读回。产品检查 911 项通过，1×/2× 坐标回归通过，2× 实屏另行复验。[原位编辑证据](evidence/R3-TRANSFORMED-TEXT/README.md)

2026-11-05 完成 JD-301。macOS Release 实测同名字体热替换、画布与缩略图刷新、原位选区及 TTC 搜索。包内 CLI 报告选中的 face、冲突和实际替代。JoyDeck 909 项、三产品联合 5,802 项通过。[字体环境证据](evidence/R3-FONT-ENVIRONMENT/README.md)

2026-11-05 完成 JD-300。修复 PDF 搜索层的动态字段、链接与组合缩放坐标。macOS 实测混排编辑和保存回读，Poppler 验证 14 个组合与普通文本搜索词的边界一致。906 项产品测试通过。[排版证据](evidence/R3-SHARED-LAYOUT/README.md)

2026-11-05 完成 JD-202，R0–R2 共 28 项全部完成。整合分支的 macOS ARM64 Release 包在 2× HiDPI 虚拟显示器上通过真实窗口手势复验，另在 1× 桌面通过 R1 查看和 R2 保存重开与恢复。JoyDeck 产品检查 904 项、包内 CLI R1／R2 共 48 项通过，329 条静态命令 ID 已复核。[当次验收](evidence/R2-POINTER/README.md#hidpi-2x-复验)

2026-11-05 完成 JD-209。整合保存发布修复后的 macOS ARM64 Release 包，从实际新建、插入、拖动、另存和重开，验证到重开后的撤销、重做和强制终止恢复。桌面与包内 CLI 独立读回一致，原件散列保持，产品检查 904 项通过。[编辑器包验收](evidence/R2-EDITOR-PACKAGE/README.md)

2026-11-05 完成 JD-208。常用撤销、页与对象编辑、层级操作使用同一引擎预检。实测原生菜单与 Ribbon 的禁用状态、无选择 Delete 提示、快捷键和独立 CLI 对照。产品检查 903 项通过。[命令状态证据](evidence/R2-COMMAND-STATE/README.md)

2026-11-05 完成 JD-203。macOS Release 实测新建文稿和页面、插入形状、层级、副本、删除和撤销。JD-202 已修正旋转命中、手柄锚点和窗口级指针捕获，1× 实屏确认 Esc 与失焦取消不写入编辑历史，拖到窗口外释放只提交一次。2× HiDPI 复验见上。JoyDeck 产品检查 902 项通过。[手势与基础编辑证据](evidence/R2-POINTER/README.md)

2026-11-05 完成 JD-201。「视图」新增「新建文稿视图」，同一规范化路径在多个窗口共享编辑、撤销、保存和恢复，各窗口保持独立的页选与缩放。三窗口实测及过期读取拒绝通过，JoyDeck 产品检查 900 项通过。[共享文稿证据](evidence/R2-SHARED-DOCUMENT/README.md)

2026-11-05 完成 JD-107、JD-108、JD-200。CLI、control、MCP 注册表与 329 条上游静态 ID 已对照。移位后的 macOS Release 包通过打开、翻页、缩放、取消、坏文件和 CLI 读回。引擎与文件服务的隔离及 R2 的 20 次 CLI 调用已复验。逐命令功能覆盖继续跟踪 JD-509。[证据](evidence/R1-VIEWER-AUDIT/README.md)

2026-11-05 完成 JD-104 和 JD-106。macOS Release 实测打开中取消、新请求取代慢请求、坏文件后保留未保存文稿及撤销。当前文稿 ID、修订和恢复快照保持一致。包内 CLI 语义、PNG 和命令查询通过，CLI 依赖隔离通过。[R1 复验](evidence/R1-OPEN-REVISION/README.md)

2026-11-05 完成 R0 验收复核。JD-007 的隔离宿主演练与 Windows/macOS/Linux CI 编译门禁已有证据，JD-008 的原 R0 Windows 开发包启动、导航/面板/主题及产物指纹已对照，任务状态更新为完成。[R0 复核](evidence/R0/README.md#任务验收复核)

2026-11-05 完成 JD-206。同进程保存只允许一份冲突结果发布，macOS 实测替换失败、外部改动、取消关闭和另存读回。三产品本机联合回归 5,791 项通过，开发包均已验证；JD-905 的合并 CI 继续跟踪。[保存复验](evidence/R2-SAVE-PUBLICATION/README.md) · [联合回归](evidence/R9-WORKSPACE/README.md)

2026-11-05 R9 文件与旧控制复验。macOS 原生另存扩展名已修复，四种名称在移位 Release 包中成功落盘并独立读回。旧批次按更新后的页序执行，迁移表格字符串 ID 已接通，比较支持对相同稳定页 ID 集合重排后的对象接受。系统文件打开、坏文件恢复和未保存保护已在当次包复验。各父任务按剩余验收条件保留。[验证记录](evidence/R9-FILE-COMPAT/README.md)

2026-11-05 macOS ARM64 原生打开和另存为面板的取消及确认已实测。选择另一份 PPTX 后窗口切换，另存的 PPTX 独立读回三页。扩展名问题首次在本次补验发现。[桌面证据](../joyoffice/validation/20261105-macos-desktop/README.md#原生文件对话框)

2026-11-05 macOS ARM64 静态 MP4 已接通。移位 Release 包的 CLI 通过导出、逐帧读回和拒绝覆盖检查。嵌入媒体探测与播放仍使用 Windows 适配器，JD-705 的其他平台范围继续开放。[本机证据](../joyoffice/validation/20261105-macos-video/README.md)

2026-11-05 开发包许可复核。按包内 SPDX 索引统计，macOS ARM64 的 13 个实际缺口已补齐 8 个依赖版本，严格检查仍报告 5 个。JD-807/808 继续开放。[复核与包指纹](../joyoffice/validation/20261105-macos-video/README.md#开发包许可复核)

2026-11-05 macOS 补验。JD-801 完成。PPTX 系统文件冷启动和运行中打开、重复打开、坏文件拒绝及未保存保护已用 Release 包验证。新增原生文件与编辑菜单，实际点击撤销与重做通过。其余 R9 功能和发行任务见交接。[本机证据](../joyoffice/validation/20261105-macos-open/README.md)

2026-11-04 macOS ARM64。JD-801 转为进行中。普通 Metal Release 包已在仓库外移位启动，桌面 stdio 通过复制幻灯片、撤销／重做、保存和重启重开，独立 PPTX 读回 4 页。开发 `runtime_shaders` 构建单独启动并通过相同检查。包内 CLI 通过 R1–R5 和适用的 R6–R7/MCP 检查。解锁后实屏验证鼠标选择并复制第 2 页、键盘撤销／重做／保存、正常关窗和重启重开。MP4 导出与媒体探测仍依赖 Windows 适配器，系统文件事件未切换文稿，菜单与其他平台交互继续验收。包清单列出的 49 条许可正文缺口留在 JD-807/808，JD-905–907 仍开放。[本机报告](../joyoffice/validation/20261104-macos/README.md)

2026-11-03 R9：按用户明确要求，将 0.8.0 DeckCraft/GPUI 重构整合到 JoyOffice，替换 apps/joydeck、apps/joydeck-cli 与相关产品 crate。今后仅在 JoyOffice 内继续开发，原 joydeck-new 目录退出开发。当前整合、回归、备份和剩余任务见 [R9 交接](../joyoffice/JOYDECK-R9-HANDOFF.md) 与 [R9 验证](evidence/R9/README.md)。

2026-11-03 R9-UI2：PR #121 已合入 `6689c6e`；PR #119 经 20 项 CI 全绿后按用户授权合入 `8002f27`，仅保留 QEMU 子进程 runner 增量。当前分支 `codex/joydeck-r9-ui-compat`，非草稿 [PR #122](https://github.com/willmove/joyoffice/pull/122) 已提交，CI 见 PR 实时状态，已同步该 main。混合格式、段落／表格控件、整体变换／页面组织、最近／模板／多窗口、旧审阅／媒体语义、比较接受和显式桌面控制已新增实现与自动回归；最终 Deck 894、Word 1,318 项通过，联合 3,596 通过／0 失败／1 忽略。Word emoji 最终包 GUI／独立 PDF 回读已通过；Deck 格式／表格／审阅等 GUI 已独立读回；额外发现的模板／UIA 关闭竞态／主题同步已修复；最终包格式保存、审阅／最近重开、跨窗口主题和关闭补验通过，UOS 输入法按用户最新安排留待之后进入该环境验证。完整旧 16 领域、UI 一致与 JD-906 继续开放，详见 [本轮范围与证据](evidence/R9-UI2/README.md)。下段保留 R9-UI1 历史基线。

[PR #120](https://github.com/willmove/joyoffice/pull/120) 已在 21 项检查通过后按用户授权合入 main（3691d4d）。当前切片分支 codex/joydeck-r9-formatting-compat，最新本机 Deck 875 通过、联合 3,575 通过/0 失败/1 忽略；最终解压包的字号快捷键、PPTX 保存/独立读回/重启重开已通过。字体/字号/颜色直接控件与旧方法恢复见 [R9-UI1 验证](evidence/R9-UI1/README.md)。备份/恢复及旧软件可运行包已验证；R9 整合基线本机联合测试 3,573 通过、0 失败、1 忽略，Deck check 873 通过。已交付新的 R9 Windows Release 开发包，实际验证仓库外读取、编辑、Undo/Redo、另存/重启重开和放映，R1–R7 CLI 重跑通过。JD-900–904 完成，JD-905/907 已实现待验收；JD-908 的工程替换 PR/CI/合入已完成；JD-906 旧功能完整无回退继续开放，JD-907 完整功能依赖不提前关闭。UI 与 DeckCraft/PowerPoint 完整一致目标继续保留，下一步优先该产品差距。


## R8 替换前历史切片

2026-11-03：JoyDeck 0.8.0，R8 Windows 编辑器界面与稳定性切片。主参照为实际安装的 DeckCraft，PowerPoint 辅助核对中文交互。真实产品截图发现旧 UI 长期暴露工程路径/诊断入口，本轮重做日常工作区，新增原生文件流程、分组 Ribbon、基础格式、选择手柄、备注、浏览视图、基础对象与图片剪贴板。

Rust 1.98.1、GPUI Kit 0.8.1/pre 0.3.10、官方 Krilla 0.8.2 与 JoyOffice 对齐。源 JoyOffice/DeckCraft 未改动，旧开发包保留。引擎/CLI 不依赖 GUI；所有文稿修改仍走同一事务、撤销、恢复和保存路径。

当次证据见 [R8 验证](evidence/R8/README.md)，参照基线、已实现和完整一致前的差距见 [界面与功能对照](UI-PARITY.md)。R4–R8 整阶段、完整命令矩阵和 macOS/Linux/ARM/信创真机资格未完成。已有 R6/R7 的完整旧媒体/审阅迁移、全部动画编辑、多屏/设备、完整 OOXML/PDF/打印保真等缺项继续保留，不因外观重做而抹去。

旧 JoyDeck M0–M14 状态保留在 [替换前状态](STATUS-pre-r9.md)，不能作为当前实现的通过证据。
