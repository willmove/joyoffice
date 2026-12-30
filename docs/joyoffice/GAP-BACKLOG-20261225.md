# JoyOffice 缺口可执行待办清单（2026-12-25）

初版基线为 2026-12-25 的 `004c4227`。本轮对照 `35df4f3a`、产品账本、源码和 [0.6.1 实测记录](validation/20261226-061/README.md) 复核。已完成的子项从待办中移出，未验收范围保留。

## 使用说明

- **ID 规则**：`JW-*`、`JD-*`、`M*`、`W*`、`S-CALC`、`W-LAYOUT` 为既有账本/路线图编号；`SUITE-*` 为本清单新建的跨产品跟踪号，认领任务时请并入对应产品账本或协调记录。
- **状态口径**：区分「实现 / 自动验证 / 真机人工验收」。有当次证据才勾选；缺环境写明未验证。CI/QEMU 不替代真机验收；信创真机留待有条件补验，不阻塞开发（[AGENTS.md](../../AGENTS.md)）。
- **通用验收**：Rust 改动跑相关 crate 测试、fmt、严格 Clippy；共享库改动跑三产品检查与联合回归；文档改动跑 `python3 scripts/check_docs.py`。分支 `feat/`/`fix/` 前缀，提交信息英文，不自行合并 PR。
- **账本快照**（各自日期，非本清单日期）：
  - JoyWord R8：除 JW-802（已验证）、JW-811（已更新）外 9 项部分验证，**JW-810 待完成、JW-899 开放**。[r8/STATUS](../joyword/r8/STATUS.md)
  - JoySheet：M0–M8 阶段验收未全部关闭；366 条引擎命令已注册，命令可执行 ≠ 桌面交互迁移完成。[STATUS](../joysheet/STATUS.md) · [MIGRATION](../joysheet/MIGRATION.md)
  - JoyDeck 的 [98 项任务](../joydeck/TASKS.md) 中，41 项完成、51 项进行中、6 项已实现待验收。JD-604、JD-707 已完成本地专项，保留前置范围；JD-806 已开始 macOS 发布包与 UOS 25 实机性能测量。
- 2026-12-28 macOS 全工作区验证为 7,027 通过、0 失败、3 忽略。其中两项已补跑通过。参见[本机验证记录](validation/20261228-macos/README.md)。
- 2026-12-27 Windows x64 全工作区验证为 6,986 通过、0 失败、4 忽略。参见[集成验证记录](validation/20261226-061/README.md)。

## 2026-12-27 UOS 25 续验

[复跑记录、窗口截图和结构化结果](validation/20261227-desktop/README.md) 已补齐 JD-604 独立 PDF 核验及 JD-707 关闭、断连与迟到结果两行。首轮复核（含 macOS 补验）后剩余 43 行，本轮关闭 JD-604、JD-707 后剩余 **41 行**，其中 Deck 界面和功能 17 行、Sheet 3 行、Word 9 行、分发 4 行、平台和性能 7 行、其他 1 行。Deck 的统一场景和完整旧协议仍按产品前置任务跟踪。以下复选框以本清单明确的验收范围为准。

- 已解决 X Present 漏采与 Deck 校准超时。相同的两版程序完成 12 组共 240 个样本，物理输入和跨平台性能资格仍开放。
- JD-305 增加制表位、字距、字偶距、高亮及分栏入口。JD-607 修复原生项目缺资源仍可编辑的问题。两行均保留未覆盖项。
- JoySheet 每种日期系统 774 个数值边界用例从 207 个差异降至零。WPS 表格保存后重新导入并重算也通过。原生 Excel 复核另列。
- 三产品工作区最终 7,044 通过、0 失败、3 项默认忽略，其中两项单独通过。剩余一项缺本机授权的 kaiu.ttf。

## 2026-12-27 UOS 25 首轮复核

[本次实机证据与未覆盖项](validation/20261227-061-uos/README.md) 以 `bc91466b` 为基线。UOS 25 x86_64 工作区回归 7,031 通过、0 失败、3 默认忽略，其中 2 项已单独复跑通过。本轮关闭 JW-807 Linux 原生复跑、Deck UOS 脚本补跑和 Linux X11 外部剪贴板；Markdown 回写、SUITE-04、SUITE-06 与 macOS 补验同期关闭；JD-508 / JD-504 的插入入口已归类延期，实现仍按未勾选行跟踪。合并 macOS 补验后全表 59 行，已完成 16 行，尚余 **43 行**。以下按可独立复查的清单行计数，一行可能涉及多个产品任务。勾选入口归类、脚本复跑或分发核对时，产品的完整功能和跨平台验收仍按各自账本跟踪。

