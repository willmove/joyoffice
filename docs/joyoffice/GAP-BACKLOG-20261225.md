# JoyOffice 缺口可执行待办清单（2026-12-25）

基线：main `004c4227`（v0.6.0，GPUI Kit 1.1.0 / GPUI 0.3.0）。本清单汇总三产品账本与套件路线图中**仍未关闭**的缺口，供后续任务直接选取执行；不替代各账本，完成时仍按原账本登记证据。

## 使用说明

- **ID 规则**：`JW-*`、`JD-*`、`M*`、`W*`、`S-CALC`、`W-LAYOUT` 为既有账本/路线图编号；`SUITE-*` 为本清单新建的跨产品跟踪号，认领任务时请并入对应产品账本或协调记录。
- **状态口径**：区分「实现 / 自动验证 / 真机人工验收」。有当次证据才勾选；缺环境写明未验证。CI/QEMU 不替代真机验收；信创真机留待有条件补验，不阻塞开发（[AGENTS.md](../../AGENTS.md)）。
- **通用验收**：Rust 改动跑相关 crate 测试、fmt、严格 Clippy；共享库改动跑三产品检查与联合回归；文档改动跑 `python3 scripts/check_docs.py`。分支 `feat/`/`fix/` 前缀，提交信息英文，不自行合并 PR。
- **账本快照**（各自日期，非本清单日期）：
  - JoyWord R8：除 JW-802（已验证）、JW-811（已更新）外 9 项部分验证，**JW-810 待完成、JW-899 开放**。[r8/STATUS](../joyword/r8/STATUS.md)
  - JoySheet：M0–M8 阶段验收未全部关闭；366 条引擎命令已注册，命令可执行 ≠ 桌面交互迁移完成。[STATUS](../joysheet/STATUS.md) · [MIGRATION](../joysheet/MIGRATION.md)
  - JoyDeck：98 项 = 完成 41 / 进行中 50 / 已实现待验收 4 / 待开始 3（2026-11-23 盘点）。[TASKS](../joydeck/TASKS.md) · [UI-PARITY](../joydeck/UI-PARITY.md)
- 最近一轮全量测试：Word 4,264（12-17）、Sheet 1,573（12-24）、Deck 1,154（12-15），联合约 6,876 通过、0 失败（12-15）。

## A · 最高优先：JoyDeck UI 与日常编辑对齐

依据 [R9 交接「后续任务及建议顺序」第 1 条](JOYDECK-R9-HANDOFF.md)：DeckCraft/PowerPoint 完整一致目标未达成。主参照本机 DeckCraft，PowerPoint 辅助核对中文流程；每个切片构建并实际操作窗口。差项逐页见 [UI-PARITY](../joydeck/UI-PARITY.md)。

- [ ] **JD-305** 补齐开始页剩余文字命令：格式刷、重置、制表位及其余字符/段落格式；页脚隐式继承与显示开关。验收：真实窗口操作 + 单步撤销 + PPTX/`.joydeck` 保存重开。出处：[UI-PARITY 开始行](../joydeck/UI-PARITY.md)、[TASKS R3](../joydeck/TASKS.md)。
- [ ] **JD-508 / JD-504** 插入页禁用项落地或明确归类：SmartArt、图表新建、公式与媒体插入、屏幕截图。每项按 [COMMANDS.csv](../joydeck/COMMANDS.csv) 登记「UI / 仅无界面 / 不适用」，不允许「按钮可点但空成功」。出处：[UI-PARITY 插入行](../joydeck/UI-PARITY.md)、[TASKS R5](../joydeck/TASKS.md)。
- [ ] **JD-500** 完整母版对象编辑与主题应用：设计页主题预览当前只读；视图页大纲/阅读/母版/标尺仍禁用。已有母版命名/背景继承/占位符几何应用（2026-12-12）基础上继续。出处：[UI-PARITY 设计/视图行](../joydeck/UI-PARITY.md)、[STATUS 12-12](../joydeck/STATUS.md)。
- [ ] **JD-701** 切换（转场）页签从只读改为可编辑应用；动画补段落动画、路径动画创作与反向转场（九种对象动画编辑已于 12-12 落地）。验收：CPU/GPUI/预览/放映同时刻状态一致。出处：[UI-PARITY 切换/动画行](../joydeck/UI-PARITY.md)、[TASKS R7](../joydeck/TASKS.md)。
- [ ] **JD-501 / JD-502 / JD-503** 上下文页图库收口：形状快速样式与完整图库、图片样式/去背/完整调整、画表格与完整表格样式选项、图表样式/快速布局/完整 Excel 数据编辑。出处：[UI-PARITY 形状格式/图片格式/表格设计/图表设计行](../joydeck/UI-PARITY.md)。
- [ ] **JD-507 / JD-509** 审阅页拼写、翻译、辅助功能检查；录制页各命令给出明确归类（实现或登记不适用/延期），不得静默视为已实现。出处：[UI-PARITY 审阅/录制行](../joydeck/UI-PARITY.md)、[TASKS 覆盖规则](../joydeck/TASKS.md)。
- [ ] **JD-307** 富剪贴板剩余范围：Windows 原位与表格粘贴、Linux 原生富格式（含 Wayland）、富文字图片资源、完整 Office 对象交换。出处：[TASKS R3](../joydeck/TASKS.md)、[R9 交接兼容表](JOYDECK-R9-HANDOFF.md)。
- [ ] **JD-308**（已实现待验收）真实键盘与焦点切换验收：按键字符优先分流已修复并通过自动回归，补真机证据后关闭。出处：[TASKS R3](../joydeck/TASKS.md)。
- [ ] **JD-804** 窄窗口、全 DPI、深色模式与六个上下文页实屏复验（2026-11-10 macOS 对照轮未完成项）。出处：[UI-PARITY 11-10 轮末尾](../joydeck/UI-PARITY.md)。

