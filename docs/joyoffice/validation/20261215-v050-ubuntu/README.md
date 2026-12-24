# Ubuntu 24.04 x86_64 本机验证与桌面启动修复

2026-12-15，JoyOffice 0.5.0，基线 `b66b719b1d894df9cac84084005003d81c6d7e7b`。Ubuntu 24.04.5 LTS 云主机，Linux 6.8.0-90-generic，Rust / Cargo 1.98.1，Python 3.12.3。

**三款 0.5.0 桌面应用均已用锁定依赖构建，6 项启动错误检查通过。2026-12-16 在 `4b1867a2` 上复测 X11 实窗验收通过**：三款应用均取得编辑后与重开后的真实窗口截图，完成保存与新进程重开读回；JoySheet 原生冒烟 13 项亦通过。2026-12-15 批次曾在窗口查找或帧等待时超时，历史记录保留在下文。[同日 UOS 25 记录](../20261215-v050-uos/README.md)来自另一台设备。

## 现场问题与修复

| 现象 | 定位与改动 | 本机复测 |
| --- | --- | --- |
| `DISPLAY=:1` 有值，仍无法启动 | `xdpyinfo` 失败。X11 的文件系统和抽象套接字均返回 `EPERM`。旧的图形准备函数返回成功，随后 GPUI 在首次连接失败时触发 panic。Linux x86_64 入口现在会检查显示变量和本地 `:N[.screen]`，两种套接字任一可用即可继续。 | 同一环境的独立预检探针从返回成功变为报告 `Cannot connect to local X11 display ":1": Operation not permitted` 并以 1 退出。清空显示变量也得到明确错误。未改变系统或会话权限。 |
| 已收到首窗创建错误，进程可能仍不退出 | GPUI Linux 先调用启动回调再进入 calloop。后者在 `run` 开始时清除已有停止标记。三产品改用共享函数在前台任务中发出退出请求。JoyWord 和 JoySheet 同时向启动器返回错误，JoyWord 图形准备失败也返回非零退出码。 | calloop 0.14.5 小程序中，提前停止需第 5 次分发的看门狗介入，延后停止在第 1 次分发退出。另用本机已有的 GPUI Kit 0.8.1 做无窗口对照，直接退出超过 4 秒超时，使用新函数可退出并读回错误。后续已用锁定的 0.9.1 构建三款应用，尚未在已连接的显示服务器上强制触发首窗创建失败。 |

启动失败基线使用本机已安装的 JoyWord、JoySheet 0.2.0 及 11 月 2 日旧 JoyDeck Debug 产物，三者均以 101 退出。仅用这些旧程序复现环境问题。当前实现见[共享图形预检](../../../../crates/joyoffice-ui/src/linux_graphics.rs)、[共享退出处理](../../../../crates/joyoffice-ui/src/lib.rs)和 [GPUI Linux 事件循环](../../../../third-party/gpui_platform_linux/src/linux/platform.rs)。

本地 X11 预检会建立并立即关闭一次探测连接，无法保证后续授权或窗口初始化成功。非空 `WAYLAND_DISPLAY` 优先，远程或转发的 X11 地址交由后端处理。验证了这些分支的选择逻辑，没有连接真实 Wayland 或远程 X11。

## 构建条件与自动检查

根工作区保留原始 Cargo.toml、Cargo.lock 与全部版本约束。67 个包的无依赖元数据均为 0.5.0。首次离线构建在解析 `defmt 1.2.0` 时停止。随后本机桌面批次已补齐依赖，三个产品均通过 `cargo build --locked`，包括 GPUI Kit 0.9.1、GPUI Pre 0.3.12。复核了构建命令、Cargo.lock 及三个可执行文件的 SHA-256。后续的离线锁定元数据解析与七个桌面相关包的严格 Clippy 均通过。