## 0.6.1 复核结果

2026-12-26 至 12-27 更新。各项用例与尚未覆盖的边界见[跨产品实测](validation/20261226-061/README.md)。下列勾选仅覆盖具体验收用例，不关闭原有父任务。

- [x] **T01、T04** 七类插入修订、目录和链接目标。Word 与 WPS 各七份另存文档可回到 JoyWord 拒绝，完整新增公式可接受。
- [x] **T02、T03** 折旧与利息按 Excel 双日期系统样本回归。WPS 有 490 处不同计算结果，保留兼容性说明。
- [x] **T05** XLSX 三项元数据保留及主动保存更新，含失败回滚。
- [x] **T06、T07** 放映跨页计时、批注锚点、重复批注、图形框旋转保护。
- [x] **中文办公与格式兼容样本** 中文字距与分页、显式地区格式、三产品原生双向读回和 Windows 多文档剪贴板。余下差异分列各产品。

## 2026-12-27 macOS 补验

[实测记录与复跑入口](validation/20261227-macos/README.md)区分正式包、开发构建、系统输入、自动化和仍需人工或其他硬件验证的范围。

- [x] **Sheet macOS C6 公式粘贴** Windows 和 UOS X11 实窗 C6 从 40 重算至 14 并通过重开；macOS 已复现、修复并复测，公式和值在粘贴、重算和重开时均正确。修复尚未发布。
- [x] **S-CALC · Excel 实时重算复核** 本机 Excel 16.118.1 对 4 族 8 个导出文件执行完整重算，[524/604 相符](validation/20261227-macos/real-excel.json)。历史 16.115 未复装。
- [x] **S-CALC · Excel 重算差异** 2026-12-28 修复原有 80 格差异。原样本、公式及数值容差不变，Excel 16.118.1 完整重算、JoySheet 回读各 [604/604 相符](../joysheet/validation/20261228-excel-mac.md)。另测中文地区边界 578 格。
- [x] **Markdown 回写可靠性清单** [指南](../joyword/guide/text-exchange.md)列出格式、结构、旧草稿和源文件变化时的处理方式。字体、字号、颜色、下划线、段落居中五类格式已补覆盖保护与撤销回归，UOS 实窗已验公式及 Mermaid 回写；交互脚本、完整主题、自定义 TeX 宏明确不支持。
- [x] **SUITE-04 更新命名** [指引](RELEASE-PLATFORMS.md)已明确 0.5.0 需手动升级一次，中英文下载表与一次手动升级指引已同步。macOS 0.6.0 实窗识别 0.6.1 的新命名；UOS 用 0.6.0 的更新器读取三份正式 0.6.1 发布索引，36 个产品、渠道、架构组合均选中正确包并通过校验文件检查。在线安装仍属于 SUITE-02，安装权限与签名另验。
- [x] **SUITE-06 v0.6.0 产物核对** macOS [48 个包及配套校验文件](validation/20261227-macos/release-review.json)通过，18 组安装与便携产物的对应 GUI/CLI 一致，以应用包内程序为准，额外独立副本的摘要差异已单列。UOS 复核两代发布共 96 个包和 96 份校验文件全部通过，36 组安装包与便携包的 GUI 和 CLI 逐一一致。跨架构安装仍归 SUITE-02。
- [x] **SUITE-07 macOS 标签页与多窗口** 0.6.1 三产品开关、独立窗口、新建、切换、分别保存、取消关闭、重开和两个未保存标签页异常退出后的六份副本均已实测。其他平台与复杂工作流继续跟踪。

## A · 最高优先：JoyDeck UI 与日常编辑对齐

2026-12-29 [Windows 实窗与 PowerPoint、WPS 交叉验证](validation/20261229-joydeck/README.md)已通过多栏制表、普通页脚、图表插入与编辑、逐段动画及预设路径样例。同日[第二轮实测](validation/20261229-joydeck-media/README.md)补齐本地音视频、切换声、经典图表样式和网格回焦子项。[第三轮实测](validation/20261229-joydeck-layout/README.md)核验快速布局与现代样式组合、自由路径放映、NVDA 及媒体输出。以下按父任务保留未覆盖项，历史 0.6.1 发布包没有这些新增功能。