## B · 功能长尾与旧功能无回退

### B1 · JoyDeck

- [ ] **JD-906**（开放，父任务）旧功能无回退总验收：329 条命令矩阵逐条归类 + 旧自动化 16 领域契约 + 能力协商回归。依赖 JD-509/706；不能因导入和构建成功而关闭。出处：[R9 交接](JOYDECK-R9-HANDOFF.md)、[TASKS R9](../joydeck/TASKS.md)。
- [ ] **JD-505**（待开始）页面排序/多页拖动/节/复用幻灯片/多文稿复制/模板按完成条件收口：UI2 已有基础排序/隐藏/节与最近文件/模板，先对照完成条件补差（ID/资源/母版映射、组操作单次事务、预览虚拟化），再更新账本状态。出处：[TASKS R5](../joydeck/TASKS.md)、[R9-UI2 账本](../joydeck/evidence/R9-UI2/README.md)。
- [ ] **JD-600 / JD-601** 旧 `.joydeck` 1.0–1.11 与 `.deckcraft` 迁移收口：旧媒体/审阅/放映链接迁移、sidecar 映射；同一上游文件独立读回比对，未知/未来必需特性不静默丢失。出处：[TASKS R6](../joydeck/TASKS.md)。
- [ ] **JD-506** 比较/逐对象接受扩展：复杂组、媒体与页 ID 变化后的跨页匹配（相同页 ID 集合重排已支持）。出处：[R9 交接兼容表](JOYDECK-R9-HANDOFF.md)、[TASKS R5](../joydeck/TASKS.md)。
- [ ] **JD-603**（待开始）共享 DrawingML 适用部分接入并收口格式分层：先核对 API、默认值、单位与 roundtrip 契约，不为统一而降低保留能力。出处：[TASKS R6](../joydeck/TASKS.md)。
- [ ] **JD-604** PDF 后端消除 Krilla 来源冲突，统一场景对齐、字体子集、文本/链接、备注/讲义独立阅读器验收。出处：[TASKS R6](../joydeck/TASKS.md)。
- [ ] **JD-607** 原生格式故障矩阵收口：未来版本/缺资源/损坏/未知字段/保存冲突的保留/只读/拒绝契约；含 macOS Debug 富文字重开反序列化线程栈保护样例。出处：[TASKS R6](../joydeck/TASKS.md)。
- [ ] **JD-702** 放映墨迹编辑（绘图画布当前禁用）与排练计时持久化（临时状态不误写正文，持久化走单独命令）。出处：[UI-PARITY 绘图行](../joydeck/UI-PARITY.md)、[TASKS R7](../joydeck/TASKS.md)。
- [ ] **JD-704 / JD-708** 音画同步、无音轨/无设备/热插拔诊断；多屏/DPI/睡眠恢复设备矩阵（单窗口测试不替代真实双屏）。出处：[TASKS R7](../joydeck/TASKS.md)。
- [ ] **JD-707** 自动化关闭文稿/断连与迟到结果矩阵（MCP 进度/取消/重放已验）。出处：[TASKS R7](../joydeck/TASKS.md)、[CONTROL](../joydeck/CONTROL.md)。