| 运行范围 | 结果 |
| --- | --- |
| 根仓库 | `cargo fmt --all -- --check`、`scripts/check_docs.py`、`scripts/check_gates.py`、JoyDeck 导入指纹和重构文档检查通过。 |
| Python | `scripts/tests` 223 通过、3 跳过，涉及两项替换前基线及原生 RPM 工具。另有 `tools/xtask` 20 项、Deck 15 项、Sheet 10 项通过。 |
| 锁定桌面回归 | 三个启动器、三个 GPUI 界面库及共享 UI 共 7 个包，启用 Sheet automation 和 Deck validation。以 `--offline --locked --lib --bins` 运行，严格 Clippy 和 96 项测试通过（共享 9、Word 34、Sheet 27、Deck 26），无失败或忽略。 |
| 共享 Linux 图形准备模块 | 使用 rustc 直接编译原文件，8 项通过。独立 `clippy-driver -D warnings` 通过。 |
| 临时工作区中 36 个无界面模块 | 3,158 通过、0 失败、2 忽略。Word 1,771、Sheet 493、Deck 857、共享库 37。生产目标严格 Clippy 通过。忽略项为指定楷体字体和 Release 耗时测试。 |

36 个模块使用基线的 Rust 源码。临时清单只选取本机可构建的成员，移除未使用的 wasm32 专用 js-sys 声明，重新解析离线依赖。对照根 Cargo.lock，Linux 测试和转场示例实际依赖树的第三方版本与校验值均匹配。成员列表和转场统计见[本机结果摘要](results.json)。

初跑时 JoyWord 长 TRY 词缀测试耗时 10.052 秒，超过 10 秒门槛，单独复跑 8.53 秒。另一构建同时复用输出目录时，`joyword-render` 文档测试报 E0463。停止并发编译后，以 `cargo test --offline --locked --workspace --no-fail-fast -- --test-threads=4` 在子集中复跑，两个问题均未再出现，未调整阈值或跳过失败用例。

## 诊断构建的文件往返

为验证文件操作，另建临时工作区，保留三款 CLI 和引擎源码，排除不参与此次编译的跨平台与 PDF 测试依赖。实际依赖与仓库锁定版本有两处差异，zip 为 9.0.0（锁定 9.0.5），xattr 为 1.6.1（锁定 1.7.0）。这些产物只用于本机诊断，未安装、未发布。下列结果不计入正式构建验收。

- **JoyWord**　`scripts/joyword/verify-r8.py` 通过。向 DOCX 插入中英文，在新进程和 OOXML 中读回，确认保留表格与图片，拒绝损坏文档和覆盖已有输出。合并、格式交换、PNG、PDF、PDF/A-2b 和 EPUB 用例通过。用 pdftotext 读回两份 PDF 的预期文字，目视核对正文页的中英文、色块和表格。缺少 qpdf，未做该工具的结构校验。
- **JoySheet**　M8 引擎冒烟通过。中文空格路径下，A1 从 23 改为 7，B1 的 `=A1*2` 从 46 更新为 14。两份 XLSX 独立 XML 检查、CLI 重开与 PDF 文本提取符合预期，原件散列未变。以本机 0.2.0 CLI 为对照，`check-version-rollback.py`、`check-workbook-view.py`、`verify-business-workbooks.py` 通过，覆盖 7 份仓库 XLSX 样本、35 个公式预期和 6 份 XLS/XLSB/XLSX 视图样本。
- **JoyDeck**　`verify-r1.py`、`verify-r2.py`、`verify-r3.py`、`verify-r4-r5.py`、`verify-r6-r7.py` 分别通过 28、20、20、23、33 次 CLI 检查，另核对 73 个 MCP 响应。使用 python-pptx 1.0.2、Pillow 13.0.0 和 ZIP/XML 读回，覆盖编辑与撤销重做、强杀恢复、未知 XML 保留、图表与嵌入工作簿。pdfinfo 读到幻灯片、备注各 3 页，三页一张的讲义共 1 页，已目视检查。缺少 ffmpeg / ffprobe，仅验证媒体工具缺失时的报错。
- **补充测试**　三款 CLI 与更新库的 Rust 测试合计 51 项通过（不重复计算更新器嵌套子进程），未执行在线安装或提权升级。

## 软件 Vulkan