依据 [R9 交接「后续任务及建议顺序」第 1 条](JOYDECK-R9-HANDOFF.md)：DeckCraft/PowerPoint 完整一致目标未达成。主参照本机 DeckCraft，PowerPoint 辅助核对中文流程；每个切片构建并实际操作窗口。差项逐页见 [UI-PARITY](../joydeck/UI-PARITY.md)。

- [ ] **JD-305** [格式刷、占位符几何重置、大小写](../joydeck/evidence/R3-HOME-EDITING/README.md) 在 #171 已有 Windows 实窗和保存重开证据。[macOS 补验](validation/20261228-macos/README.md)覆盖局部格式刷、表格、重置、Unicode 大小写和 PowerPoint 再保存。[UOS 25](validation/20261227-desktop/README.md) 已验四类制表位、Tab 输入、字符间距、字偶距阈值、高亮和分栏及 WPS 演示另存。[多栏换行](../joydeck/evidence/R3-COLUMN-TABS/README.md)按 PowerPoint 对齐，48 个框通过，WPS 仍有 18 处差异。[普通页脚](../joydeck/evidence/R3-FOOTER-VISIBILITY/README.md)已支持隐式继承、单页及全稿显隐。余下竖排与复杂双向文字、日期和页码开关、复杂模板及跨平台复验。出处：[UI-PARITY 开始行](../joydeck/UI-PARITY.md)、[TASKS R3](../joydeck/TASKS.md)。
- [ ] **JD-508 / JD-504** [图表新建](../joydeck/evidence/R5-INSERT-CHART/README.md)已接通柱形、折线、饼图，Windows 已验插入、编辑、保存重开。[本地媒体](../joydeck/evidence/R5-INSERT-MEDIA/README.md)已支持 WAV、MP3、M4A 和 MP4。JD-704 已测 WAV、MP4 在 PowerPoint 与 WPS 的放映进度，已增加[真实后端回归](../joydeck/evidence/R8-NVDA-MEDIA/README.md)，Windows 已测切换声静音与恢复时的端点电平。剪辑、多轨、实体外放与其他平台真机仍待验。SmartArt、公式和屏幕截图仍禁用。继续实现插入页禁用项，每项按 [COMMANDS.csv](../joydeck/COMMANDS.csv) 登记「UI / 仅无界面 / 不适用」，不允许「按钮可点但空成功」。出处：[UI-PARITY 插入行](../joydeck/UI-PARITY.md)、[TASKS R5](../joydeck/TASKS.md)。
- [ ] **JD-500** 已能应用内置主题和变体。继续完成母版对象编辑、完整主题覆盖与继承、设计建议，复核大纲、阅读、母版、标尺入口。出处：[UI-PARITY 设计/视图行](../joydeck/UI-PARITY.md)、[STATUS 12-12](../joydeck/STATUS.md)。
- [ ] **JD-701** 已支持切换图库、选项、时长、换片方式、应用全部与预览。九种对象动画、文字进入和退出效果的段落分组、三类预设路径及 12 个方向组合已有界面入口。[切换声音](validation/20261229-joydeck-media/README.md)已支持 PCM WAV、循环、停止前一声音、清除和应用全部。[自由路径](../joydeck/evidence/R7-FREE-PATH/README.md)已验点击绘制、重绘及两款原生应用另存，实窗手绘稿在三款应用放映的终点一致。补贝塞尔控点和反向转场，核对 CPU、GPUI、预览与放映的相同时刻画面。UOS 已补两组 Vulkan 与 CPU 逐帧对照及淡化、棋盘、推进、覆盖放映实窗。出处：[UI-PARITY 切换/动画行](../joydeck/UI-PARITY.md)、[TASKS R7](../joydeck/TASKS.md)。
- [ ] **JD-501 / JD-502 / JD-503** 已验证小型图表数据网格与嵌入工作簿同步。[经典样式 1–48](../joydeck/evidence/R5-CHART-STYLES/README.md)已接入，样式 42 经两款原生应用读回。[图表设计](validation/20261229-joydeck-layout/README.md)新增 23 种快速布局及 201、202、227、251 四种现代样式，支持配色 10、11、13。修复切换布局导致样式回退的问题。继续补齐形状快速样式与完整图库、图片样式/去背/完整调整、画表格与完整表格样式选项、更多图表样式、逐点标签及完整 Excel 数据编辑。出处：[UI-PARITY 形状格式/图片格式/表格设计/图表设计行](../joydeck/UI-PARITY.md)。
- [ ] **JD-507 / JD-509** 审阅页拼写、翻译、辅助功能检查和命令覆盖仍待补；录制页五个命令已在 macOS 和 UOS 核实为禁用并登记延期，仍待实现和验收，不得静默视为已实现。出处：[UI-PARITY 审阅/录制行](../joydeck/UI-PARITY.md)、[TASKS 覆盖规则](../joydeck/TASKS.md)。
- [ ] **JD-307** Windows 实窗已验证跨进程原位文字复制到画布，PPTX 重开保留粗体和网页链接，不误连目标同号页。macOS 已验[跨进程表格、图片、粗体文本框](validation/20261227-macos/deck-paste.json)及图表拒绝。[macOS 补验](validation/20261228-macos/README.md)覆盖 Word、Safari、HTML／RTF、图片、原位粘贴与隐藏文字保护。UOS X11 已验证外部 HTML 粗体与 RTF 斜体的粘贴、撤销、重做、保存重开。继续验复杂表格、外部 Office 对象、Windows 原位富粘贴和 Wayland，扩大[图片资源](../joydeck/evidence/R9-CLIPBOARD-CANVAS/README.md)覆盖。出处：[TASKS R3](../joydeck/TASKS.md)、[R9 交接兼容表](JOYDECK-R9-HANDOFF.md)。
- [ ] **JD-308**（已实现待验收）Windows 实窗已测 Enter、Ctrl+C、跨窗口激活与 Ctrl+V。[macOS 补验](validation/20261228-macos/README.md)覆盖文本框及单元格编辑、Esc、粘贴与撤销重做。Windows 已补 Ctrl+Z/Y/S、Esc、放映方向键和空格，图表数据格输入与校验已验。[编辑数据回焦](../joydeck/evidence/R8-GRID-FOCUS/README.md)已修复，Windows UIA 实窗 8 步和[中文 NVDA](../joydeck/evidence/R8-NVDA-MEDIA/README.md)的 12 条朗读已通过，仍需复核其余快捷键。出处：[TASKS R3](../joydeck/TASKS.md)。
- [ ] **JD-804** macOS 单屏 1× 已补验[深色模式、窄窗和六个上下文页](validation/20261227-macos/README.md)。Windows 已补测 930 × 760 深色图表网格和遮挡修复。Windows 系统焦点随网格导航移动，窗口工具仍显示备注。中文 NVDA 已验图表网格正反导航、读值和回焦。已解决「编辑数据」鼠标移入重读。继续核验 VoiceOver、Orca、其他 DPI、完整键盘可达性和多屏。