### B2 · JoySheet

- [ ] **S-CALC · 公式长尾** 剩余概率分布、ETS、财务证券/货币时间价值、工程单位换算等函数族迁入第一方实现。验收：逐格与 Excel 缓存核对值/类型/错误/溢出/顺序，两代互读 + 原生编辑撤销保存重开，按函数登记可回退。出处：[REFACTOR-ROADMAP S-CALC 行](REFACTOR-ROADMAP.md)、[CRAFT-REPLACEMENT-PLAN](CRAFT-REPLACEMENT-PLAN.md)。
- [ ] **S-CALC · 文件对象** XLS/XLSB/XLSX 剩余格式对象映射逐项替换：先核对真实读写入口与保留策略，同一 Excel 导出比较两版导入/另存/重开。出处：[REFACTOR-ROADMAP S-CALC 文件对象行](REFACTOR-ROADMAP.md)。
- [ ] **S-CALC · Excel 实时重算复核** 已迁移函数批次（条件聚合、矩阵/经典文本、现代文本/日历、工程折旧等）在 Excel 16.115 实时重算对照仍标注待复核，逐批补验并更新证据。出处：[REFACTOR-ROADMAP](REFACTOR-ROADMAP.md)（各批「Excel 实时重算仍待复核」）。
- [ ] **M8 总验收** 高级图库/向导与 Excel 的保留差异收口或明确归类；M0–M8 阶段验收条件逐项关闭。出处：[EXCEL-RIBBON-PARITY](../joysheet/EXCEL-RIBBON-PARITY.md)、[MIGRATION](../joysheet/MIGRATION.md)、[M8](../joysheet/M8.md)。
- [ ] **M7.4 / 更新源口径核对** 账本仍注「更新发布源需外部配置」，而 v0.5.0 已落地 GitHub 应用内更新并在 UOS 验证 `updates.conf` 持久化；核对 [CONTROL](../joysheet/CONTROL.md) 与现状，关闭或改写该缺口描述。出处：[MIGRATION M7.4 行](../joysheet/MIGRATION.md)、[STATUS 12-15](../joysheet/STATUS.md)。

### B3 · JoyWord

- [ ] **JW-808 · 打印闭环** 打印取消回传、真实队列提交、物理出纸；其他平台打印入口。预览与系统打印框已打开。出处：[r8/STATUS R8 表](../joyword/r8/STATUS.md)。
- [ ] **JW-808 · 功能与协议并集** 完整 Word 功能/协议并集、旧完整编辑行为矩阵迁移（JW-805）、EPUB 阅读器、WPS 专项交换、保护与密码、复杂故事审阅、RTL、其余桌面控制范围。出处：[r8/STATUS R0–R7 表](../joyword/r8/STATUS.md)、[R8 交接兼容表](JOYWORD-R8-HANDOFF.md)。
- [ ] **JW-514 / Agent** 可选 `agent` 特性的 Provider、凭据与更广桌面集成（当前仅本地提案 + 预览 + 可撤销接受）。出处：[r8/STATUS](../joyword/r8/STATUS.md)、[AI.md](../joyword/AI.md)。
- [ ] **R3/R4 实屏验收** 图片与剪贴板实屏、Office/浏览器粘贴、页眉页脚与打印预览实屏、标尺与其余视图选项、非 Windows 预览。出处：[r8/STATUS R0–R7 表](../joyword/r8/STATUS.md)。
- [ ] **JW-806 · 数据迁移与回退长尾** 更广真实对象语料、真实崩溃恢复与复杂旧日志差分、正式安装后的数据回退。出处：[r8/STATUS R8 表](../joyword/r8/STATUS.md)。
- [ ] **JW-810**（待完成）移除迁移期重复实现：前置 JW-803 公共库逐项评估与 JW-808 协议并集核对；保留只读旧格式适配，完成后同步 JW-811 入口。出处：[r8/STATUS R8 表](../joyword/r8/STATUS.md)。
- [ ] **JW-899**（开放）宿主替换总验收：必保留功能与分发验收条件逐项关闭（依赖 JW-808/810/812）。出处：[r8/STATUS R8 表](../joyword/r8/STATUS.md)。
- [ ] **Markdown 回写可靠性** 整理「无法保留的 Word 专用格式 / 无法可靠回写的改动」场景清单，补回归与指南提示；交互脚本、完整 Mermaid 主题、自定义 TeX 宏维持明确不支持声明。出处：[r8/STATUS 12-17](../joyword/r8/STATUS.md)、[text-exchange 指南](../joyword/guide/text-exchange.md)。
- [ ] **公式编辑互操作验收** Microsoft Word/WPS 双向互操作、macOS/Linux 实窗与复杂公式范围（图片/MathType/旧 OLE 明确不在范围）。出处：[r8/STATUS 12-17](../joyword/r8/STATUS.md)、[equations 指南](../joyword/guide/equations.md)。
- [ ] **W-LAYOUT · 复杂分页扩界** 按既有 70 节远端字段、组合图形、链接文本框、尾注语料继续扩局部重排边界；超每次编辑 16 页/256 块预算或未验证出口走完整分页。验收：逐页场景/命中对照 + 两代 PDF。出处：[REFACTOR-ROADMAP W-LAYOUT 行](REFACTOR-ROADMAP.md)。

