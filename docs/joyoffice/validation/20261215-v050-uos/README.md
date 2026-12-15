# 2026-12-15 UOS Desktop 25 Professional (x86_64) v0.5.0 实机验证记录

- **验证日期**：2026-12-15
- **源码版本**：`0.5.0`
  - **基线提交**：`24df66ea71825430abf87061ac4a8e08d4080bd2`（`24df66ea`，本轮 Debug/Release 构建、CLI、Vulkan 渲染、X11/DDE 桌面交互与 Release 打包实测基线）
  - **门禁修复提交**：`097f0669301e37c96573f070d9de2590985ee219`（`097f0669`，仅修改 JoyDeck 3 个 `#[cfg(test)]` 测试文件及 [file-map.json](../../../../licenses/deckcraft/file-map.json)，未改动生产代码与 [panic_baseline.txt](../../../../scripts/panic_baseline.txt)；修复后已完成全量门禁、Python 单测、CI 口径严格 Clippy、三产品工程检查与全工作区测试复跑）
- **实机环境**：UOS Desktop 25 Professional（`VERSION_ID="25"`、`VERSION_CODENAME=snipe`），Linux `6.18.57-061857-generic` `x86_64`，`Debian GLIBC 2.38-6deepin31`；AMD Ryzen AI 9 HX 370 w/ Radeon 890M（`/dev/dri/renderD128`）；X11 / DDE（`2560x1440`、`Xft.dpi: 120`、应用 `scaleFactor=1.25`）；`fcitx5` `5.1.12-2deepin12` + 搜狗输入法 `com.sogou.ime.ng.fcitx5.uos` `10.0.10.0-1402.1`（`XIM_SERVERS(ATOM) = @server=fcitx`、`ximSelectionOwner=77594625`、`XMODIFIERS=@im=fcitx`、`LANG=zh_CN.UTF-8`）；`rustc 1.98.1 (48a229cea 2026-09-01)`、`cargo 1.98.1 (797e8a9bc 2026-08-05)`、`Python 3.12.13`。
- **与发布页对应关系**：本轮测试对象为仓库 `0.5.0` 源码与本机生成的 Release 包；当前已发布的对齐标签仍为 `v0.3.0`（`joyword-v0.3.0`、`joysheet-v0.3.0`、`joydeck-v0.3.0`），尚未创建 `v0.5.0` 发布标签。所有 GUI / CLI / 桌面安装验证均使用隔离配置目录，未写入用户 `~/.config/{joyword,joysheet}` 或 `~/.local/state/joyoffice/joydeck/recovery-v2`。