## B · 功能长尾与旧功能无回退

### B1 · JoyDeck

- [ ] **JD-906**（开放，父任务）旧功能无回退总验收：[329 条命令](../joydeck/COMMANDS.csv)逐条归类（本轮新增归类 9 条，剩余 213 条待分类） + 旧自动化 16 领域契约 + 能力协商回归。依赖 JD-509/706；不能因导入和构建成功而关闭。出处：[R9 交接](JOYDECK-R9-HANDOFF.md)、[TASKS R9](../joydeck/TASKS.md)。
- [ ] **JD-505**（进行中）排序、复制、隐藏、节、最近文件和模板有基础实现。继续验多页拖动、跨文稿资源和母版映射、组操作单次事务、预览虚拟化。出处：[TASKS R5](../joydeck/TASKS.md)、[R9-UI2 账本](../joydeck/evidence/R9-UI2/README.md)。
- [ ] **JD-600 / JD-601** 旧 `.joydeck` 1.0–1.11 与 `.deckcraft` 迁移收口：旧媒体/审阅/放映链接迁移、sidecar 映射；同一上游文件独立读回比对，未知/未来必需特性不静默丢失。出处：[TASKS R6](../joydeck/TASKS.md)。
- [ ] **JD-506** 比较/逐对象接受扩展：复杂组、媒体与页 ID 变化后的跨页匹配（相同页 ID 集合重排已支持）。出处：[R9 交接兼容表](JOYDECK-R9-HANDOFF.md)、[TASKS R5](../joydeck/TASKS.md)。
- [ ] **JD-603**（进行中）已在 [自定义几何](../../crates/joydeck-pptx/src/custom_geometry.rs)、[预设形状](../../crates/joydeck-geom/src/preset/shapes.rs) 和 [sRGB](../../crates/joydeck-color/src/srgb.rs) 调用共享 DrawingML。余下默认值、单位与格式保留边界按对象验收。出处：[TASKS R6](../joydeck/TASKS.md)。
- [x] **JD-604** [独立 PDF 核验](validation/20261227-desktop/README.md) 已用 Poppler、pypdf 和 qpdf 核对 19 页的几何、字体子集、Unicode 及 56 个链接，含备注、两类讲义和七页场景图像对照。[macOS 三种版式的独立 PDF 读回](validation/20261227-macos/pdf-check.json)已核对嵌字、Unicode、链接、书签、备注隔离及首页像素。复杂文稿、其他平台及统一场景抽取继续归 JD-400 和后续行。出处：[TASKS R6](../joydeck/TASKS.md)。
- [ ] **JD-607** [macOS 补验](validation/20261228-macos/README.md)覆盖 11 组原生格式注入和实窗保存冲突，已修复缺失及空媒体写出问题。Debug 富文字栈保护旧例重开通过。[UOS 故障验证](validation/20261227-desktop/README.md) 已核对未来版本、缺资源、损坏、未知字段、保存冲突和小栈富文本重开。两代正式读取器已验图表项目往返，逐个缺失五个嵌入部件均拒绝且原件不变。继续验证资源预算、其他损坏组合及写入中断。出处：[TASKS R6](../joydeck/TASKS.md)、[富文本样例](../joydeck/evidence/R3-EXTERNAL-RICH/README.md)。
- [ ] **JD-702** 放映墨迹编辑（绘图画布当前禁用）与排练计时持久化（临时状态不误写正文，持久化走单独命令）。出处：[UI-PARITY 绘图行](../joydeck/UI-PARITY.md)、[TASKS R7](../joydeck/TASKS.md)。
- [ ] **JD-704 / JD-708** 音画同步、无音轨/无设备/热插拔诊断；多屏/DPI/睡眠恢复设备矩阵（单窗口测试不替代真实双屏）。出处：[TASKS R7](../joydeck/TASKS.md)。
- [x] **JD-707** [三轮真实 MCP 进程](validation/20261227-desktop/README.md) 已核对关闭、文稿替换、断连、迟到取消、任务失败和重放。修复附着控制切换文稿后旧任务仍可访问，完整旧命令兼容继续归 JD-706。出处：[TASKS R7](../joydeck/TASKS.md)、[CONTROL](../joydeck/CONTROL.md)。

