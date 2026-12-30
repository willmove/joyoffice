# GPUI Kit 1.1.0 升级与回归

2026-12-24，JoyWord、JoyDeck、JoySheet 与共享 UI 从 [0.9.1 基线](GPUI-KIT-0.9.1-UPGRADE.md) 一起升级。三款产品的版本号和文档格式保持原样。

## 依赖与构建

- [Kit 1.0](https://github.com/longbridge/gpui-kit/releases/tag/v1.0.0) 将默认后端切换到独立发布的 GPUI，[Kit 1.1](https://github.com/longbridge/gpui-kit/releases/tag/v1.1.0) 进一步提供组件语义和测试支持。根清单精确固定 `gpui-kit =1.1.0` 和 `gpui_platform =0.3.0`。Base、Component、组件宏、Assets 统一到 1.1.0。桌面只使用一份官方 GPUI 0.3.0，CLI 和编辑引擎保持无 GUI 依赖。锁内的可选 `gpui-fast` 不参与产品构建，依赖检查覆盖全部目标与工作区特性。
- Rust 1.98.1 编译官方 `gpui-macros` 时在 `trim_prefix` 处失败。参照[官方工具链](https://github.com/zed-industries/gpui/blob/v0.3.0/rust-toolchain.toml)设定最低版本 1.100，仓库、CI、发布流程固定 1.100.1，保留 edition 2024 和 resolver 3。GPUI 测试支持要求 `proptest ^1.12`，工作区测试依赖同步精确固定 1.12.0。根据新工具链的清单检查，移除七条未使用的工作区依赖声明，补齐 lint 继承。
- 普通 UI 经 Kit 重导出。平台层保留 font-kit、X11、Wayland 与开发用 shader 特性转发。JoySheet 的窗口读回只随 automation 构建启用。Windows 沿用本地 `accesskit_windows 0.34.0` 补丁。

## 接口变化与取舍

| 范围 | 升级时发现的变化 | 处理方式 |
| --- | --- | --- |
| [共享 UI](../../crates/joyoffice-ui/src/lib.rs) | `open_window` 返回任务，提前丢弃会取消开窗 | 保持任务存活，等待窗口和根实体就绪后在 UI 线程返回结果。启动失败沿用原进程的退出和报错路径。共享输入法探针也使用此入口。 |
| 语言和搜索 | 组件自带的清空按钮需要使用产品语言，辅助技术还需要跨语言的稳定标识 | 切换语言时同步 Kit 的 locale。命令、样式、查找、最近文档等使用 `SearchInput`、独立标签、稳定 ID 和清空按钮。语言菜单和更新按钮也提供稳定 ID。 |
| [JoyWord 布局](../../crates/joyword-ui-gpui/src/layout_ribbon.rs) | 旧数字输入框在外框和编辑器同时跟踪焦点。1.1 的外框已将焦点留给文本输入，步进按钮也不夺取焦点 | 四个控件复用 `NumberInput` 和右侧步进按钮，公开当前数值和步长。保留 Word 的小数逗号、混合选区、单位换算、合法范围和选区失效检查。步进仍经原编辑会话提交，可撤销。 |
| JoyWord 查找、保存与表单 | 新版确认框将回车交给当前焦点，按钮在抬键时激活 | 按真实焦点顺序验证 Esc、初始回车取消和 Tab 后回车另存。确认原件字节未变、取消后草稿仍在。查找、字体和表单控件提供辅助 ID，字体选择和下拉选项高亮命中内容。 |
| [JoyDeck 画布](../../crates/joydeck-ui-gpui/src/scene_canvas.rs) | 旧路径可写顶点，官方 `Path` 持有不可变曲线，填充选项也不再接受旧容差 | 构建时平移，按几何、位置、缩放和 DPI 复用。移动只重建该对象的路径，保留纹理。沿用两种填充规则，用工作区已有的 kurbo 将三次曲线按 0.1 逻辑像素精度细分。按闭合线段和每条二次曲线最多三个单调片段保守计费，保留 64 MiB 预算及驱逐策略。原诊断字段 `tessellations` 统计路径构建次数。 |
| JoyDeck 多窗口 | 共享文稿、系统打开、空白窗口、放映和演示者窗口均涉及异步就绪 | 窗口成功后再挂接文档或登记活动视图，错误反馈给发起视图。先创建放映窗口再创建演示者窗口，处理后者失败和前者提前关闭。诊断以 `gpui` 和 `gpui_backend` 为准，`gpui_pre` 暂作旧客户端的版本别名。 |
| [JoySheet 桌面](../../crates/joysheet-ui-gpui/src/desktop.rs) | 多个视图会同时观察引擎快照。官方 GPUI 已为元素统一实现 `IntoElement` | 预留正在打开的窗口 ID，成功才登记句柄，失败释放预留，已过期窗口及时移除。删除网格上冲突的实现。保持原有公式栏、单元格、字体输入和自动化控制协议。 |
| JoySheet 输入 | 标记文字仍在组合时，提交键继续传播可能触发文本框或网格的提交逻辑 | 仅在正在组合的单元格和公式栏拦截 Enter、Shift+Enter 和 Tab 对应的提交。密码输入保留掩码，声明 `InputContentType::Password`，工作簿密码弹窗用表单字段呈现错误。网格与公式栏保留现有编辑状态和 UTF-16 输入法定位。 |

### 新组件的适用边界

- 三款应用的文档画布均有自己的选区、命令和撤销栈。本次扫描未发现可直接打开多选的 Kit Table、List、Tree，也未发现可直接启用重排的 Kit TabBar。工作表顺序、幻灯片顺序、文档标签与文件内容或会话关联，不能只改变组件显示顺序。
- 保持现有功能区和停靠布局。JoySheet 的字体输入支持自由文本和专用键盘行为，保留原控件并补充稳定标识。查找、表单、数字控件等有同等行为的地方直接复用 Kit。
- Kit 的测试工具能在同一窗口渲染后查询角色、值、焦点和 ID。对启用按键抬起激活的按钮使用 `TestWindowExt::press`，避免仅模拟按下或者在 Tab、回车后额外注入文字。

## 来源与许可

- [官方 GPUI v0.3.0](https://github.com/zed-industries/gpui/tree/531fd5df2f7fb9c6f8406f885c5254dfa5755ba9) 对应提交 `531fd5df2f7fb9c6f8406f885c5254dfa5755ba9`。验证仓库标签、发布包摘要、VCS 路径、工作区成员和源码。19 个发布包在 Cargo 打包元数据归一化后逐文件匹配。
- [Linux 平台补丁](../../third-party/gpui_platform_linux) 以官方发布包为基线。X11 等待输入上下文创建完成后再处理焦点、光标和重置。没有文本处理器的窗口直接接收按键，避免输入法吞掉放映快捷键。两个修改文件有独立摘要，其余构建输入及清单与原包核对。
- Kit 和 Base 仍依赖 `gpui-pre-macros 0.3.16`。按 [Zed 对应提交](https://github.com/zed-industries/zed/tree/344bcda06a42124147911e689684d48a8853ef6b/crates/gpui_macros)核对，15 个文件匹配，两处[已审阅的宏适配](../../scripts/gpui_pre_reviewed_deviations.json)固定内容摘要。
- 为三款产品的[打包清单](../../licenses/joyoffice/dependency-notices)补齐 GPUI Kit 1.1.0、taffy 0.16.1、zed-xim-ctext 0.3.0 和 zed-xim-parser 0.3.0 的许可正文与摘要。两个 XIM 子包与 zed-xim 0.3.0 同属提交 `79288e8e39c58620da46eb2be632b304e81b05bb`，已核对三个发布包的锁定摘要、工作区成员和 MIT 声明。三款产品在 Linux ARM64、Linux x86_64、Windows x64 和 macOS ARM64 的 12 份目标依赖清单均通过严格正文检查。另用 JoySheet 的 Linux ARM64 清单生成独立源码包，验证离线解析、锁定版本和归档正文。
- `cargo deny 0.20.2` 的公告、禁用项、许可和来源检查通过。移除已退出依赖树的 instant、rustls-pemfile、chrono 三条例外。仅为 notify 引入的 `xxhash-rust 0.8.21` 登记 BSL-1.0，随附[许可文件及来源](../../licenses/gpui/NOTICE.md)。保留两条原锁文件已有版本的撤回警告，分别为 `async-executor 1.14.0` 和 `pin-project-lite 0.2.17`。本次未更改这两个原有锁定版本。

```sh
python scripts/verify_gpui_pre_provenance.py --official
python scripts/verify_gpui_pre_provenance.py --expected-zed-rev 344bcda06a42124147911e689684d48a8853ef6b --reviewed-deviations scripts/gpui_pre_reviewed_deviations.json
python scripts/joydeck/check_dependencies.py
python scripts/joydeck/check_sources.py
cargo deny --locked --all-features check
```

### 2026-12-30 Linux 桌面依赖修复

[依赖检查](https://github.com/willmove/joyoffice/actions/runs/52658243966/job/162959826001)在三款产品共用的锁文件中检出 [RUSTSEC-2026-0740](https://github.com/RustSec/advisory-db/blob/main/crates/zbus/RUSTSEC-2026-0740.md) 和 [RUSTSEC-2026-0741](https://github.com/RustSec/advisory-db/blob/main/crates/zvariant/RUSTSEC-2026-0741.md)。AccessKit 和 AT-SPI 等依赖的 `zbus` 5 更新至 5.19.2，`zvariant` 更新至 5.15.2。`ashpd` 0.14 和 `oo7` 依赖的 `zbus` 6 选用 6.11.0，以便与 `zruntime` 和 `zoter` 共用同一版 `zocket`。工作区把 `libc` 精确固定到 `zruntime` 所需的最低版本 0.2.191。旧的 `xattr` 0.2.3 已退出依赖树。

两条依赖链也都满足 [RUSTSEC-2026-0724](https://rustsec.org/advisories/RUSTSEC-2026-0724.html) 的修复要求，已移除该公告的豁免。上面的 `cargo deny` 命令复验通过，未新增豁免。此前两条撤回警告仍在。

## 验证范围

在 Windows x64、PowerShell 7、Rust 1.100.1 MSVC 上使用原生调试构建。以下步骤均使用仓库锁文件，原生操作针对临时副本和独立配置目录。

### 自动验证

```sh
cargo fmt --all -- --check
cargo clippy --workspace --lib --bins --locked --features joyword/agent,joydeck/validation,joysheet/automation -- -D warnings
cargo test --workspace --locked --no-fail-fast --features joyword/agent,joydeck/validation,joysheet/automation
cargo xtask check joyword
cargo xtask check joydeck --validation
cargo xtask check joysheet --validation
python scripts/check_gates.py
python scripts/check_docs.py
```

- 全工作区回归通过 6,896 项，失败 0 项，保留 4 项既有忽略。随后补入的共享搜索清空测试与异步开窗测试一起通过。最后的 JoySheet 对话框字段统一由产品回归和实窗检查单独覆盖。
- 三个产品的最终工程检查全部通过。下表包含重复运行的共享库用例，不能相加或与工作区总数合并。

| 工程检查 | 通过 | 失败 | 按原规则忽略 |
| --- | ---: | ---: | ---: |
| JoyWord | 4,273 | 0 | 3 |
| JoyDeck 及验证特性 | 1,152 | 0 | 1 |
| JoySheet 及验证特性 | 1,571 | 0 | 2 |

- 合入 `14ba8e80` 的 JoyDeck 备注区分隔线功能后，复核合并后的视图源码指纹和 Windows 许可清单。JoyDeck 工程检查计入分隔线拖动、紧凑窗口和缩放布局三个新用例。
- 合入 `6334ac44` 的行列缩放光标修复后，Windows 光标同步改用 `NativeWindows.native` 查找窗口句柄。JoySheet 重新通过工程检查，上表计入新增的冻结与滚动分隔线、角区和滚动条两个回归用例。
- [共享控件测试](../../crates/joyoffice-ui/tests/kit.rs)验证开窗只回调一次、句柄和根仍可访问、清空后焦点与辅助值。Word 验证数字输入的焦点、步长、撤销、选区、查找和冲突另存。Deck 验证两种填充路径的缓存命中、移动后重建、缩放细分和非有限输入拒绝。Sheet 验证重复开窗请求与失败后重试。
- 严格 Clippy 采用仓库的产品范围。Word 检查生产库和二进制，Deck 和 Sheet 检查所有目标。额外的全工作区 `--all-targets` 尝试遇到 Word 历史测试夹具中已有的 `unwrap`、`expect` 等限制，未放宽规则。脚本测试在 Windows 按模块独立运行，避免同一 Python 进程重置环境时丢失空值的 Git 配置。根脚本 231 项中通过 217 项、跳过 14 项，Deck、Sheet、xtask 的 16、10、20 项均通过。

### Windows 实窗

- JoyWord 使用 `assets/samples/mixed-media.docx` 检查中英文、图片、表格和转到页对话框。Windows UI Automation 读到查找内容 `find-query`、字体 `font-family` 和布局页四个独立的 SpinButton、Edit 组合。R8 CLI 用例覆盖中文编辑、重开、DOCX、PDF 和 EPUB。
- JoyDeck 使用 `tests/fixtures/joydeck/r6-r7/delivery-media.pptx`，读取 3 页，修改背景并撤销，确认画布与全屏放映图像可见。通过 F5 和 Esc 进入及退出放映。另通过 UI Automation 调用演示者视图，确认编辑窗口、放映窗口和演示者窗口共存，退出放映只保留编辑窗口。新建共享视图后关闭第二窗口，原窗口仍能读取 3 页。
- JoySheet 首轮遇到一次组合输入提前结束。增加提交键传播保护后，[原生回归](../../scripts/joysheet/smoke-native.py) 13 组通过，含 Enter、Shift+Enter、Tab 保留预编辑文字、带引号公式、剪贴板相对引用、撤销重做、多窗口和 XLSX 保存重开。原生窗口使用合成输入。Windows UI Automation 可读到字体、名称框、公式栏和单元格编辑器标识。最终构建的“保护工作簿”对话框同时公开密码框标识 `field-password` 和受保护属性。另在字号对话框通过共用输入控件提交了 14。

### 跨平台

Linux x86_64 GNU 和 macOS ARM64 均完成三款桌面应用的 `cargo check`，含相同的产品验证特性。Windows 主机在临时目录用 Zig 0.15.2 编译跨平台 C 依赖。Apple 后端构建脚本只在 Apple 主机生成着色器，交叉检查时单独运行该版本的生成逻辑，使用相同 cbindgen、GPUI 源文件和 Metal 源码。此操作只作用于临时构建输出。

LoongArch 的 Rust 1.100.1 目标会传入 `--no-rosegment`，Ubuntu 24.04 交叉工具链的 GNU ld 拒绝该参数。QEMU 作业由交叉 GCC 驱动调用固定 Rust 工具链自带的 LLD。其他架构和原有 LSX 设置保持不变。

未在 Linux、macOS 或信创设备上做本次链接、运行或打包验收。系统输入法候选窗、读屏器朗读、实际多显示器和安装包仍需平台验证。旧版平台证据保留原来的版本范围。