> [!NOTE]
> 首轮对 `24df66ea` 的实测发现两项问题：
> 1. `scripts/check_gates.py` 与 `scripts/tests` 中的 `test_repo_baseline_covers_every_gated_site` 失败：由近期提交 `004b027f`、`fbeab487`、`d3e5f4b8` 在内联 `#[cfg(test)]` 测试中新增的 4 处 `.unwrap()` 引起（[camera.rs](../../../../crates/joydeck-render/src/camera.rs#L287-L294)、[light.rs](../../../../crates/joydeck-render/src/light.rs#L641-L654)、[file_ui.rs](../../../../crates/joydeck-ui-gpui/src/file_ui.rs#L1155-L1178)）。已在提交 `097f0669` 中改用安全断言消除这 4 处新增 `.unwrap()`（零基线新增）并同步更新 [file-map.json](../../../../licenses/deckcraft/file-map.json)，复跑门禁与全部测试全绿。
> 2. 裸命令 `cargo clippy --workspace --all-targets` 会对 9 个 `joyword-*` crate 的历史导入测试夹具（`joyword-geom`、`joyword-metafile` 含 `dib.rs:490`、`joyword-fonts`、`joyword-doc`、`joyword-proof`、`joyword-formats`、`joyword-docx`、`joyword-model`、`joyword-layout`）报 `unwrap_used` / `panic` 等 lint 错误；按仓库与 CI 既有口径（[product.py](../../../../tools/xtask/product.py#L208-L211) 与 [ci-joysheet.yml](../../../../.github/workflows/ci-joysheet.yml#L38-L46)），`joyword-*` 只对 `--lib --bins` 生产代码做严格 Clippy，非 Word 工作区对 `--all-targets` 做严格 Clippy。按 CI 口径运行全部通过。

## 1. 仓库元数据、门禁与 Rust / Python 自动化检查（`097f0669` 修复后复跑）

| 检查项 | 命令 | 结果 | 备注与日志 |
| :--- | :--- | :--- | :--- |
| Workspace 元数据 | `cargo metadata --locked --offline --no-deps --format-version 1` | 通过 | 67 个工作区包全部报告版本 `0.5.0` |
| 文档规范检查 | `python3 scripts/check_docs.py` | 通过 | `OK: R8 documentation, 112 historical tasks, sample hashes and workflow action pins` |
| JoyDeck 导入源码指纹与重构文档 | `python3 scripts/joydeck/check_sources.py` / `check_refactor_docs.py` | 通过 | `Imported source records passed (254 files, 39 retired)`；`Documentation and task references passed` |
| Panic / 分层 / 文件系统门禁 | `python3 scripts/check_gates.py` 及 `--counterexample scripts/tests/fixtures/gate_counterexample.rs` | 通过 | `gates ok (1743 rust files)`；反例正确拦截（`097f0669` 消除 4 处新增测试 `.unwrap()`，未追加 `panic_baseline.txt`） |
| `scripts/tests` 单测 | `python3 -m unittest discover -s scripts/tests` | **215 通过 / 3 跳过 / 0 失败**（共 218） | `OK (skipped=3)`；跳过项：`test_repo_registry_is_valid_and_every_test_exists`、`test_real_repository_acceptance_docs`、`test_native_rpm_from_deb`（缺 `rpmbuild`） |
| 工程与产品 Python 单测 | `tools/xtask`、`scripts/joydeck/tests`、`scripts/joysheet/tests` | 通过 | `tools/xtask` 20 通过、`scripts/joydeck/tests` 15 通过、`scripts/joysheet/tests` 10 通过 |
| 更新器单元测试 | `cargo test --locked --offline -p joyoffice-update` | 通过 | 12 通过 / 0 失败 / 0 忽略（含 `tests::update_running_executable`） |
| CI 口径非 Word 全目标 Clippy | `cargo clippy --workspace --exclude joyword --exclude 'joyword-*' --all-targets --locked -- -D warnings`（及 `--features joysheet/automation,joydeck/validation`） | 通过 | 两组特性均退出码 0（对齐 [ci-joysheet.yml](../../../../.github/workflows/ci-joysheet.yml#L41-L45)） |
| Workspace 生产目标 Clippy | `cargo clippy --workspace --locked --lib --bins --features joydeck/validation,joysheet/automation -- -D warnings` | 通过 | 退出码 0 |
| JoyWord 工程检查 | `cargo xtask check joyword` | 通过 | `fmt` 与 `--lib --bins` 严格 Clippy 通过；**4,250 通过 / 0 失败 / 2 忽略**（不含嵌套子进程重跑的 `joyoffice-update` 1 项）；日志 `target/v050-uos-20261215/check-joyword-postfix.log` |
| JoySheet 工程检查 | `cargo xtask check joysheet --validation` | 通过 | `fmt` 与 `--all-targets` 严格 Clippy 通过；**1,570 通过 / 0 失败 / 1 忽略**；日志 `target/v050-uos-20261215/check-joysheet-postfix.log` |
| JoyDeck 工程检查 | `cargo xtask check joydeck --validation` | 通过 | 源码清单（`254 files, 39 retired`）、依赖隔离、重构文档、`fmt` 与 `--all-targets` 严格 Clippy 通过；**1,154 通过 / 0 失败 / 0 忽略**；日志 `target/v050-uos-20261215/check-joydeck-postfix.log` |
| Workspace 全量测试 | `cargo test --workspace --locked --features joydeck/validation,joysheet/automation` | 通过 | **6,876 通过 / 0 失败 / 3 忽略**（169 个测试套件；忽略：`recalc::tests::recalc_with_range_formulas_scales_linearly`、`recovery_format::native_json_size_with_a_large_picture`、`fontdb::tests::kai_contours_include_complete_character_body`）；日志 `target/v050-uos-20261215/workspace-test-postfix.log` |
| 无界面闭包检查 | `cargo xtask packages {joyword,joysheet,joydeck} --headless` | 通过 | 无界面包闭包排除 GPUI 与跨产品包 |

## 2. 本机 Debug 构建摘要与 CLI / 固定字体 / GPU 渲染验证（`24df66ea` 生产代码基线）

本机 Debug 可执行文件 SHA-256（`097f0669` 仅改动 `#[cfg(test)]` 单元测试，未影响生产二进制代码）：

- `target/debug/joyword`：`9eb5bca7df2e4287d190e0484d0a96c82cad63c013578b43b6eb5647da12b051`
- `target/debug/joyword-cli`：`855db52da64ade044619475814deba8ec9182d67f0a117b38b5c8347f737a9ed`
- `target/debug/joysheet`：`ceb2206424d311a681db712c5b291fddecee317aa6f94386ca968ead691ef340`
- `target/debug/joysheet-cli`：`f5d1a674b91b40f7ad25907e090ca291225e94b4b7f1d9e111a7cf2d17dd6c86`
- `target/debug/joydeck`：`7c2cb82276079cdc1097344767e93eddb00e456c4653248cb22c0229529e7c01`
- `target/debug/joydeck-cli`：`14e057a0850350479815adb64e52f6c2c7b8a385323ad62dd90a2166dcf21397`

CLI、固定字体基准与 Vulkan GPU 验证结果：

- **JoyWord R8 CLI 与固定字体**：`python3 scripts/joyword/verify-r8.py target/debug/joyword-cli --out target/v050-uos-20261215/word-cli`、`pdftotext` 对输出 `document.pdf` 与 `archive.pdf` 抽取校验以及 `r8_render_goldens`（`PNG and PDF goldens match at 144 DPI (Source Sans 3 face 0)`）通过。因宿主缺少 `qpdf`，未向 `verify-r8.py` 传入 `--independent-pdf`。
- **JoyDeck R1 / R2 与媒体探测**：`scripts/joydeck/verify-r1.py`（28 项检查）、`scripts/joydeck/verify-r2.py`（20 条命令与强杀恢复）及 `./target/debug/joydeck-cli media-inspect tests/fixtures/joydeck/r6-r7/original-h264-aac.mp4`（`Linux FFmpeg`，1920x1080，duration `5.0`，`audio=true`，`video=true`）通过。因缺少 Python `PIL` 与 `python-pptx`，跳过 `scripts/joydeck/verify-r6-r7.py`。
- **JoySheet CLI 与 M8 无界面冒烟**：`./target/debug/joysheet-cli eval "SUM(1,2,3)" --json` 返回 `6.0`，`cargo xtask smoke joysheet --stage M8 --engine-only` 通过（`passed: true`）。
- **JoyDeck Vulkan 离屏转场像素对比**：`cargo run --locked --offline -p joydeck-render --features transition-gpu --example transition_pixels -- --gpu 64 36` 与 `193 109` 命中 `Vulkan / AMD Radeon 890M Graphics (RADV GFX1150)`；每档 925 帧均满足 `maxDiff=1`、`pixelsOver1=0`、`endpointsMaxDiff=0`，48 项缺源检查在 `64x36` 下 `maxDiff=0`、在 `193x109` 下 `maxDiff=1`。
- **JoyDeck X11 实窗 Vulkan vs CPU 棱镜转场读回**：`python3 scripts/joydeck/check-transition-window.py target/debug/joydeck target/v050-uos-20261215/deck-prisms --prisms` 在真实 X11 放映窗口中运行 `AMD Radeon 890M Graphics (RADV GFX1150)` Vulkan 与 CPU 回退渲染（`cube/l`、`orbit/u`），每组 3,864 个采样均保持 `outlyingSamples=0`，交叉交换读回与暂停截图（`cube-paused.png`）目视一致。

## 3. Real X11 / DDE 桌面实窗交互、输入法、保存冲突与更新界面

1. **JoySheet 原生 X11 13 项冒烟**：`scripts/joysheet/smoke-native.py --binary target/debug/joysheet --output target/v050-uos-20261215/sheet-smoke` 全部 13 项通过（`scaleFactor: 1.25`，窗口 `1440x900`）。
2. **搜狗 / Fcitx5 中文输入实测**：
   - `scripts/probe_native_ime.py`（`ime_probe`）：默认内置英文模式返回 `utf16=1..8 chinese=false`；开启 `--sogou-shift --server-preedit` 通过。
   - `scripts/verify_uos_native_ime.py --method com.sogou.ime.ng.fcitx5.uos --server-preedit --sogou-shift` 在 `word`、`deck`、`sheet` 三个真实 X11 窗口中均完成 `中文` 选词、Esc 取消、撤销／重做与保存重开。目视检查 `candidate.png`：Word 光标处与 Deck 备注区均直接渲染候选词框；Sheet 在当前配置下通过服务端预编辑将 `"中文"` 正确提交到 `A1`，但该窗口裁剪截图内未显示候选词框。
3. **DDE 原生另存对话框与过时结果拒绝**：
   - Word `scripts/joyword/probe-dde-save.py` 通过：取消另存保留草稿、不支持扩展名保留草稿、编辑后的 DOCX 可独立读回、源文件散列未变（`copySha256: 9f83327bc7f048bced6630bc08856bc3691016e50463b021c3cd7994c525c806`）。
   - Sheet（`scripts/verify_native_save_target.py ... --x11-save-buttons 42 57 100 392`）与 Deck（`--x11-save-buttons 29 58 95 653`）均通过：先取消再重试成功、回调等待期间继续编辑后到达的过期路径被拦截（不创建多余文件）、独立 OOXML 与新进程重开校验通过且原件散列不变。
4. **`v0.5.0` 保存冲突保护、Deck 默认 `.pptx` 另存与 `24df66ea` 更新策略持久化**（结果记录 `target/v050-uos-20261215/v050-desktop/report.json`）：
   - 三产品桌面端在各自选项／设置页修改更新模式后，均在隔离配置目录中将 `updates.conf` 持久化为 `manual`。
   - 当磁盘源文件被外部进程改写后触发保存，三产品均弹出 `保存冲突` 对话框且未覆盖外部改写后的盘上原文件，并通过另存副本写入各自隔离目标：
     - **Word**：外部改写原件 SHA-256 `3dce6f7195984d56872361d299c6fd23f7526609ef8a0fd3c97ba75810901c45`；冲突另存副本 SHA-256 `09d41aff2c6b33ca50e21503c184196e9f8ce23b75618122c5ee103e0712a9e1`。
     - **Sheet**：外部改写原件 SHA-256 `8d65353ab0e9037e8dca438f5cb89639cf7ed5f17d9aae34b6bfb543ff163ea6`；冲突另存副本 SHA-256 `812ea577bcda835b85fb52c27507caaf19c98424c51faaa1cb08113e4080dcc0`（校验 `A1=123`、`B1=246`、`=A1*2`、`C1=777`）。
     - **Deck**：外部改写原件 SHA-256 `d6f81497635b517ae63c071f987d3da57449072939630456303871474950e691`；冲突另存时未输入扩展名，默认保存为 `deck-conflict-copy.pptx`，SHA-256 `f6262d87952903c52bbc7cd6e9682b6728791492b70b80f44ac8af5562f7bab3`（5 页）。

## 4. Release 打包、二进制符号基线与跨目录安装／启动联网检查

打包命令：`cargo xtask package joyword --release`、`cargo xtask package joysheet --release`、`cargo xtask package joydeck --release --release-layout --evidence target/v050-uos-20261215/joydeck-package.json`。

| 产物（`dist/` 下） | SHA-256 |
| :--- | :--- |
| `joyword-0.5.0-linux-x86_64.tar.gz` | `438231116b52b97d69a3040f91ae7f25198a4e4a85a1e8830bcd2590be1105b0` |
| `joyword-0.5.0-linux-x86_64.zip` | `dd8444b2a3824b87bbfac91605875fa8add3dda3ad330e955a7109da8ed93ba6` |
| `joyword-0.5.0-linux-x86_64.deb` | `09ed0e39184db4b7e9554f3abce5d69abeb9064fba268493e1ed28278959a27c` |
| `joysheet-0.5.0-linux-x86_64-release-appdir.tar.gz` | `6a0c1b8ea0eb2b9ace3a98e01e20c2d2ba00afa4e4b738f3a5accca747af46af` |
| `joysheet-0.5.0-linux-x86_64-release.tar.gz` | `43d53428bcc54042514667a16a8db0d3ad0ab973decd0402dca0c14c3777c6db` |
| `joysheet-0.5.0-linux-x86_64-release-source.zip` | `33e671585b8461624080e9ce66d043f034e2803506682593f86017b142039f07` |
| `joysheet-0.5.0-linux-x86_64-release.zip` | `3de4eb77578b7d1febf44896e722f7aac51e4e433afc0d6490a395a13264ebf3` |
| `joysheet-0.5.0-linux-x86_64-release.deb` | `ec6485f767a7a22b249cfbcd2d98a90eb79fb274dffa92f398f0fe965c0d2119` |
| `joydeck-0.5.0-linux-x86_64-release.tar.gz` | `c437c928ad1d476d7a64376d686c3f35c3143fc3fa8e5a2fce394e66a1e86783` |
| `joydeck-0.5.0-linux-x86_64-release.zip` | `afa721b69e78e4774347eb3796e662abce844b5bcf51d314b6c1eb356e8a7e` |
| `joydeck-0.5.0-linux-x86_64-release.deb` | `02b3d9f438760f582e06277afa47e21d91958f8933d8f8f03c8b539a201cf5ea` |

打包与跨目录运行检查观察：

- `dpkg-deb -I` 与 `ar t` 确认三份 `.deb` 均为 `xz` 压缩，且声明 `Depends: libc6 (>= 2.28)...`。但本机在 UOS 25（`glibc 2.38`）直接编译出的 Release ELF 携带最高至 `GLIBC_2.35`（`GLIBC_2.29`..`GLIBC_2.35`）的符号需求，说明面向 UOS 20（`glibc 2.28`）的官方发行二进制仍依赖 CI 中的 Debian 10 Buster 构建环境。
- [scripts/joysheet/package.py](../../../../scripts/joysheet/package.py) 单独打包 `.deb` 时不会直接生成 `.deb.sha256` 伴随文件；发布工作流依赖 `scripts/verify_release_assets.py ... --prepare-installer linux x86_64` 生成。
- 将三产品的 `.tar.gz` 解压至仓库外含中文及空格的路径 `/tmp/joyoffice-pkg-uos-20261215/中文 空格路径/`（验证完成后已清理 `/tmp/joyoffice-pkg-uos-20261215`）：
  - 在隔离 `XDG_DATA_HOME` 下执行 `joyword` 与 `joydeck` 的 `install-desktop.py` 通过。
  - 解压路径中的三产品 CLI 执行通过。
  - 在默认通知策略（`Policy::Notify`）下从仓库外启动三个 Release Desktop 进程，均实时联网查询 GitHub Releases 并在选项／设置界面显示 `"已是最新版本"`（`pkg-word-release.png`、`pkg-sheet-release.png`、`pkg-deck-release.png` 均已截图目视核对）。

## 5. 本轮未验证项与开放边界

- **非 CI 口径的全工作区 `--all-targets` Clippy**：按既有仓库策略未改写 9 个 `joyword-*` crate 的历史导入测试夹具（`cargo xtask check joyword` 对生产目标执行 `--lib --bins` 严格 Clippy，CI 联合检查排除 `joyword-*` 执行 `--all-targets` 严格 Clippy）。
- **宿主缺失工具未测**：`rpmbuild` / `rpm` 打包与 RPM 安装升级、`qpdf` 结构化 PDF 校验（`verify-r8.py --independent-pdf`）、`xclip` / `wl-paste` 外部 HTML/RTF 剪贴板助手、`cargo-deny`、`scripts/joydeck/verify-r6-r7.py`（缺 `PIL` / `python-pptx`）。
- **发行安装器在线提权升级未测**：本机尚未有更高版本 GitHub Release（最新对齐版本为 `v0.3.0`，当前源码为 `0.5.0`），未执行真实下载更新包后的 `pkexec dpkg` 实机提权升级。
- **未覆盖平台与桌面场景**：UOS 20（`glibc 2.28`）真机、Wayland 会话、ARM64 / LoongArch64 / RISC-V 64 / PowerPC64LE / 麒麟硬件、系统读屏、多屏与 DPI 热插拔、真实物理打印机打印以及正式签名发布均保持未验证。