### B2 · JoySheet

- [ ] **S-CALC · 公式长尾** 既有两代正式包 10 组公式和 24,916 个类型化结果，以及 [AMORDEGRC、ACCRINT](../joysheet/validation/20261226-financial.md) 仍保留。[新增边界回归](validation/20261227-desktop/README.md) 覆盖二项与超几何分布、置信区间、FISHER、近面值证券、国库券与 ETS 亚秒时间轴。继续验证其余概率分布、ETS、证券与货币时间价值、工程单位换算及逐族迁移回退。出处：[路线图](REFACTOR-ROADMAP.md)、[替换计划](CRAFT-REPLACEMENT-PLAN.md)。
- [ ] **S-CALC · 文件对象** UOS 已补 45 个尺寸、显示、窗格、保护与链接、打印和视图用例，覆盖 XLS、XLSB、XLSX。已验证 XLSX 创建时间、最后修改时间和修改人保留、明确地区格式、两种日期系统及 Office/WPS 副本读回。继续核查未覆盖的 XLS、XLSB、XLSX 对象及原格式保留。出处：[REFACTOR-ROADMAP S-CALC 文件对象行](REFACTOR-ROADMAP.md)。
- [ ] **M8 总验收** 高级图库/向导与 Excel 的保留差异收口或明确归类；M0–M8 阶段验收条件逐项关闭。出处：[EXCEL-RIBBON-PARITY](../joysheet/EXCEL-RIBBON-PARITY.md)、[MIGRATION](../joysheet/MIGRATION.md)、[M8](../joysheet/M8.md)。
- [x] **M7.4 / 更新源口径核对** [共享更新器](../../crates/joyoffice-update/src/lib.rs) 已接入固定 GitHub Releases，Windows 与 UOS 有设置保存和联网检查记录。已同步 CONTROL、STATUS 和 MIGRATION，真实提权升级和签名仍归 C 组。出处：[MIGRATION M7.4 行](../joysheet/MIGRATION.md)、[STATUS 12-15](../joysheet/STATUS.md)。