无 `/dev/dri`，通过 Mesa llvmpipe（LLVM 20.1.2，256 bits，适配器类型 Cpu）运行 `joydeck-render` 的 `transition_pixels`，与 CPU 实现逐像素比较。此处使用前述 36 个模块的隔离构建。

| 尺寸 | 帧数 | 最大通道差 | 差值大于 1 的像素 | 起止帧最大差 | 缺源检查数 / 最大差 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 64 × 36 | 925 | 1 | 0 | 0 | 48 / 0 |
| 193 × 109 | 925 | 1 | 0 | 0 | 48 / 1 |

## X11 实窗复测

最初的受限环境无法访问 `DISPLAY=:1` 或绑定本地控制端口，报告为 `blocked`。随后本机 GNOME X11 会话运行了批次 `20261215-173225-fid5bt8y`。三款应用均通过无显示启动检查，进入窗口流程后全部超时，报告为 `failed`。对同一批二进制另行复测清空显示变量和拒绝连接本地 X11 两种情况，6 次均报告对应原因、返回 1，未见 panic 或挂起。见[本机结果摘要](results.json)。

| 产品 | 本机桌面实际进展 | 停止位置 |
| --- | --- | --- |
| JoyWord | 打开 DOCX，控制接口读回插入、撤销、重做后的文字 | 编辑后按 PID 查找可见 X11 窗口，10 秒超时 |
| JoySheet | 控制接口返回网格 1426 × 632，已绘制 682 个单元格 | 等待第二帧 20 秒超时，帧号停在 1，尚未输入 |
| JoyDeck | 打开 3 页演示，控制接口核对图形变换及撤销、重做 | 编辑后按 PID 查找可见 X11 窗口，10 秒超时 |

原脚本需要先找到可见窗口，才能尝试激活。现改为有时限的轮询，必要时用 `wmctrl -lp` 查询窗口管理器中的同 PID 窗口，激活前后检查归属，截图和发送按键前核对焦点。现场日志不足以确定窗口为何不可见。Sheet 现在会先激活窗口，确认已绘制有效网格后再输入，编辑后检查重绘。该批次未到达保存和重开步骤。

在已登录的 Ubuntu x86_64 X11 图形终端，用普通用户从仓库根目录运行以下命令。需要 Python 3.11+、Pillow、xdpyinfo、xdotool、支持 `-w` 的 scrot 或 ImageMagick import，以及可获取锁定依赖的 Cargo 环境。安装 wmctrl 后可额外查询窗口管理器中的窗口。出现 `Window checks` 后请暂时不要操作键鼠，脚本会激活测试窗口并向 Word 发送快捷键。

```sh
python3 scripts/verify_linux_desktop.py
```

[实窗验收脚本](../../../../scripts/verify_linux_desktop.py)通过产品构建命令执行锁定构建。Sheet 启用 automation，Deck 启用 validation。每个产品只使用本轮 Cargo 返回的桌面可执行文件，运行前复核 SHA-256。先在独立子进程清空显示变量，检查错误说明、退出码 1 和 10 秒超时，再以隔离配置和测试文件启动真实窗口。两个阶段分别记录，某款应用失败后仍尝试其余产品。

| 产品 | 实窗脚本检查范围 | 本轮仅用诊断 CLI 核对的样例 |
| --- | --- | --- |
| JoyWord | 插入文字、撤销重做、Ctrl+N 触发保存及替换确认、重开 DOCX | 读回 `Checked Original` 和 64 段弧线，保留扩展标记 |
| JoySheet | GPUI 合成点击和文字输入、重算、撤销重做、保存与重开 XLSX | A1 为“中文报表”，B1 为 7，C1 公式为 `B1*2`，缓存值为 14 |
| JoyDeck | 图形移动与缩放、撤销重做、另存并重开 PPTX | 位置增加 5、3，尺寸增加 17、9，保留 64 段弧线和扩展标记 |

本机缺少 ImageMagick import，原 JoySheet 原生脚本无法用现有 scrot 截图。现已接入[共享窗口截图](../../../../scripts/x11_capture.py)，按测试进程 PID 选择可见窗口，核对归属与焦点，支持 scrot 指定窗口。新增 8 项自动化测试覆盖产物选择、预检阻断、分阶段失败、无显示诊断、截图后端和窗口归属。真实窗口截图仍待验证。