## C · 分发资格（三产品共同）

- [ ] **SUITE-01 签名与公证** Windows 发行者签名、macOS 签名与公证（README 明示 pending）。对应 JD-807/808、JW-812、Sheet M8.4。出处：[README](../../README.md)、[RELEASE-PLATFORMS](RELEASE-PLATFORMS.md)、[TASKS R8](../joydeck/TASKS.md)。
- [ ] **SUITE-02 正式安装/升级回退演练** 正式安装、文件关联注册、卸载、升级回退与跨平台回退真机演练（JW-801 替换前 GUI 与正式安装器、JW-812、JD-808）。出处：[r8/STATUS R8 表](../joyword/r8/STATUS.md)、[TASKS R8](../joydeck/TASKS.md)。
- [ ] **SUITE-03 许可正文补齐** Deck SBOM 精确上游正文缺口（11-06 盘点：Linux 目标 3、Windows 2、macOS 5；11-27 复核已更新部分来源记录，以最新门禁输出为准）；Sheet `mac`/`seahash` 独立正文。严格许可门禁当前会拒绝，未作合规结论。出处：[R9-LICENSE-INTEGRITY](../joydeck/evidence/R9-LICENSE-INTEGRITY/README.md)、[STATUS 11-06](../joydeck/STATUS.md)、[MIGRATION M0.1 行](../joysheet/MIGRATION.md)。
- [ ] **SUITE-04 JoyWord 更新链路** v0.5.0→v0.6.0 因包名改 `-release` 需手动更新一次：发布升级指引，并回归验证 0.6.0 起的更新器识别新命名。出处：[joyword-v0.6.0 发布说明](../releases/joyword-v0.6.0.md)。
- [ ] **SUITE-05 RPM / UOS 20 / pkexec 升级** RPM 打包与安装、UOS 20（glibc 2.28）真机、`pkexec dpkg` 升级路径补验（UOS 25 已验 DEB/tar.gz/zip）。出处：[r8/STATUS 12-15](../joyword/r8/STATUS.md)、[v0.5.0 UOS 验证](validation/20261215-v050-uos/README.md)。
- [ ] **SUITE-06 v0.6.0 产物核对** 六平台产物与 `.sha256` 完整性、安装器/便携包一致性按发布规则复核（含首次 `-release` 命名的 JoyWord 包）。出处：[RELEASE-PLATFORMS](RELEASE-PLATFORMS.md)、[README](../../README.md)。

## D · 平台与性能资格