### B3 · JoyWord

- [ ] **JW-808 · 打印闭环** Windows 已打开预览与系统打印框，[macOS 补验](validation/20261228-macos/README.md)通过应用内预览和翻页。仍缺 macOS 系统打印入口、Linux 实屏、取消回传、队列提交与物理出纸。出处：[r8/STATUS R8 表](../joyword/r8/STATUS.md)。
- [ ] **JW-808 · 功能与协议并集** 完整 Word 功能/协议并集、旧完整编辑行为矩阵迁移（JW-805）、EPUB 阅读器、WPS 专项交换、保护与密码、复杂故事审阅、RTL、其余桌面控制范围。出处：[r8/STATUS R0–R7 表](../joyword/r8/STATUS.md)、[R8 交接兼容表](JOYWORD-R8-HANDOFF.md)。
- [ ] **JW-514 / Agent** 可选 `agent` 特性的 Provider、凭据与更广桌面集成（当前仅本地提案 + 预览 + 可撤销接受）。出处：[r8/STATUS](../joyword/r8/STATUS.md)、[AI.md](../joyword/AI.md)。
- [ ] **R3/R4 实屏验收** Windows 和 [macOS](validation/20261227-macos/word-paste.png) 已验证 JoyWord 独立窗口之间复制中文、撤销与重做。[macOS 补验](validation/20261228-macos/README.md)覆盖 Word 与 Safari 富粘贴、图片、页眉页脚、PAGE、预览及标尺开关。继续验混排资源、标尺交互和其他平台。出处：[r8/STATUS R0–R7 表](../joyword/r8/STATUS.md)。
- [ ] **JW-806 · 数据迁移与回退长尾** macOS 已实测双标签异常退出和分别恢复，UOS 已验证双标签和双窗口进程强制结束后各自恢复两份草稿。继续核查更广真实对象语料、恢复中断、复杂旧日志差分及正式安装后的数据回退。出处：[r8/STATUS R8 表](../joyword/r8/STATUS.md)。
- [ ] **JW-810**（待完成）移除迁移期重复实现：前置 JW-803 公共库逐项评估与 JW-808 协议并集核对；保留只读旧格式适配，完成后同步 JW-811 入口。出处：[r8/STATUS R8 表](../joyword/r8/STATUS.md)。
- [ ] **JW-899**（开放）宿主替换总验收：必保留功能与分发验收条件逐项关闭（依赖 JW-808/810/812）。出处：[r8/STATUS R8 表](../joyword/r8/STATUS.md)。
- [ ] **公式编辑互操作验收** 线性公式 x+2 已在 Word、WPS 中另存并重开，两种原生内部插入修订回到 JoyWord 均可接受或拒绝。[macOS 补验](validation/20261228-macos/README.md)覆盖 Word、WPS 对部分修订、混合作者和含分数与根号的公式的显示与保留。任意局部修订编辑、更多公式结构和 Linux 实窗继续开放。图片、MathType、旧 OLE 仍不在本范围。出处：[r8/STATUS 12-17](../joyword/r8/STATUS.md)、[equations 指南](../joyword/guide/equations.md)。
- [ ] **W-LAYOUT · 复杂分页扩界** 已验证中文字符网格字距、固定行距、28 字 × 22 行 A4 跨页边界。中西文自动间距仍有偏差。已补 70 节远端字段、结构化段落、组合图形、链接文本框和尾注的 UOS 实窗及逐页比对。继续扩展不同对象混排、自动间距和预算边界，超 16 页或 256 块时仍走完整分页。出处：[REFACTOR-ROADMAP W-LAYOUT 行](REFACTOR-ROADMAP.md)。

## C · 分发资格（三产品共同）

