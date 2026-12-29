# JoyOffice 开发约定

适用于整个仓库，用户明确指令优先。

## JoyWord 当前入口（R8）

- JoyWord 后续开发、测试和打包都在本 JoyOffice 仓库进行。从 [R8 交接](docs/joyoffice/JOYWORD-R8-HANDOFF.md) 开始，旧 M0–M9 规格和证据按替换前的基线查阅。
- `joyword-shell` 和桌面／CLI 共用同一个编辑会话。公共 GPUI Kit、`joyoffice-ui`、OPC 与 AccessKit 补丁由宿主管理。涉及旧 CLI 或恢复格式时先核对交接中的兼容表。

## JoyDeck 当前入口（R9）

- 用户已授权用 0.8.0 的 DeckCraft/GPUI 重构替换旧 JoyDeck。以后仅在本 JoyOffice 仓库开发；原 joydeck-new 目录已退出开发。开始 Deck 任务须先读 `docs/joyoffice/JOYDECK-R9-HANDOFF.md`、`docs/joydeck/STATUS.md`、`docs/joydeck/TASKS.md` 和 `docs/joydeck/UI-PARITY.md`。
- 旧 M0–M14 报告是历史基线；新 R0–R9 实现不能继承旧平台/功能验收。未覆盖旧功能与自动化见交接中的兼容表，禁止静默视为已实现。`joydeck-legacy` 仅是私有只读迁移桥，不得演进成第二个可编辑模型。
- 公共 `joyoffice-ui` / OPC 使用宿主唯一实现；导入来源与精确指纹见 `licenses/deckcraft` 和 `licenses/joyoffice`，重用遵循本次用户明确授权及各文件许可。

## 工作方式

- 可由当前会话直接完成任务，也可由协调者按任务边界并行派工多个 Agent；是否单会话或并发以加快交付为准，不强制某一种。
- 并发时：每个 Agent 独占一条任务分支与明确文件／模块范围，互不改对方工作区；共享文档（如 `TASKS.md`、`IMPLEMENTATION.md`）只追加本任务证据、改本任务状态与进度表中与本任务相关的计数，合并前对最新 `main` 做 merge（禁止强推、禁止 rebase 已推送历史）。
- 开始前检查工作目录、git status、分支和 HEAD；按用户指定分支工作，未指定时从最新 `main` 开任务分支；独立 worktree 可选。
- 新增或变更功能的分支（含 PR 源分支）使用 `feat/` 前缀，修复缺陷的分支使用 `fix/` 前缀。
- 后续版本从统一 `v0.2.0` 开始按正常 GitHub Release 发布，不再使用 Preview／预览版或 prerelease；产品独立标签与产物校验保留，历史发布不改写。平台扩展建议和发布规则见 `docs/joyoffice/RELEASE-PLATFORMS.md`（2026-11-16 用户明确）。
- 未明确指定版本时，例行发布默认只递增补丁号（如 `v0.6.0` → `v0.6.1`）；仅当用户明确指定版本号或明确说明改动幅度时才提升次版本号或主版本号（2026-12-25 用户明确）。
- 旧 Word 规格以及 docs/coordination/ 供历史查证。由当次任务划定改动范围。
- 本仓库为 Word／Deck／Sheet 的 Monorepo。开始 Deck 工作先读 `docs/joyoffice/MONOREPO-MIGRATION.md`、迁移结果记录与 `docs/joydeck/STATUS.md`；开始 Sheet 工作先读 `docs/joyoffice/JOYSHEET-INTEGRATION.md`、`docs/joysheet/README.md`、`STATUS.md` 和 `MIGRATION.md`。在本仓库开发，不回到旧独立目录。应用位于 `apps/`，产品模块位于 `crates/joyword-*`／`crates/joydeck-*`／`crates/joysheet-*`，跨产品模块位于 `crates/joyoffice-*`，禁止产品应用互相依赖。
- 只修改任务相关内容，保留已有未提交修改；必要时同步相关文档。提交、推送按用户或协调者要求执行，不强推。
- 提交信息一律用英文书写（2026-10-18 用户明确）。

## 工程要求

- 固定 Rust 1.98.1 或以上、edition 2024，遵守 unsafe_code = forbid；依赖精确固定，不顺带升级，不创建空壳成功接口。
- engine 负责编辑，layout 只读，OPC 不含 Word 语义；屏幕/PDF 共用页面场景，字体按实际字节与 face 标识；公共 API 优先增量扩展。
- 保持不可信输入预算、原始内容保留和只读/拒绝契约；不静默丢弃未知 XML。
- 从公开规范独立实现并记录来源；不搬运 Word/WPS/Zed 编辑器实现。通用库须符合许可，系统字体不提交。

## 验证与交付

- Rust 修改运行相关 crate 测试、fmt、clippy；文档/语料修改运行 python3 scripts/check_docs.py。
- 使用产品工程命令选择 Word／Deck／Sheet 的构建、测试和打包。修改共享库须测试其使用方。公共锁文件、resolver、构建规则变更须运行跨产品回归。
- 自 v0.1.2 起，第一方工作区组件和各产品默认继承根 `Cargo.toml` 的统一版本号。更新版本时同步锁文件、打包信息和当前文档。产品仍独立打包并使用 `joyword-v*`、`joydeck-v*`、`joysheet-v*` 发布标签，历史 `v*` 仅路由 JoyWord。
- 完成后说明变更、测试和未覆盖项；区分实现、自动验证与人工验收，有证据才标 done。缺环境写明未验证，CI/QEMU 不替代真机验收；GUI 验证可直接执行，无需提前约定时段或再次确认（2026-10-30 用户明确）。
- 信创真机验证留待有条件时补验，不阻塞开发、任务依赖、阶段验收或发布；保留相关构建与自动测试要求，未实测的平台明确标未验证。
- 并行任务各自开非草稿 PR。由协调者或用户合并，执行 Agent 不自行合并，除非用户明确授权。
- 合入 `main` 统一使用 **Squash and merge**，每个 PR 在 `main` 上恰好保留一条独立提交，英文标题包含 PR 编号。禁止把多个独立 PR 打包压成一条提交后关闭子 PR。
- 批量合并须先确认所有待合 PR 的 CI 全绿，再按指定顺序或依赖顺序逐个合并。每次合入前，将最新 `main` 通过 merge 同步到该 PR 源分支，解决冲突并核对增量。仅在最新提交的 CI 全绿且可合并时执行压缩合并。每次合入后核对 `main` 只新增一条对应提交，再处理下一条。
- 集成 PR 最后合并，只保留自身新增的改动和集成修复。不得强推或改写已发布的历史。