每次运行在 `target/linux-desktop/<批次>/` 写入 `report.json`。各产品目录保留构建与运行日志、输出文档、编辑后和新进程重开后的窗口截图。通过标准包括文件内容读回、两次可解码且非纯色的窗口截图，以及无显示启动行为。截屏与应用控制接口不能证明物理键鼠、系统输入法、原生文件选择器、放映、正常退出流程或硬件 GPU 已通过验收。需另行核对画面和这些项目。

### 2026-12-16 实窗复测结果

在已解锁的 GNOME X11 会话（`DISPLAY=:1`，`scaleFactor: 1.0`，普通用户，Pillow 10.2.0、scrot 1.10、xdotool、wmctrl）执行 `python3 scripts/verify_linux_desktop.py`，批次 `20261216-100905-36idyc3j`（`target/linux-desktop/20261216-100905-36idyc3j/report.json`），总状态 `passed`。本机无 `/dev/dri`，日志仅有预期的 `libEGL warning: DRI3 error: Could not get DRI3 device` 软件渲染回退提示，无 panic 或错误。运行结束后无残留应用进程。

| 产品 | 桌面二进制 SHA-256（前 12 位） | 实窗截图（scrot `-w`）与目视核对 | 保存与重开读回 |
| --- | --- | --- | --- |
| JoyWord | `3e8ca0f7fb0c` | `edited.png`（1440×900，标题含 `*` 脏标记）与 `reopened.png`（1440×900，脏标记消除），正文均显示 `Checked Original` 与 64 个蓝色曲线图形 | Ctrl+N 保存确认对话框经真实按键完成；`joyword-cli inspect --session` 读回 `Checked Original\n`，指纹 `01a926818173…` 与报告一致；原 `source.docx` 未改动 |
| JoySheet | `2265b56d8d6b` | `edited.png` 与 `reopened.png`（均 1440×900），A1 为 `中文报表`、B1 为 `7`、C1 重算为 `14`，重开标题为 `中文 报表.xlsx` | 独立 XML 确认 C1 公式 `B1*2`、缓存值 `14`；`joysheet-cli cat --formulas` 与 `check --json`（退出码 0，1 个公式匹配、0 不匹配）通过 |
| JoyDeck | `180cb3ff4a3d` | `edited.png` 与 `reopened.png`（均 1100×740），3 页缩略图与备注 `Original independent speaker notes / 备注 1` 正常显示，首图 64 段曲线移动缩放后位置正确 | `joydeck-cli inspect` 读回 3 页；首个图形几何由 `(47.244, 31.496, 409.449, 271.654)` pt 变为 `(52.244, 34.496, 426.449, 280.654)` pt，即 `(+5, +3, +17, +9)`；原 `source.pptx` 未改动 |

另以同一 JoySheet 二进制运行 `python3 scripts/joysheet/smoke-native.py --binary target/debug/joysheet --output target/joysheet-native/20261216-ubuntu-x11`，13 项检查全部通过，5 张窗口截图（含 `中文 空格.xlsx` 125% 缩放与冻结首行、多行 LF/CRLF 保存重开）经目视核对正常。

以上覆盖真实 X11 窗口像素、合成编辑输入、Word 保存确认快捷键、保存与新进程重开。物理键鼠、系统中文输入法、原生文件选择器、正常退出流程、硬件 GPU 与放映验收仍保持开放，JD-802、JD-906 与 Sheet M8 完整原生状态不变。

## 工程复测入口

从仓库根目录可独立运行 Linux x86_64 图形准备模块的测试。实窗复验需要能连接显示服务器的桌面会话。

```sh
mkdir -p target
rustc --edition 2024 -F unsafe_code --test crates/joyoffice-ui/src/linux_graphics.rs -o target/linux-graphics-tests
target/linux-graphics-tests
cargo xtask check joyword
cargo xtask check joysheet --validation
cargo xtask check joydeck --validation
```