- [ ] **SUITE-01 签名与公证** 0.6.1 三款 macOS arm64 [应用包](validation/20261227-macos/bundle-signatures.json)均为 ad hoc 签名，已过本地完整性检查。仍需 Windows 发行者签名、macOS 签名与公证（README 明示 pending）。对应 JD-807/808、JW-812、Sheet M8.4。出处：[README](../../README.md)、[RELEASE-PLATFORMS](RELEASE-PLATFORMS.md)、[TASKS R8](../joydeck/TASKS.md)。
- [ ] **SUITE-02 正式安装/升级回退演练** JoyWord 已实测隔离包替换与回退，在线更新重试超时。仍需验证在线安装、正式安装、文件关联注册、卸载、升级回退与跨平台回退真机演练（JW-801 替换前 GUI 与正式安装器、JW-812、JD-808）。出处：[r8/STATUS R8 表](../joyword/r8/STATUS.md)、[TASKS R8](../joydeck/TASKS.md)。
- [ ] **SUITE-03 许可正文来源** [当前 18 组依赖图](validation/20261227-macos/license-gate.json)均通过现有严格收集检查，历史缺口计数只适用于当时的依赖图。mac 和 seahash 使用声明及标准条款，仍缺精确上游版本的独立正文。继续核查来源，不作合规结论。参见[补充记录](validation/20261227-macos/README.md)和[历史核查](../joydeck/evidence/R9-LICENSE-INTEGRITY/README.md)。
- [ ] **SUITE-05 RPM / UOS 20 / pkexec 升级** 已在 UOS 25 隔离根目录完成三款 RPM 构建、两代正式包安装、升级、回退和卸载。仍需原生 RPM 发行版系统集成、UOS 20（glibc 2.28）真机与 `pkexec dpkg` 真实提权升级。 出处：[r8/STATUS 12-15](../joyword/r8/STATUS.md)、[v0.5.0 UOS 验证](validation/20261215-v050-uos/README.md)。

## D · 平台与性能资格

- [ ] **JD-802 / JD-803** Wayland、UOS 20、ARM64、LoongArch、麒麟及其他硬件真机补验（信创不阻塞开发，未实测明确标未验证；QEMU/CI 构建保留）。出处：[TASKS R8](../joydeck/TASKS.md)、[RELEASE-PLATFORMS](RELEASE-PLATFORMS.md)。
- [ ] **JD-804 / Sheet M8.2 / W5–W7** macOS 系统简体拼音三产品均已实测；UOS 25 实窗通过搜狗拼音提交与存盘，按键由程序发送。仍需 Windows 微软拼音/日文、macOS 其他输入法、Linux 完整真实系统 IME 矩阵、图表网格以外的读屏与实际语音、多显示器/DPI 人工验收。合成事件与模拟缩放不替代。出处：[TASKS R8](../joydeck/TASKS.md)、[MIGRATION M8 行](../joysheet/MIGRATION.md)、[WINDOWS-QUALITY](../joysheet/WINDOWS-QUALITY.md)。
- [ ] **JD-408 / JD-806**（进行中）已测 [macOS 固定发布版场景的 p50/p95/p99](validation/20261227-macos/measure-deck.json) 及 UOS 25 正式包从控制请求到 X Present 的 p50/p95/p99 和进程内存；[校准修正](validation/20261227-desktop/README.md) 后 0.6.1 两轮 p95 为 60.63、58.67 ms。其余平台、上传/光栅量、RSS/显存、大型文稿及物理输入资格化仍开放。出处：[TASKS R4/R8](../joydeck/TASKS.md)、[R9 交接第 3 条](JOYDECK-R9-HANDOFF.md)。
- [ ] **Sheet GPU 呈现与物理输入延迟** macOS 已测 100 行与 10 万行的命令至 WindowServer 呈现，UOS 25 已测 100 行及 10 万行公式更新至 X Present，[修正观察器漏采](validation/20261227-desktop/README.md) 后 0.6.1 两轮 100 行 p95 为 48.50、50.07 ms，10 万行 p95 为 118.59、130.96 ms。继续核查 M2.4/M8.3 的 GPU 分段、其他平台呈现、物理输入延迟与真实触控板专项；CPU paint 不计为帧耗时。出处：[MIGRATION](../joysheet/MIGRATION.md)、[PERFORMANCE](../joysheet/PERFORMANCE.md)。
- [ ] **Word R6 性能资格** 已补千页第 500 页会话编辑和按键读回。继续验物理呈现、原生绘制对比、跨对象编辑、同条件基线与平台性能预算（千页 CLI 已测）。出处：[r8/STATUS R0–R7 表](../joyword/r8/STATUS.md)、[r8/VALIDATION](../joyword/r8/VALIDATION.md)。
- [x] **JW-807 Linux 原生复跑** 已完成三产品联合回归及 Linux 安全属性原生测试，证据见[UOS 25 实机记录](validation/20261227-061-uos/README.md)。 出处：[r8/STATUS R8 表](../joyword/r8/STATUS.md)。
- [ ] **Word 近期切片跨平台补验** macOS 发布包已验 Markdown 页面标题编辑、[公式与 Mermaid 分栏预览](validation/20261227-macos/word-preview.png)、保存和重开。[macOS 补验](validation/20261228-macos/README.md)通过相同公式定位、Mermaid 原位编辑、取消、撤销重做及逐字节回写。UOS X11 已验可视化公式与 Mermaid 的修改、撤销重做、保存和重新打开。仍缺 Wayland 实窗及相关版本打包复验。
- [x] **Deck UOS 脚本补跑** macOS 已通过该脚本；UOS 已在隔离环境补齐 Pillow、python-pptx 和媒体工具，R1 至 R7 全部通过，其中 R6/R7 覆盖 33 次 CLI 调用与 51 条 MCP 响应。 出处：[STATUS 12-15](../joydeck/STATUS.md)、[v0.5.0 UOS 验证](validation/20261215-v050-uos/README.md)。
- [ ] **SUITE-07 其他平台与多窗口长尾** macOS（见上节）与 UOS 三产品均已验设置关闭时两个独立窗口、开启时单窗双标签、前后切换、取消关闭、分别保存关闭和新进程重开。UOS 三款设置页均实点开关并复核持久化，另已在双标签和双窗口两种模式中强制结束三款测试进程，12 份未保存编辑全部找回，原件哈希不变，Deck 通过界面和 CLI 分别读回。Word R5 的基础多窗口路径已有实窗证据。继续验证 Windows 的跨标签保存和恢复，以及同一文档多视图、跨屏拖动、同名恢复副本辨认。 出处：[joyword-v0.6.0](../releases/joyword-v0.6.0.md)、[joysheet-v0.6.0](../releases/joysheet-v0.6.0.md)、[joydeck-v0.6.0](../releases/joydeck-v0.6.0.md)。

