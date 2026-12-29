# JoyDeck 重构任务清单

日期：2026-11-02。方案见 [PLAN](PLAN.md)，依赖规则见 [DEPENDENCIES](DEPENDENCIES.md)。R0 Windows 开发切片及检查点已实现；逐项证据、适用范围和未验证平台见 [STATUS](STATUS.md) 与 [R0 记录](evidence/R0/README.md)。

任务编号使用 `JD-xxx`，避免与现有 JoyDeck 的 `T-M*` 历史任务混淆。状态依次使用“待开始 / 进行中 / 已实现待验收 / 完成 / 阻塞”。每条完成记录必须链接当次源码、检查和适用的桌面证据。

每阶段最后一项为可运行交付：构建当前阶段源码、启动当次产物、执行桌面场景、检查截图、打包并保存校验和。阶段中的任务可以小步提交，但阶段完成时必须能独立体验。

## R0 工程基线与 GPUI 外壳

| 状态 | ID | 任务与交付 | 完成条件 | 前置 |
| --- | --- | --- | --- | --- |
| 完成 | JD-000 | 固定两个来源快照、文件清单、许可证与范围；记录导入代码和旧净室说明的调整 | 源码/资源来源可追溯，保留 MIT/Apache 及实际第三方归属；无来源不明的批量资产 | 无 |
| 完成 | JD-001 | 创建目标目录 workspace、应用与 CLI、Rust 工具链、锁文件、lints | package/bin 仅用 joydeck；工具链 1.98.1；最小实际入口可构建 | JD-000 |
| 完成 | JD-002 | 引入 JoyOffice 公共 UI/所需公共库快照与同步清单 | 无本机绝对 path 依赖；hash、宿主提交和本地增量可核对 | JD-001 |
| 完成 | JD-003 | GPUI、字体、vello、ZIP、PDF/Krilla、craft-libs 的小型编译与 API 实验 | 固定版本/来源可共存；字体 face/字形与输入接口有真实实验结果；冲突有具体适配方案 | JD-001 |
| 完成 | JD-004 | 复用现有 JoyDeck 布局，接入公共配色、Ribbon、缩略图区、画布、属性区和状态栏 | 可交互窗口；明暗模式；控件有独立身份；尚未实现动作明确禁用 | JD-002、JD-003 |
| 完成 | JD-005 | 建立产品 xtask、pwsh 开发脚本、诊断 CLI 与日志 | build/check/run/package 选择正确产品；CLI 实际报告工具链/后端等诊断；错误返回非零 | JD-001 |
| 完成 | JD-006 | 固化原创样例、测试字体输入、基准规模与证据结构 | 样例有来源/hash；CPU/GUI/端到端测量口径区分；资源受预算约束 | JD-000 |
| 完成 | JD-007 | 建立 Windows/macOS/Linux CI 编译和临时 JoyOffice 宿主接入演练 | 检查 GPUI 来源、feature/锁漂移；隔离宿主演练与三平台编译有记录。[证据](evidence/R0/README.md#任务验收复核) | JD-003、JD-005 |
| 完成 | JD-008 | 打包并实际启动 R0 JoyDeck | R0 Windows 原生包启动公共 UI 外壳，导航/面板/主题有实屏证据，包与可执行文件均有散列。[证据](evidence/R0/README.md#任务验收复核) | JD-004–JD-007 |

## R1 核心迁移与真实文稿查看

| 状态 | ID | 任务与交付 | 完成条件 | 前置 |
| --- | --- | --- | --- | --- |
| 完成 | JD-100 | 按依赖顺序引入 geom/color/model/text/anim/render/formats 等核心并重命名 | 原测试随迁移保留；模块来源登记；核心不依赖新 GUI | R0 |
| 完成 | JD-101 | 替换 fonts 的 epaint_default_fonts，接入受控字体字节与系统发现 | 新依赖闭包无 egui/epaint；字体缺失有诊断；样例可确定性渲染 | JD-100 |
| 完成 | JD-102 | 接入 OPC 结构与预算，支持 PPTX/.deckcraft 受限导入和兼容报告 | 拒绝 ZIP 重复项、越界/超预算输入；保留未知内容；仅正确识别的格式可打开 | JD-100 |
| 完成 | JD-103 | 保留 CPU 参考渲染，提供页渲染、缩略图和图像资源缓存 | 与上游同输入/字体基线对照；不通过隐藏对象消除差异 | JD-101、JD-102 |
| 完成 | JD-104 | 异步打开、取消、文档切换与 revision 校验 | macOS Release 实测取消、请求竞争和坏文件；原编辑会话、修订和恢复记录保留，旧请求不覆盖新文稿。[证据](evidence/R1-OPEN-REVISION/README.md) | JD-102 |
| 完成 | JD-105 | GPUI 显示真实页面、页列表、虚拟化缩略图、适应窗口和缩放 | 页序/比例/DPI 正确；大文稿不一次性生成所有缩略图 | JD-103、JD-104 |
| 完成 | JD-106 | CLI inspect/render/commands 与查看器查询使用相同核心 | 包内 CLI 读回语义、输出 PNG 和共享引擎命令，查询不改原件，锁定闭包无 GPUI。[证据](evidence/R1-OPEN-REVISION/README.md) | JD-100–JD-104 |
| 完成 | JD-107 | 迁移模型/格式/渲染相关测试并建立最小视觉基线 | 329 个静态 ID 与 CLI、control、MCP 注册表逐项核对，独立 PPTX 结构与输出 PNG 像素复验通过。[证据](evidence/R1-VIEWER-AUDIT/README.md) | JD-105、JD-106 |
| 完成 | JD-108 | R1 桌面包和真实文件查看验收 | 移位 macOS Release 包通过打开、翻页、缩放、取消、坏文件与 CLI 独立读回。[证据](evidence/R1-VIEWER-AUDIT/README.md#jd-108-当次查看包) | JD-107 |


R1 原 Windows 查看包及视觉基线见 [R1 记录](evidence/R1/README.md)。JD-104 的运行中取消、迟到请求和修订保留，以及 JD-106 的包内查询、渲染和共享命令注册表已从 macOS Release 复验。[文件打开复验](evidence/R1-OPEN-REVISION/README.md)

JD-107 已从新的移位包核对 329 条静态 ID、实际协议注册表和独立 PNG，核对脚本接入 CI。JD-108 从同一包完成实际查看与错误路径验收。逐命令的功能与 UI 验收由 JD-509 跟踪。[命令与查看证据](evidence/R1-VIEWER-AUDIT/README.md)

## R2 基础编辑与文件闭环

| 状态 | ID | 任务与交付 | 完成条件 | 前置 |
| --- | --- | --- | --- | --- |
| 完成 | JD-200 | 将 Session 的内存编辑与 IO/恢复/导出编排拆到 engine、shell、platform | 锁定引擎闭包隔离、精确文件级 IO 门禁与同包 R2 命令／恢复复验通过。[证据](evidence/R1-VIEWER-AUDIT/README.md#jd-200-引擎与-io-边界) | R1 |
| 完成 | JD-201 | 定义 EditorSnapshot、选择/命令状态、单一提交入口和后台版本协议 | macOS 三窗口共享编辑、撤销及保存，选页和缩放独立；控制端读取同一修订，过期后台结果已实测拒绝。[证据](evidence/R2-SHARED-DOCUMENT/README.md) | JD-200 |
| 完成 | JD-202 | 选择、框选、多选、命中、坐标转换、指针捕获与手势取消 | macOS 1× 与 2× HiDPI 实际窗口通过多档缩放、旋转、框选、窗口外捕获及 Esc／失焦取消。拖动只提交一次，单步撤销／重做恢复几何。[2× 证据](evidence/R2-POINTER/README.md#hidpi-2x-复验) | JD-201 |
| 完成 | JD-203 | 新建文稿/页面、插入基础形状、移动/缩放/旋转、删除、复制和图层 | macOS Release 桌面操作修改真实模型，选择、对象 ID、层级及场景同步。[证据](evidence/R2-POINTER/README.md#jd-203-基础编辑) | JD-202 |
| 完成 | JD-204 | 保持 undo/redo、事务合并、ID 与失败原子性 | 一次手势单次撤销；失败不污染历史；撤销后 UI 字段与 dirty 正确 | JD-200、JD-203 |
| 完成 | JD-205 | 定义并实现新 .joydeck 主版本、能力声明和受限 writer/reader | 新格式自己往返；旧读取器明确拒绝；未知必需特性不可覆盖；不是简单改后缀 | JD-102、JD-200 |
| 完成 | JD-206 | 复用保存指纹/原子写/另存、关闭提示和保存期间继续编辑语义 | 并发保存只发布一份，替换失败和外部改动保留原件；后续编辑仍 dirty；macOS 关闭取消和另存读回已实测。[证据](evidence/R2-SAVE-PUBLICATION/README.md) | JD-205 |
| 完成 | JD-207 | 复用恢复日志、恢复列表、崩溃后重开与坏记录隔离 | 强制终止后的受控恢复场景可重现；未来版本/坏恢复文件不破坏有效文件 | JD-206 |
| 完成 | JD-208 | 接入常用 Ribbon、菜单、快捷键、状态栏和命令 enabled | macOS 原生菜单、Ribbon、快捷键和状态栏与引擎预检对齐，CLI 逐步核对模型和历史。[证据](evidence/R2-COMMAND-STATE/README.md) | JD-201–JD-204 |
| 完成 | JD-209 | R2 编辑器开发包 | macOS Release 同一包通过新建、插入、拖动、保存、重开、撤销／重做和强制终止恢复，实际窗口与 CLI 独立读回一致。[证据](evidence/R2-EDITOR-PACKAGE/README.md) | JD-204–JD-208 |

R2 的 Windows 基础编辑切片见 [R2 记录](evidence/R2/README.md)。JD-204/205/207 在纯命令、v2 和恢复范围内完成。完整命令语义、复杂路径、完整菜单及跨平台验收按任务继续跟踪。PPTX writer 对编辑做独立读回验证，v2 项目可保存更广的编辑内容。

JD-201 随后完成。共享文稿、独立视图、过期结果和包内读回已用当次 macOS ARM64 Release 验证。[多窗口实测](evidence/R2-SHARED-DOCUMENT/README.md)

## R3 文字输入与表格

| 状态 | ID | 任务与交付 | 完成条件 | 前置 |
| --- | --- | --- | --- | --- |
| 完成 | JD-300 | 迁移统一文字布局、bidi、换行、autofit、段落和 cluster 数据 | macOS 编辑、CPU/GPUI 静态显示与 PDF 独立读回复验通过，混排尾部、动态字段、组合缩放和链接保留。[证据](evidence/R3-SHARED-LAYOUT/README.md) | R2 |
| 完成 | JD-301 | 字体环境、字节/face/variation、替代报告与缓存键 | macOS Release 验证同名字体冲突、替代 face、文件热替换后的 GPUI／CPU／缩略图／原位布局刷新与字体搜索，回归覆盖 TTC、可变轴和缺字。[证据](evidence/R3-FONT-ENVIRONMENT/README.md) | JD-101、JD-300 |
| 完成 | JD-302 | 原位文字绘制、caret、选择区、命中、滚动和旋转文本适配 | macOS Release 实测旋转、竖排、单元格、缩放滚动和 PPTX 回读。1×/2× 坐标回归通过，2× 实屏按平台继续复验。[证据](evidence/R3-TRANSFORMED-TEXT/README.md) | JD-300、JD-301 |
| 完成 | JD-303 | 适配 EntityInputHandler、UTF-16/UTF-8/cluster 范围与 surrounding text | macOS Release 实测非 BMP、组合字素、ZWJ 删除替换及两处真实拼音候选，组合选词单次提交并保存读回。[证据](evidence/R3-NATIVE-UNICODE/README.md) | JD-302 |
| 完成 | JD-304 | 系统 IME 提交、取消、重复事件、切页、失焦和撤销 | macOS Release 实测系统简体拼音与 ABC 重音组合。选词单次提交，切页和失焦保留原文，崩溃恢复只读回已提交修订。[证据](evidence/R3-IME-LIFECYCLE/README.md) | JD-303 |
| 进行中 | JD-305 | 字符/段落格式、列表、字段、超链接、竖排/分栏等文字能力的 UI | 逐项迁移命令，验证源内容、格式、撤销和持久化。macOS 已实测布局、链接编辑与动态字段。[macOS 实测](../joyoffice/validation/20261228-macos/README.md)补验局部及表格格式刷、重置、大小写与 PowerPoint 读回。Windows 已实屏插入固定日期及页内链接显示文字，并单步撤销。相同语料的 PPTX 保留另存与重开通过自动回归。清除字符格式已修复语义属性丢失，撤销与保存回归见[证据](evidence/R3-CLEAR-CHARACTER-FORMAT/README.md)。页眉／自动日期摘要读回与逐页页脚保留写回已补回归，[页脚基础证据](evidence/R3-FOOTER-IMPORT/README.md)。已增加批量更新已有普通页脚文字的引擎命令，保留页内样式、无页脚页并支持单步撤销，[范围与验证](evidence/R3-EXISTING-FOOTER-COMMAND/README.md)。已补已有页脚混合状态与覆盖数只读查询，[UI 前置校验](evidence/R3-FOOTER-PREFLIGHT/README.md)。版式／母版的显式页脚开关已加入模型并覆盖本机与 PPTX 往返，[可见性元数据证据](evidence/R3-FOOTER-VISIBILITY/README.md)。已实现严格预检的当前页与全部缺失页补建命令及原子拒绝／撤销／PPTX 往返，[保守补建证据](evidence/R3-FOOTER-INSERTION/README.md)。Windows 插入功能区已实测三种页脚事务、撤销与 PPTX 另存，[本机验收](../joyoffice/validation/20261109-v012/README.md#p1)。清空全稿已有页脚文字、取消、撤销重做与 PPTX 持久化已在 Windows 复验，[P1 续验](../joyoffice/validation/20261109-p1-followup/README.md)。[UOS 25 制表位、字距、高亮、双栏和 WPS 另存](../joyoffice/validation/20261227-desktop/README.md) 已验证。[Windows 实测](../joyoffice/validation/20261229-joydeck/README.md)已验证多栏制表位、普通页脚隐式继承及可逆显示。复杂模板、日期和页码开关及其余格式仍开放。[当前状态](STATUS.md) · [动态字段](evidence/R3-TEXT-FIELDS/README.md) | JD-300–JD-304 |
| 完成 | JD-306 | 表格插入、行列/合并、样式、单元格选择/文字/键盘导航 | macOS Release 实测插入、行列增删、矩形选区、合并／拆分、样式／底色、系统拼音、Tab／Shift+Tab 和两种格式保存重开。无效尺寸与合并覆盖格有边界复验。[证据](evidence/R3-TABLE-QUALIFICATION/README.md) | JD-304 |
| 进行中 | JD-307 | 纯文本、图片、对象与富剪贴板平台适配 | macOS 已复验纯文本、内部富文字、外部 PNG、基础对象跨文稿和单步撤销，修复 PPTX 图片部件重复。已修复跨文稿页内链接误绑定，同文稿双窗口保留链接，跨文稿保留文字、样式和网页链接。macOS 已实测外部 HTML／RTF 字符格式、链接、单步撤销及保存重开。已修复 Word RTF 字体代码页解码。[macOS 实测](../joyoffice/validation/20261228-macos/README.md)覆盖 Word 和 Safari、文本框与单元格原位粘贴、RTF 纯隐藏终止回退及混合隐藏表格 TSV 拒绝。Windows 已验证从 Microsoft Word 向画布粘贴粗体、颜色与斜体、撤销重做及 PowerPoint 重开，[P1 续验](../joyoffice/validation/20261109-p1-followup/README.md)。Windows 原位与表格、物理 Linux 和 Wayland、富文字图片资源和完整 Office 对象交换继续开放。[基础剪贴板](evidence/R3-CLIPBOARD/README.md) · [链接范围](evidence/R3-CLIPBOARD-LINKS/README.md) · [外部富文本](evidence/R3-EXTERNAL-RICH/README.md) | JD-201、JD-303 |
| 已实现待验收 | JD-308 | 焦点、快捷键优先级、表单草稿同步与输入实体唯一性 | 备注/高级表单同时显示无重复 a11y 节点；同步不递归执行文档命令。已修复原始按键回调忽略字符输入优先标记的问题，分流回归与 Linux 编译通过。[macOS 实测](../joyoffice/validation/20261228-macos/README.md)覆盖粘贴、撤销重做和 Esc，物理键盘和完整焦点矩阵仍待验收。[按键优先级](evidence/R3-KEYBOARD-PRIORITY/README.md)。[Windows 实测](../joyoffice/validation/20261229-joydeck/README.md)Ctrl+Z/Y/S、Esc 和放映推进已补验。[网格回焦](evidence/R8-GRID-FOCUS/README.md)通过 Windows UIA 的 8 步检查和[中文 NVDA](evidence/R8-NVDA-MEDIA/README.md)的 12 条朗读核验。 | JD-304、JD-305 |
| 已实现待验收 | JD-309 | R3 包与文字/表格系统输入回归 | 原位文字、备注、表格的提交/取消/undo/redo/保存重开和截图通过 | JD-305–JD-308 |

R3 本轮交付水平未旋转文字/单元格与备注的基础输入切片，复用同一 CPU 排版并接入原生 EntityInputHandler。最终 release 已完成此基础范围的 Windows 桌面验收：标题/单元格/备注真实系统拼音、组合取消/单步 undo/redo、富文字和 TSV 剪贴板、Tab/Shift+Tab、PPTX/v2 保存重开和独立公开格式读取均通过。全部格式入口、图片/跨文稿对象剪贴板、表格/备注焦点竞争及跨平台验收仍保留。JD-301 的文件字体监测与身份复验见 [字体环境证据](evidence/R3-FONT-ENVIRONMENT/README.md)。JD-302 的旋转、竖排和插入点滚动见 [原位编辑证据](evidence/R3-TRANSFORMED-TEXT/README.md)。JD-303 的原生 Unicode、候选坐标与事务见 [输入证据](evidence/R3-NATIVE-UNICODE/README.md)。JD-304 的 macOS 原位切页、失焦、组合与恢复见 [生命周期证据](evidence/R3-IME-LIFECYCLE/README.md)。基础切片见 [R3 记录](evidence/R3/README.md)。

## R4 GPUI 场景与实际性能

| 状态 | ID | 任务与交付 | 完成条件 | 前置 |
| --- | --- | --- | --- | --- |
| 进行中 | JD-400 | 从解析/布局抽取后端中立场景，与 CPU 参考实现分离 | 场景含坐标、裁剪、路径、图像、文字位置/原文映射；无 GPUI 类型泄漏 | R3 |
| 进行中 | JD-401 | 复用旧 scene_canvas 的路径/图像缓存、释放和统计方法 | 适配新 Scene；对象 revision/scale/DPI/资源变化失效正确；无旧模型并行编辑 | JD-400 |
| 进行中 | JD-402 | GPUI 原生路径、填充/描边、图像、裁剪与组合变换 | 同样例 CPU 对照；透明度、孔洞、旋转和嵌套组不丢失 | JD-401 |
| 进行中 | JD-403 | 验证 GPUI 字形身份，接入定位 glyph 或遮罩/轮廓消费者 | 字节/face 可证明对应；不二次整形改变布局；caret 与屏幕一致 | JD-301、JD-402 |
| 进行中 | JD-404 | 复杂渐变、滤镜、透明组、3D/特殊效果的局部 fallback | 可报告对象与原因，保持组合语义和正确区域；有界缓存与像素预算 | JD-402、JD-403 |
| 进行中 | JD-405 | 脏对象/区域更新、分层缓存、缩略图预取和可见范围调度 | 拖动无需反复光栅整页；无关页面/对象命中缓存；后台有背压 | JD-401–JD-404 |
| 进行中 | JD-406 | glyph/image/path 缓存内存预算、LRU 和窗口关闭清理 | 缩放/切页/连续开关文件后不持续增长；GPU 资源真实释放 | JD-405 |
| 进行中 | JD-407 | CPU/GPUI/PDF 布局及像素对照工具和错误定位 | 阈值区分抗锯齿和几何差异；失败能定位对象/字体/后端；不全局放宽阈值 | JD-400–JD-406 |
| 进行中 | JD-408 | release 实际呈现/延迟测量，完成固定规模性能对比 | 硬件/驱动/字体/hash 与 p50/p95/p99、上传量、光栅量、RSS 一起记录；不把 draw 当呈现 | JD-407 |
| 进行中 | JD-409 | R4 默认 GPUI 场景包与 CPU 对照开关 | 桌面同文稿可比对，两条路径内容一致；性能目标与未覆盖效果有真实结果 | JD-408 |

R4 本轮提供 GPUI 默认场景和 CPU 对照、对象几何/背景/纹理缓存、精确字形轮廓与有界回退、CLI 与桌面准备/提交对照。原生组合/全部效果、原生字形身份对照、PDF 对照及实际呈现延迟验收仍未收口；详见 [R4/R5 记录](evidence/R4-R5/README.md)。

## R5 完整内容与设计工作区

| 状态 | ID | 任务与交付 | 完成条件 | 前置 |
| --- | --- | --- | --- | --- |
| 进行中 | JD-500 | 母版、布局、占位符继承、主题色/字体/效果和文稿尺寸 | 预览使用真实场景；局部覆盖/继承/撤销/PPTX 语义有回归 | R4 |
| 进行中 | JD-501 | 自由路径、调整手柄、连接符、组/取消组、布尔几何和对齐分布 | 同几何用于绘制/命中；连接、组内变换和撤销正确；合并已有 vendor 几何 | JD-202、JD-402 |
| 进行中 | JD-502 | 图片插入/裁剪/校正/替换/透明及 SVG/EMF/WMF 可支持子集 | 不支持项有定位报告；资源去重/替换/跨文稿依赖不会丢失 | JD-400、JD-404 |
| 进行中 | JD-503 | 图表、嵌入数据工作簿、样式与编辑入口 | 公开图表数据和关系读写；工作簿独立预算；保存重开不靠私有快照证明。[Windows 实测](../joyoffice/validation/20261229-joydeck/README.md)新增三种图表及小型数据网格，已核对公开缓存与嵌入工作簿。[经典样式 1–48](evidence/R5-CHART-STYLES/README.md)已接入。[快速布局](evidence/R5-QUICK-LAYOUT/README.md)覆盖三类图表共 23 项，[现代样式](evidence/R5-MODERN-STYLES/README.md)支持 4 个编号与 3 组配色。[组合实测](../joyoffice/validation/20261229-joydeck-layout/README.md)覆盖新建和重开。仍缺其余样式、复杂布局、完整 Excel 编辑。 | JD-400、JD-102 |
| 进行中 | JD-504 | SmartArt/图示、复杂形状、图案/效果和其它内容面板 | 按命令清单覆盖支持能力；超出范围保留数据与明确状态 | JD-501–JD-503 |
| 进行中 | JD-505 | 页面排序、多页拖动、节、复用幻灯片、多文稿复制和模板 | [排序、隐藏、节和模板已有入口](evidence/R9-UI2/README.md)。继续核对 ID/资源/母版映射、组操作单次事务与预览虚拟化 | JD-201、JD-500 |
| 进行中 | JD-506 | 备注、评论、审阅、比较/逐对象接受与跨文稿依赖 | 复用旧 JoyDeck 已支持行为；冲突拒绝/单事务撤销；私密备注不外泄到非指定输出。相同页 ID 集合重排后的对象接受与撤销通过回归。[证据](evidence/R9-FILE-COMPAT/README.md) | JD-200、JD-505 |
| 进行中 | JD-507 | 查找替换、语言/校对、辅助功能检查、属性/元数据与其它编辑命令 | 按 329 条清单检查 UI/CLI；保留上游原有明确功能限制 | JD-305 |
| 进行中 | JD-508 | 完整上下文 Ribbon、图库、对话框、面板与命令搜索 | 先登记原 egui 所有入口再迁移；无“按钮可点但空成功”；窗口窄化可用。[Windows 实测](../joyoffice/validation/20261229-joydeck/README.md)插入图表、自动切至图表设计、数据网格和空占位提示遮挡已复验。[音视频插入](evidence/R5-INSERT-MEDIA/README.md)已接入本地文件。[实窗](../joyoffice/validation/20261229-joydeck-layout/README.md)已验快速布局、现代样式图库与自定义路径。SmartArt、公式及截图仍按 UI-PARITY 跟踪。 | JD-500–JD-507 |
| 进行中 | JD-509 | 复用旧产品语料和上游行为测试，逐条核对命令覆盖 | 每条命令有 UI/仅无界面/不适用的明确归类与回归；缺项有任务归属 | JD-508 |
| 进行中 | JD-510 | R5 复杂内容与设计包 | 在真实窗口完成母版、图片、图表、图示、排序、审阅及撤销/重开场景 | JD-509 |

R5 本轮提供母版背景/主题/已有版式/尺寸、位图插入替换与裁剪调整、常见分类图表标题/数值/类型及配套公开工作簿、形状/渐变、元数据、标签工具区和属性侧栏。仍缺完整母版对象、SmartArt、跨文稿/排序/审阅及完整命令覆盖，未把整阶段标为完成。

2026-12-12 JD-500 增加当前母版及版式命名、背景继承、版式图形可见性和占位符几何应用与重置。三页 PPTX 回归覆盖局部覆盖与撤销。完整母版对象编辑仍开放。[本轮范围和验证](STATUS.md)

## R6 兼容文件与输出

R6 的预算、原件保护和新 schema 已在 R1/R2 实施。这里收口旧数据迁移、完整公共格式交换和输出。

| 状态 | ID | 任务与交付 | 完成条件 | 前置 |
| --- | --- | --- | --- | --- |
| 进行中 | JD-600 | .joydeck schema 1.0–1.11 的 legacy DTO、能力检查与一次性转换 | 覆盖资源/source/主题/备注/表格/图表/动画/审阅和 ID；未知/未来必需特性不静默丢失 | R5、JD-205 |
| 进行中 | JD-601 | .deckcraft 与历史原生输入导入、媒体/图表 sidecar 映射 | 同一上游文件独立读回比对；原件保留；另存新格式并可重开 | JD-600 |
| 进行中 | JD-602 | PPTX 保留写回与新建导出两条路径，兼容/损失报告 | 未知 XML、关系与部件保留。正文与链接同改时重绑新增链接关系并保留未改运行节点，遇到无法保真的改动拒绝。固定日期和新链接的保留另存及重开已有回归。保留形状树组属性和扩展位置，PowerPoint 实测打开新的三页产物。[P1 续验](../joyoffice/validation/20261109-p1-followup/README.md) · [当前状态](STATUS.md) | JD-102、JD-500–JD-507 |
| 进行中 | JD-603 | 接入共享 DrawingML 适用部分并收口格式分层 | 已接入几何公式、椭圆弧与 sRGB。继续核对默认值、单位和往返契约。[核对记录](../joyoffice/GAP-BACKLOG-20261225.md) | JD-602 |
| 已实现待验收 | JD-604 | PDF 后端与统一场景对齐、字体子集、文本/链接、备注/讲义 | Krilla 0.8.2 已统一。[独立检查](../joyoffice/validation/20261227-desktop/README.md) 覆盖 19 页、56 个链接、Unicode 提取、嵌入子集和 PNG 场景对照；[macOS 三种版式独立读回](../joyoffice/validation/20261227-macos/pdf-check.json)通过。统一场景前置仍在进行 | JD-400、JD-003 |
| 进行中 | JD-605 | PNG/JPEG、动画 GIF、提纲及已支持文本输出 | 页范围、尺寸、透明/背景、时序和错误路径可验证。GIF 分配整百分之一秒帧延时，图片导出拒绝重复页，已独立解码复验。桌面和 CLI 同参数核对继续开放。[P2 验证](../joyoffice/validation/20261106-p2/README.md) | JD-604 |
| 进行中 | JD-606 | 打印内容与平台打印对话框，取消/失败/缺 helper 行为 | 每平台独立验证；取消无文件/文档副作用；未支持平台明确报告 | JD-604 |
| 进行中 | JD-607 | 原生格式未来版本、缺资源/损坏/未知字段与保存冲突故障矩阵 | 保留/只读/拒绝有契约，旧读取器拒绝新能力，压缩/XML/图片预算均生效。[UOS 原生包故障矩阵](../joyoffice/validation/20261227-desktop/README.md) 已拒绝缺失资源和伪装模型，富文字小栈重开与两代正式程序图表往返通过，逐个缺失五个嵌入部件均拒绝且原件不变。[历史栈保护样例](evidence/R3-EXTERNAL-RICH/README.md)在当前 macOS Debug 后台重开通过。已保护缺失和空媒体。[macOS 实测](../joyoffice/validation/20261228-macos/README.md)含 11 组格式注入、保存冲突和新进程读回。继续验证资源预算及其他损坏组合。 | JD-600–JD-606 |
| 进行中 | JD-608 | 公开文件交换和旧新应用对照语料 | 自建／获授权语料登记；PowerPoint 已独立打开页脚清空与 Office 富文本样本。[macOS 补验](../joyoffice/validation/20261228-macos/README.md)含 PowerPoint 再保存及 WPS、Keynote 打开格式刷和表格粘贴样本。其他外部阅读器和旧版交换继续覆盖。[P1 续验](../joyoffice/validation/20261109-p1-followup/README.md) | JD-607 |
| 进行中 | JD-609 | R6 文件迁移与输出包 | 旧 .joydeck 另存、PPTX 保留/新建、PDF/图片/讲义和打印场景有证据 | JD-608 |

R6 当前切片：1.0–1.11 私有 DTO 能力检查/基础迁移和原件附件、PPTX 保留/再生副本、官方 Krilla PDF 可检索字形/链接/书签/备注/讲义、PNG/JPEG/GIF/提纲/RTF、Windows 打印对话框。旧媒体/审阅/放映链接迁移、完整格式保真和多平台打印仍待完成。见 [R6/R7 验证](evidence/R6-R7/README.md)。

## R7 放映媒体与自动化

2026-11-13 推进 JD-700/701/703/704/708 与 JD-804 的放映 DPI 切片：实际像素目标、过时结果拒绝、媒体静态底图缓存、常见矩形合成优化及 Windows 全屏 DPI 重算已落地。982 项产品测试通过，Windows 原生窗口验证清晰度、系统缩放、动画终态和媒体暂停/定位/继续。完整物理多屏、其它平台与所有动画/媒体性能仍开放，父任务状态和计数不变。[实现与验证](evidence/R7-HIDPI/README.md)

| 状态 | ID | 任务与交付 | 完成条件 | 前置 |
| --- | --- | --- | --- | --- |
| 进行中 | JD-700 | 复用放映窗口、演示者视图、页导航/隐藏页/自定义放映 | 独立视图共享文稿；Esc/焦点切换/退出状态可恢复 | R6 |
| 进行中 | JD-701 | 迁移转场、Morph、对象/段落动画、路径与触发顺序 | CPU/GPUI/预览/放映的相同时刻状态一致；不因 UI 时钟漂移改变语义。[Windows 实测](../joyoffice/validation/20261229-joydeck/README.md)逐段淡入和三种预设路径已验证。[切换声音](../joyoffice/validation/20261229-joydeck-media/README.md)已验嵌入、循环、停止、清除和应用全部。[自定义路径](evidence/R7-FREE-PATH/README.md)已支持单选对象点击或拖绘、回退、取消、重绘和撤销。[三款应用放映](../joyoffice/validation/20261229-joydeck-layout/README.md)已核对手绘折线终点。贝塞尔控点、反向转场及跨平台逐帧一致性仍开放。 | JD-700 |
| 进行中 | JD-702 | 墨迹、激光笔、排练计时、缩放、黑白屏和放映快捷键 | 真实窗口操作；临时放映状态不误写正文；必要持久化有单独命令 | JD-700 |
| 进行中 | JD-703 | 隔离媒体解码/容器能力、异步 probe、音频设备与输出 | 解码不阻塞 UI；取消、损坏媒体、资源上限与设备变化有行为 | JD-101、JD-200 |
| 进行中 | JD-704 | 接入视频纹理、音视频时钟、暂停/seek/裁剪和同步 | release 实际播放/录屏或独立帧验证；无音轨、无设备和热插拔可诊断。[WAV 和 MP4](../joyoffice/validation/20261229-joydeck-media/README.md)已验 PowerPoint 播放暂停、WPS 实窗进度。[原生后端](evidence/R8-NVDA-MEDIA/README.md)增加视频重开与切换声循环测试。[Windows 实测](../joyoffice/validation/20261229-joydeck-layout/README.md)核对静音和恢复时的输出电平。实体外放、剪辑、热插拔和其他平台真机待验。 | JD-701、JD-703 |
| 进行中 | JD-705 | 保留现有静态 MP4/标题 VTT 与其它已声明媒体输出 | 依赖/helper 可分发；独立解码验证；备注不自动进入字幕；macOS ARM64 静态 MP4 已独立解码验证。[本机证据](../joyoffice/validation/20261105-macos-video/README.md) | JD-703 |
| 进行中 | JD-706 | CLI 批处理、JSON control、MCP 适配统一 shell，兼容旧 JoyDeck 行为 | 参数/修订检查、文件根限制、无界面执行和命令语义一致；协议有版本说明。旧批次索引和迁移表格 ID 已复验。[证据](evidence/R9-FILE-COMPAT/README.md) | JD-200、JD-509 |
| 已实现待验收 | JD-707 | 自动化异步 jobs、进度、取消、错误与连接生命周期 | [三轮 MCP 实测与桌面调度器回归](../joyoffice/validation/20261227-desktop/README.md) 已覆盖关闭、替换、迟到结果、断连清理、失败和重放。旧作业不可跨桌面文稿访问。完整旧协议兼容仍按 JD-706 跟踪。[控制协议](CONTROL.md) | JD-706 |
| 进行中 | JD-708 | 多屏/DPI/睡眠恢复/设备变化与自动化驱动回归 | 平台/设备矩阵逐项记录；单窗口测试不代替真实双屏验收 | JD-704、JD-707 |
| 进行中 | JD-709 | R7 放映和自动化开发包 | 全屏/演示者、动画/媒体、CLI/MCP/control 端到端有当次产物证据 | JD-705、JD-708 |

R7 当前切片：独立观众/演示者窗口、已有动画/触发/转场采样、临时墨迹/激光/黑白/暂停、Windows 本地嵌入片段、静态 MP4/标题 VTT、独立无界面 control/MCP 和有界异步导出。完整动画编辑/反向转场、多屏/设备/音画同步、排练持久化、附着桌面的控制仍待完成，不标记整阶段完成。

2026-12-12 JD-701 增加九种对象动画、同组移序、开始方式、延迟、时长和对象触发编辑。已验证触发播放、两种格式保存重开及无法保留的原始时序拒绝写回。段落和路径创作、跨平台完整放映验收仍开放。[本轮范围和验证](STATUS.md)

## R8 跨平台稳定性与可分发开发包

| 状态 | ID | 任务与交付 | 完成条件 | 前置 |
| --- | --- | --- | --- | --- |
| 进行中 | JD-800 | Windows MSVC 工程、字体/文件/对话框、默认栈、打包和 a11y 回归 | 保留默认栈启动所有布局；真实激活 a11y；中文空格路径与仓库外运行 | R7 |
| 完成 | JD-801 | macOS Metal、菜单/文件事件、App 资源与应用生命周期 | 正常发布构建与开发 runtime_shaders 分开验证；实际 App 移位启动。[首次本机验证](../joyoffice/validation/20261104-macos/README.md) · [系统文件打开与菜单补验](../joyoffice/validation/20261105-macos-open/README.md) · [原生对话框补验](../joyoffice/validation/20261105-macos-desktop/README.md#原生文件对话框) | R7 |
| 进行中 | JD-802 | Linux Wayland/X11、字体与图形后端诊断、桌面集成 | 2026-12-15 UOS 25 X11／DDE `0.5.0`（`24df66ea`）已复验搜狗中文输入、DDE 原生另存、冲突另存默认 `.pptx`、`updates.conf` 持久化、Release `.deb`/`.tar.gz` 仓库外启动联网检查、`RADV GFX1150` Vulkan 925 帧离屏（两档）与 `cube/l`、`orbit/u` 实窗转场读回。Wayland、完整 IME／读屏／DPI 及其余桌面组合继续开放。[2026-12-15 证据](../joyoffice/validation/20261215-v050-uos/README.md) · [2026-11-27 证据](../joyoffice/validation/20261127-uos-native-refactor/README.md) | R7 |
| 进行中 | JD-803 | ARM64 等架构、UOS/麒麟/LoongArch 构建及无界面验证 | 2026-12-15 UOS 25 x86_64 真机 `0.5.0`（`24df66ea` + `097f0669`）Debug／Release 构建、1,154 项产品检查、`scripts/check_gates.py`、无界面闭包与 R1/R2 CLI 已复验；`PIL`/`python-pptx` 缺失导致 `verify-r6-r7.py` 未跑；UOS 20（`glibc 2.28`）、ARM64、LoongArch、麒麟及其他硬件继续分别标注。[UOS 证据](../joyoffice/validation/20261215-v050-uos/README.md) | JD-802 |
| 进行中 | JD-804 | 键盘全流程、本地化、对比度、读屏、焦点与高 DPI | 窄窗口/高 DPI 无关键控件不可达；系统 IME 和读屏有平台记录。[macOS arm64 实测](../joyoffice/validation/20261227-macos/README.md)覆盖系统拼音、深色窄窗和六个上下文页，读屏与多 DPI 未验。[Windows 实测](../joyoffice/validation/20261229-joydeck/README.md)930 × 760 深色图表网格可录入和更正数值，[系统 UIA](evidence/R8-GRID-FOCUS/README.md)已验单一焦点、正反导航及退出回焦，窗口工具仍报告备注。[中文 NVDA](evidence/R8-NVDA-MEDIA/README.md)已验网格导航、Esc、Enter 和应用回焦。「编辑数据」鼠标重复提示已修复。其他读屏器与完整键盘矩阵仍待验。 | JD-800–JD-802 |
| 进行中 | JD-805 | 解析/保存/恢复/后台任务的故障注入与长时间编辑压力 | Windows 复跑检查点进程终止、恢复副本读回和源文稿校验。其余取消／失败组合和长时间压力继续开放。[P2 验证](../joyoffice/validation/20261106-p2/README.md) | JD-607、JD-707 |
| 进行中 | JD-806 | 三平台性能、字体、显存/内存和大型文稿资格化 | [macOS arm64 实测](../joyoffice/validation/20261227-macos/README.md)已记录固定发布版场景的显示时间；[UOS 25 首轮实测](../joyoffice/validation/20261227-061-uos/README.md) 已覆盖固定 Release 场景的 X Present 与进程内存，[修正采样后两轮复验](../joyoffice/validation/20261227-desktop/README.md) 已通过。其余平台、字体、内存、显存、负载和大型文稿仍待核查 | JD-408、JD-800–JD-802 |
| 进行中 | JD-807 | 统一开发包、图标/资源、关联/卸载、许可/SBOM/hash 与诊断 | 2026-11-27 Windows 开发包已按 ZIP 校验 1,975 个成员和 491 项 SPDX 依赖。两项标准正文及声明指纹通过核对，精确上游许可正文继续追溯。macOS arm64、Linux x64／arm64 已更新源树依赖清单，实际包与设备状态单列。[阶段 5 核查](../joyoffice/validation/20261127-craft-stage5-deck/README.md) · [历史完整性校验](evidence/R9-LICENSE-INTEGRITY/README.md) | JD-800–JD-803 |
| 进行中 | JD-808 | 版本、joydeck-v* 发布路由、签名/公证/升级回退流程 | 未签名开发包可交付；正式发行资格单独记录；有实际回退演练 | JD-807 |
| 进行中 | JD-809 | R8 平台开发包与资格化报告 | 已实测平台可复现构建/启动；未覆盖平台和硬件条件准确登记 | JD-804–JD-808 |

R8 当前推进 Windows 编辑器与可搬移开发包切片，并纠正工程面板 UI：以本机 DeckCraft 为主参照、PowerPoint 为中文流程参照，重做原生 Ribbon/文件/缩略图/备注/视图，补齐基础格式、选择手柄和基础对象/系统图片剪贴板。完整视觉/功能一致仍未达成；逐项差距见 [UI 对照](UI-PARITY.md)，当次包与验证见 [R8 记录](evidence/R8/README.md)。macOS 与 UOS X11 的限定场景已有记录；Wayland、ARM／其他信创架构、完整高 DPI／读屏／长时性能、正式签名安装和升级仍未实测，不标记整阶段完成。

## R9 JoyOffice 整合替换

2026-11-03：用户授权先把当前 0.8.0 可运行切片迁入 JoyOffice，继续开发也移到该仓库。备份、模块/锁/公共库和工程门禁已落地；三产品包、最终 Windows 原生与本机 3,573 项联合回归已通过。PR #120 的 21 项 CI 与最终工程替换合入已完成（main 3691d4d）；整体旧功能/命令兼容仍开放，消费者不提前标完整验收。逐项证据见 [R9 验证](evidence/R9/README.md) 和 [继续开发交接](../joyoffice/JOYDECK-R9-HANDOFF.md)。

| 状态 | ID | 任务与交付 | 完成条件 | 前置 |
| --- | --- | --- | --- | --- |
| 完成 | JD-900 | 固定整合时最新 JoyOffice main 与旧 JoyDeck 回退基线 | 旧源码、文件/协议/功能矩阵与可运行包可追溯；保留用户现有修改 | R8 |
| 完成 | JD-901 | 在独立分支/worktree 合入目标目录，替换旧产品实现 | 单一 apps/joydeck 和相关 crate；不留下另一个长期可编辑模型或绝对路径依赖 | JD-900 |
| 完成 | JD-902 | 公共库快照回接宿主，合并必要公共 UI/OPC 增量 | 仓库只有一套公共实现；所有使用方 API/行为得到验证 | JD-901 |
| 完成 | JD-903 | 合并 workspace/根 Cargo.lock、feature 与工具链 | GPUI 单一基线；版本/来源/checksum 可审计；无 egui 闭包；无整体无关升级 | JD-902 |
| 完成 | JD-904 | 更新产品工具、layers/IO/panic、provenance、文档/许可和 CI | 新增 crate/IO 均登记；不放宽为目录级忽略；独立产品版本/标签保持 | JD-903 |
| 已实现待验收 | JD-905 | Deck 全量、Word/Sheet 使用方与联合 feature 回归 | 三产品分别 build/check/test/package；CLI 闭包无 GPUI；合并 CI 通过。本机三产品验证已完成。Windows v0.1.2 的产品检查与联合功能组合已复跑，合并 CI 和同提交的完整打包仍待验。[P1 续验](../joyoffice/validation/20261109-p1-followup/README.md#自动验证) · [证据](evidence/R9-WORKSPACE/README.md) | JD-904 |
| 进行中 | JD-906 | 旧文件、旧自动化、完整命令矩阵及现有 JoyDeck 功能无回退验收 | 所有迁移范围内未延期项完成；延期逐项有归属；用户文稿无静默损失。2026-12-29 [命令矩阵](COMMANDS.csv)更新 11 条，其中新增归类 9 条，329 条中仍有 213 条待分类。 | JD-600、JD-706、JD-905 |
| 已实现待验收 | JD-907 | 新宿主包、仓库外运行、回退演练和新状态文档 | Windows 候选包与旧包已校验，仓库外 CLI 回退与切回通过，候选桌面复制和撤销通过。旧版实屏和依赖 JD-906 的完整矩阵继续开放。[P2 包验证](../joyoffice/validation/20261106-p2/README.md#joydeck-windows-开发包) | JD-906 |
| 完成 | JD-908 | 按 JoyOffice 仓库规则完成 PR/CI/替换交付 | 最终来源和版本清楚，公共库与锁文件唯一，验收及剩余项可追溯 | JD-907 |

R9-UI1：继续 JD-208/305/308/508/706/906，增加可搜索字体、独立字号/颜色菜单、字号步进和新 schema 下的 command.validate、document.undo/redo。此切片不关闭完整 UI 或旧协议兼容任务。参照、实际包与验证范围见 [切片记录](evidence/R9-UI1/README.md)。

R9-UI2：推进 JD-208/301–305/308/501/504–506/508/600/602/706/804/906 的格式、工作区、迁移与控制增量。支持范围、自动验证、实际包和未覆盖项逐项登记于 [R9-UI2](evidence/R9-UI2/README.md)；完整旧 schema 和全部图库／母版／复杂内容仍不满足父任务完成条件，任务状态与 98 项计数不变。PR #119 的 runner 修复已在 20 项 CI 全绿后合入 main，非桌面平台验收。Windows GUI 发现的格式提交／双击抖动／模板／UIA 关闭竞态／跨窗口主题已修复并按实际包登记复验；联合 3,596 通过、Deck 894 通过，不据此关闭完整父任务。

R9 文件与旧控制复验推进 JD-104/206/506/706/905/906。macOS Release 已验证系统打开和四种原生另存名称，旧批次及比较接受已有针对性回归。本机 Deck 检查 898 项、联合回归 5,790 项通过，三产品完整构建／打包与旧兼容矩阵仍按各自任务验收。[当次包与复验证据](evidence/R9-FILE-COMPAT/README.md)

2026-11-16 公共依赖维护：JD-903/904 的当前基线为 Kit 0.9.1 / Pre 0.3.12，完整快照家族来源、精确版本门禁及许可同步。Deck 产品 check 988 项及 X11 桌面 5 组通过；联合 6,057 通过、6 项 Word 失败在原 main 复现，3 项既有忽略。JD-905 的其他平台/完整 CI/打包条件和 98 项任务计数保持。[升级证据](../joyoffice/GPUI-KIT-0.9.1-UPGRADE.md)。

## 命令和界面的覆盖规则

[COMMANDS.csv](COMMANDS.csv) 为 329 条静态命令登记初表，包含上游源码位置和建议阶段。建议阶段只是路由提示：同一命令可能跨阶段分次接入，最终以真实语义验收为准。

逐条填写 UI 入口、支持范围、引擎/CLI 回归、桌面证据和状态。查询命令可以只保留无界面入口，但必须说明；需要用户交互的命令不能靠 CLI 已存在来计作 GPUI 完成。UI 对话框和旧 JoyDeck 独有功能另由 JD-508、JD-506、JD-706 登记，不能用命令条数代替完整功能矩阵。

## 推进和完成规则

- 优先做 JD-000–JD-008，交付首个同栈窗口；随后完成 R1、R2 的查看和编辑闭环。
- 依赖任务未完成时可以开展不依赖其结果的实现，但不能提前标记其消费者已验收。
- 每项提交均保留可用主线；大重构通过适配器和小步替换落地，不长期留下无法编译的阶段。
- 新失败只针对真实风险补充回归；样式微调使用构建/截图核对，避免添加镜像实现的无效测试。
- 不使用历史测试数字或旧截图替代新实现验证；缺环境的条件明确标注并保存后续任务。
- 完成条件中的“实际窗口”指当次构建产物在可交互桌面上的运行；无界面测试、跨目标 check 和虚拟机模拟分别记录。