- [ ] **JD-802 / JD-803** Wayland、UOS 20、ARM64、LoongArch、麒麟及其他硬件真机补验（信创不阻塞开发，未实测明确标未验证；QEMU/CI 构建保留）。出处：[TASKS R8](../joydeck/TASKS.md)、[RELEASE-PLATFORMS](RELEASE-PLATFORMS.md)。
- [ ] **JD-804 / Sheet M8.2 / W5–W7** 真实系统 IME（Windows 微软拼音/日文、macOS/Linux 完整矩阵）、读屏语音、多显示器/DPI 人工验收。合成事件与模拟缩放不替代。出处：[TASKS R8](../joydeck/TASKS.md)、[MIGRATION M8 行](../joysheet/MIGRATION.md)、[WINDOWS-QUALITY](../joysheet/WINDOWS-QUALITY.md)。
- [ ] **JD-408 / JD-806**（JD-806 待开始）Deck 真实呈现延迟 p50/p95/p99、上传/光栅量、RSS/显存与大型文稿资格化；固定 release 场景，不用 draw 耗时冒充显示延迟。出处：[TASKS R4/R8](../joydeck/TASKS.md)、[R9 交接第 3 条](JOYDECK-R9-HANDOFF.md)。
- [ ] **Sheet GPU 呈现与物理输入延迟** M2.4/M8.3 的 GPU 呈现、物理输入延迟与真实触控板专项；CPU paint 不计为帧耗时。出处：[MIGRATION](../joysheet/MIGRATION.md)、[PERFORMANCE](../joysheet/PERFORMANCE.md)。
- [ ] **Word R6 性能资格** 物理呈现、原生绘制对比、跨对象编辑、同条件基线与平台性能预算（千页 CLI 已测）。出处：[r8/STATUS R0–R7 表](../joyword/r8/STATUS.md)、[r8/VALIDATION](../joyword/r8/VALIDATION.md)。
- [ ] **JW-807 Linux 原生复跑** 安全属性等 Linux 原生用例复跑；三产品联合回归的 Linux 侧归档。出处：[r8/STATUS R8 表](../joyword/r8/STATUS.md)。
- [ ] **Word 近期切片跨平台补验** Markdown 可视化/公式/Mermaid 切片仅 Windows 实窗，macOS/Linux 实窗与安装包重制待补。出处：[r8/STATUS 12-17](../joyword/r8/STATUS.md)。
- [ ] **Deck UOS 脚本补跑** 宿主缺 `PIL`/`python-pptx` 导致 `verify-r6-r7.py` 未跑；补环境后复跑并登记。出处：[STATUS 12-15](../joydeck/STATUS.md)、[v0.5.0 UOS 验证](validation/20261215-v050-uos/README.md)。
- [ ] **SUITE-07 v0.6.0 标签页/多窗口验收** opt-in 文档标签页与多窗口模式（提交 `1b98ddfb`）未见实窗验证记录：三产品开关、跨标签保存/关闭/恢复、与独立窗口模式互斥行为实机验收；同时据此重估 Word R5「多窗口」缺口。出处：[joyword-v0.6.0](../releases/joyword-v0.6.0.md)、[joysheet-v0.6.0](../releases/joysheet-v0.6.0.md)、[joydeck-v0.6.0](../releases/joydeck-v0.6.0.md)。

## E · 已知缺陷与小项

- [ ] **Sheet macOS C6 公式粘贴**（fix/）完整冒烟在 macOS `C6` 公式粘贴场景于未修改基线同样失败，独立剪贴板问题，近期切片未修复。出处：[STATUS 12-24](../joysheet/STATUS.md)。
- [ ] **Sheet Linux 剪贴板 helper 依赖** UOS 缺 `xclip`/`wl-paste`，外部 HTML/RTF 剪贴板路径未验；补依赖后复验。出处：[STATUS 12-15](../joysheet/STATUS.md)、[README Linux 说明](../../README.md)。
- [ ] **共享层收口（路线图实施队列）** 字体发现/face 标识提取（阶段 2 P1，Word/Deck 首用）；CFB/DrawingML/OMML 按子集继续接入（阶段 3 P2，双产品真实入口验收后才计共享）。出处：[REFACTOR-ROADMAP 实施队列](REFACTOR-ROADMAP.md)。

## 建议执行顺序

1. **A 组 JoyDeck UI 切片**（交接文档明确最高优先）。首批建议：JD-305 格式刷/重置（开始页高频）、JD-701 切换页签可编辑（控件已就位、引擎转场已全量自研）、JD-508 插入页 SmartArt/图表新建归类与实现。每切片构建 + 实窗操作 + 保存重开。
2. **B2 Sheet 公式长尾**：从概率分布族起步，逐族 Excel 对照 + 回退登记；并行补 Excel 实时重算复核。
3. **B3 Word 打印闭环 + JW-810/899 收尾**：打印队列/出纸验收后，清理重复实现并推进宿主替换总验收。
4. **C 组分发资格**：签名/公证、安装/升级回退、许可正文——正式发行的共同前置，可与 1–3 并行。
5. **D/E 组**：按环境可得性补真机与性能资格；已知缺陷（C6 粘贴）可随任意 Sheet 切片顺带修复。

依赖提醒：JD-906 依赖 JD-509/706 的命令归类；JW-810 依赖 JW-803/808 核对；JW-899 依赖 JW-808/810/812；JD-510/609/709/809 等阶段交付包任务依赖各自前置，不提前标记消费者已验收。