## E · 已知缺陷与小项

- [x] **Linux X11 外部剪贴板** 已确认 `xclip` / `wl-paste` 是 Deck 辅助路径，Sheet 经 arboard 读取文本与 HTML。已验 X11 的 Deck HTML/RTF、Sheet 数值识别和失配回退。Sheet 未提供独立 RTF 读取，Wayland 仍归平台补验。 出处：[STATUS 12-15](../joysheet/STATUS.md)、[README Linux 说明](../../README.md)。
- [ ] **共享层收口（路线图实施队列）** Word 与 Deck 已共用字体目录与 face 基础设施，CFB、DrawingML、OMML 已有多产品调用。继续按子集验收未覆盖的产品差异、格式保留与性能。出处：[REFACTOR-ROADMAP 实施队列](REFACTOR-ROADMAP.md)。

## 建议执行顺序

1. **A 组 JoyDeck UI 切片** 下一批建议先补 macOS、Linux 真机放映与读屏、Windows 音频设备切换，再推进图表逐点标签与样式扩展、路径控点及反向转场。每个切片都应构建、实窗操作、保存重开。
2. **B2 Sheet 公式长尾** 以 [财务函数原生对照](../joysheet/validation/20261226-financial.md) 为起点，沿用[新增数值基准](validation/20261227-desktop/README.md) 扩展其余证券、工程单位和概率分布函数，补充新样本的 Excel 实时重算和回退登记。
3. **B3 Word 打印闭环 + JW-810/899 收尾**：打印队列/出纸验收后，清理重复实现并推进宿主替换总验收。
4. **C 组分发资格**：签名/公证、安装/升级回退、许可正文——正式发行的共同前置，可与 1–3 并行。
5. **D/E 组**：按环境可得性补真机与性能资格；Linux Wayland 外部剪贴板仍待复验。

依赖提醒：JD-906 依赖 JD-509/706 的命令归类；JW-810 依赖 JW-803/808 核对；JW-899 依赖 JW-808/810/812；JD-510/609/709/809 等阶段交付包任务依赖各自前置，不提前标记消费者已验收。
