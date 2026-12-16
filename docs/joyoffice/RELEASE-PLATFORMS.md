# 发布规则与平台扩展

本文区分开发分支、已发布产物与待验证平台。历史版本的下载和验收范围以各自发布页为准。

## v0.5.0 之后的包名

JoyWord、JoyDeck、JoySheet 的正式发布包共用 `<产品标识>-<版本>-<系统>-<架构>-release` 前缀。产品标识保持小写，版本不带 `v`。Windows 安装器追加 `-setup.exe`，便携包和其他平台安装包追加 `.zip`、`.tar.gz`、`.dmg`、`.deb` 或 `.rpm`。校验文件在完整文件名后追加 `.sha256`。开发包继续区分构建配置，Deck 的 R9 开发包保留源码指纹。

已发布的 JoyWord v0.5.0 更新器只查找无 `-release` 的文件。首次升级到新命名的版本需手动下载安装一次，此后可继续使用应用内更新。JoySheet 和 JoyDeck 的包名保持不变。旧发布资产、标签与下载链接均保留。为历史 JoyWord ZIP 补做 Windows 安装器时，仍按发布页上的原文件名核对摘要。

## 2026-12-14 桌面应用内更新与扩展平台（开发分支）

JoyWord 和 JoyDeck 从“文件 → 选项”进入，JoySheet 从“设置”进入。每个产品在自己的配置目录保存 `updates.conf`。首次使用需要手动安装一次含更新器的正式包，已经发行的旧程序不会自行获得这一功能。

- **启动时检查**是默认选项。发现同一产品的更高正式版后，用户可查看发行说明、大小和版本号，确认后下载并安装。
- **自动安装**需要用户主动开启。下次启动起在后台检查、校验并安装。系统授权提示仍需用户处理。
- **手动检查**关闭启动检查，用户可以随时点击“检查更新”。开发构建不在启动时访问网络。缺少匹配的安装信息、正式构建记录或更新包时会停止并显示原因。
- 更新完成后先保存文档，再自行退出并重新打开应用。更新器不会主动关闭编辑窗口。退出可中断下载，正常退出会等待正在进行的安装操作。

| 桌面系统 | CPU 架构 | 安装与应用内升级方式 |
| --- | --- | --- |
| Windows MSVC | x86_64、ARM64 | 当前用户 Setup 沿用原目录运行 [NSIS 安装器](https://nsis.sourceforge.io/Docs/Chapter3.html)。便携 ZIP 更新同目录程序和构建记录。 |
| macOS | Intel、Apple 芯片 | 先将 DMG 或 ZIP 中的应用复制到可写位置。更新时从 ZIP 提取同产品的 `.app`，执行 `codesign --verify --deep --strict` 后整包替换。 |
| GNU/Linux | x86_64、ARM64 | DEB 和 RPM 检查已安装包的归属与版本后通过 `pkexec` 启动 [dpkg](https://manpages.debian.org/bookworm/dpkg/dpkg.1.en.html) 或 rpm。ZIP、TAR.GZ 解压版使用 ZIP 升级，JoySheet AppDir 整目录更新。 |
| GNU/Linux 可选 | LoongArch64 新世界、RISC-V 64 GC、PowerPC64 小端 | 与其他 Linux 架构使用相同渠道，须有对应架构的正式版资产。暂未发布或真机验收。 |

系统包需要可用的图形授权代理和已满足的运行时依赖，由系统包管理器处理安装状态。便携目录、应用包所在目录须可写。平铺便携包仅替换 GUI、CLI、构建记录、SBOM、源文件摘要和适用的 Deck 辅助程序，保留原目录内的文档、示例和其他文件。文件切换失败时尝试恢复已移动的原件。成功后同目录的 `.joyoffice-previous-*` 保留旧文件，确认新版本可用后可手动清理。此备份不覆盖系统包事务或 Windows 注册表。

[共享更新器](../../crates/joyoffice-update/src/lib.rs) 通过 HTTPS 查询固定仓库的 [GitHub Releases API](https://docs.github.com/en/rest/releases/releases)，按产品标签、稳定版本号、目标平台和当前安装方式选择资产。校验下载长度、GitHub 返回的 SHA-256、相应的 `.sha256` 文件和文件名，拒绝降级、预发布版和不匹配的包。单个更新下载上限 512 MiB，ZIP 最多 32,768 个条目，解压所选文件上限 2 GiB。信任来源为 GitHub 仓库及其 API，尚未引入独立的发布者签名验证和 macOS 公证。网络不可达时可继续编辑并稍后重试。

### 发布与验证

- [发布工作流](../../.github/workflows/release.yml) 默认保留六组系统与架构，三产品各新增两份 Linux RPM，每产品 16 份产物和 16 份校验文件。[RPM 构建脚本](../../scripts/package_rpm.py) 使用 [RPM spec](https://rpm.org/docs/4.20.x/manual/spec.html) 从已验证的 DEB 文件树构建，回读校验架构、版本、权限与各文件摘要。x86_64 和 ARM64 仍检查 glibc 2.28 基线。
- 在 `main` 手动运行发布流程时，`extra_linux` 可选 `none`、`loongarch64`、`riscv64gc`、`powerpc64le` 或 `all`。每增加一个架构，增加 ZIP、TAR.GZ、DEB、RPM 及四份校验文件。选择全部时须通过 56 项资产校验。扩展架构暂用独立的 glibc 2.41 符号上限和 DEB 最低版本声明，不能据此宣称兼容 UOS 20。
- 自托管运行器需要 `self-hosted`、`linux`、`joyoffice-<架构>` 标签和对应的 Rust 主机工具链、Python、桌面构建依赖、dpkg-deb、rpmbuild、rpmkeys 和 rpm。须能执行 checkout 和上传产物的 Actions。未配置相应环境时保持默认选择。任何选中架构缺包或校验失败都会阻止本次发布。

### 本轮验证范围

- **2026-12-15 UOS Desktop 25 Professional x86_64 实机验证（`0.5.0` / `24df66ea`）**：`joyoffice-update` 通过 12 项单元测试（含 `tests::update_running_executable`）。三产品隔离桌面实窗均将 `updates.conf` 持久化为 `manual`；生成的 `.tar.gz` / `.zip` / `.deb`（`dpkg-deb -I` 确认为 `xz` 压缩、`Depends: libc6 (>= 2.28)...`）在解压至含中文及空格的仓库外路径运行时，默认策略 `Policy::Notify` 在启动后实时查询 GitHub Releases 并在选项／设置界面显示 `"已是最新版本"`，隔离 `XDG_DATA_HOME` 桌面条目安装与 CLI 均通过。注意本机在 UOS 25（`glibc 2.38`）编出的 Release ELF 携带最高 `GLIBC_2.35` 符号需求，面向 UOS 20（`glibc 2.28`）的发行包仍需 Debian 10 Buster CI 构建；本机缺少 `rpmbuild`/`rpm`，且尚未发布高于 `0.5.0` 的标签，RPM 构建与 `pkexec dpkg` 真实提权升级未验证。[完整实机记录](validation/20261215-v050-uos/README.md)
- Windows x64 通过三产品工程检查和隔离 NSIS 运行中升级测试。JoySheet 实窗使用模拟包信息，验证 GitHub 联网检查与模式保存。
- Ubuntu 24.04 x86_64 WSL 通过 12 项更新器测试和 38 项打包与发布测试，包含用测试 ELF 生成 DEB、构建 RPM 并回读文件摘要与权限。
- ARM64、LoongArch64、RISC-V 64 GC、PowerPC64LE 分别在 QEMU 下通过 11 项更新器测试，跳过需再次启动目标二进制的运行中替换测试。LoongArch64 默认向量指令构建在 QEMU 8.2 下重测出现段错误，按仓库 CI 的 `-C target-feature=-lsx` 配置连续通过四轮。ARM64 测试的本地 Zig 链接器不支持 `--fix-cortex-a53-843419`，该选项只在临时测试构建中省略。
- 新增三种架构均通过三个桌面应用的交叉 `cargo check`。完整桌面应用链接、图形驱动和输入法、系统授权、各平台原生安装升级以及远程 CI 仍需分平台验证。此处没有创建新版本、标签或公开下载。

## 从 v0.2.0 开始的发布规则

- 三产品、CLI、第一方库和工具统一使用根 `Cargo.toml` 的 `0.2.0`；内部精确版本约束和 Cargo.lock 同步更新。
- 后续按正常 GitHub Release 发布，标题为 `JoyWord v0.2.0`、`JoySheet v0.2.0`、`JoyDeck v0.2.0`，不再增加 Preview／预览版，也不设置 prerelease。版本入口拒绝带预发布或构建后缀的版本。
- 产品标签仍分别为 `joyword-v0.2.0`、`joysheet-v0.2.0`、`joydeck-v0.2.0`。历史 `v*` 标签仅映射 Word，不代表三个产品一起发布。
- 先生成普通 release 的临时草稿，全部平台产物、图标、归档结构、SHA-256 和 GitHub 上传摘要校验通过后再公开；最后设置为 Latest。同仓库只有一个 Latest，三个产品以各自标签定位下载。
- 继续使用双语说明、原生六平台矩阵和既有打包／许可门禁。正常 Release 不自动代表未验收功能、签名、公证或所有硬件已经完成验收。
- v0.1.4 等历史预览保留原标签、资产和说明；在 v0.2.0 实际发布前，README 下载表继续指向已存在的 v0.1.4。

实现入口：[发布工作流](../../.github/workflows/release.yml)、[版本路由](../../tools/xtask/product.py)。准备版本与说明不触发公开发布；本次没有创建产品标签或执行发布工作流。

## v0.3.0 时的发布矩阵与 UOS 兼容基线

2026-11-24 起，JoyWord、JoySheet、JoyDeck 在六组系统／架构上拉齐为完全一致的 14 项产物（加 14 份 SHA-256 校验文件，共 28 项资产）：

| 系统／架构 | JoyWord | JoySheet | JoyDeck |
| --- | --- | --- | --- |
| Windows x86_64 / ARM64 | Setup EXE、ZIP | Setup EXE、ZIP | Setup EXE、ZIP |
| macOS Intel / Apple 芯片 | DMG、ZIP 内含 `.app` | DMG、ZIP 内含 `.app` | DMG、ZIP 内含 `.app` |
| Linux x86_64 / ARM64 | DEB、TAR.GZ、ZIP | DEB、TAR.GZ、ZIP | DEB、TAR.GZ、ZIP |

- Linux x86_64 与 ARM64 发布构建切换至 **Debian 10 Buster（glibc 2.28）** 容器基线，覆盖 **UOS 20（glibc 2.28）** 与 **UOS 25（glibc 2.38）**（含 x86_64 与 ARM64）以及 Debian 10–13 / Ubuntu 20.04–24.04。
- 三产品共用 [scripts/package_installers.py](../../scripts/package_installers.py) 生成 macOS DMG 与 xz 压缩（`dpkg-deb -Zxz`）的 Linux DEB，DEB 依赖使用 `libc6 (>= 2.28)` 与 `libgcc-s1 | libgcc1` 等跨发行版通用包名，移除 `libssl3t64` 和 `libc6 (>= 2.39)` 限制。
- [scripts/verify_release_assets.py](../../scripts/verify_release_assets.py) 自动校验全部 28 项资产、Linux 二进制 ELF 最高 GLIBC 符号版本（`<= GLIBC_2.28`）、DEB 非 zstd 压缩与 UOS 兼容依赖字段。UOS ARM64 真机仍按根 AGENTS.md 保留未实机验证说明。

## 历史基线（v0.1.4 / v0.2.0）

截至本文日期，三个 v0.1.4 发布均覆盖下面六组系统／架构，每个产物均有 SHA-256 sidecar。

| 系统／架构 | JoyWord | JoySheet | JoyDeck |
| --- | --- | --- | --- |
| Windows x86_64 / ARM64 | Setup EXE、ZIP | Setup EXE、ZIP | Setup EXE、ZIP |
| macOS Intel / Apple 芯片 | ZIP 内含 `.app` | DMG、ZIP 内含 `.app` | ZIP 内含 `.app` |
| Linux x86_64 / ARM64 | TAR.GZ | DEB、ZIP | ZIP |

核对来源：[Word v0.1.4](https://github.com/willmove/joyoffice/releases/tag/joyword-v0.1.4)、[Sheet v0.1.4](https://github.com/willmove/joyoffice/releases/tag/joysheet-v0.1.4)、[Deck v0.1.4](https://github.com/willmove/joyoffice/releases/tag/joydeck-v0.1.4) 和当前 workflow。Linux 发布构建使用 Ubuntu 24.04；包格式、CPU 架构和动态库最低要求是三个不同维度。

## 建议优先扩展的安装格式

以下均为候选，尚未接入发布矩阵。

| 优先级 | 候选产物 | 可扩展的安装渠道 | 主要实施条件 |
| --- | --- | --- | --- |
| P1 | 三产品 AppImage；x86_64 / ARM64 | 更便捷的跨发行版便携分发 | 确定较低系统构建基线、收集允许携带的依赖、核对 Vulkan／图形驱动和运行时加载；不保证运行于所有 Linux |
| P1 | 三产品 Flatpak；x86_64 / ARM64 | 有 Flatpak 环境的发行版、后续 Flathub 渠道 | 选择 runtime，接入文件／打印等 portal、中文字体、输入法、GPU、剪贴板和外部 helper；分别验证沙箱内 CLI／自动化能力 |
| P2 | macOS PKG | macOS 安装体验与管理部署 | 复用现有 app bundle，继续跟踪签名、公证、系统打开文档和卸载 |
| P2 | Windows MSI／MSIX | 企业部署、包管理和可选 Store 渠道 | 现有 EXE 已覆盖两种架构；额外格式按部署需要做，处理签名、注册身份、升级／回退及 CLI／外部文件访问 |
| P3 | Homebrew、WinGet、Scoop、APT／RPM 仓库 | 自动发现、安装和升级 | 建立稳定下载、校验、元数据和升级策略；属于分发渠道，不增加 CPU 架构 |
| P3 | 玲珑等国产桌面分发格式 | 支持对应运行时的 Deepin／UOS 桌面 | 按运行时／架构另做打包与集成验证，不从通用 Linux 构建推断兼容 |

兼容较老发行版应单独立项：先评估更低的 glibc／libstdc++／OpenSSL 等构建基线，再验证目标发行版的实际动态依赖及图形环境。把 Ubuntu 24.04 二进制装入 DEB、RPM 或 AppImage，并不会自动降低其 ABI 要求。[AppImage 官方建议](https://docs.appimage.org/introduction/concepts.html#build-on-old-systems-run-on-newer-systems)是在目标范围内较老的系统上构建；[Flatpak runtime](https://docs.flatpak.org/en/latest/basic-concepts.html#runtimes)提供跨发行版依赖基础，但仍需应用适配与沙箱验证。

## 新系统／架构的可行性顺序

| 顺序 | 候选 | 仓库已有基础与缺口 | 建议交付方式 |
| --- | --- | --- | --- |
| 1 | Linux LoongArch64、RISC-V 64、PowerPC64LE | 三产品已接入交叉检查与可选原生打包 | 补原生构建和系统升级验证，分别记录 QEMU 与真机证据 |
| 3 | Alpine／musl Linux，先 x86_64 / ARM64 | 当前 Linux 包使用 glibc 系统构建，不能直接假定兼容 musl | 优先验证独立 CLI 的依赖与链接方式；静态链接范围和桌面动态库需求以实际产物为准 |
| 3 | Linux ARMv7、s390x | 当前产品没有相应桌面包和完整依赖验证；32 位还有地址空间限制 | 有明确用户需求时优先交付 CLI／文档处理工具，桌面另作可行性验证 |
| 4 | FreeBSD 等 BSD 桌面 | Rust 目标存在不代表现有 GPUI 后端、系统 API 或打包脚本可直接使用 | 需要平台移植；先核对 CLI、字体和系统调用，再评估桌面，不能只添加矩阵项 |
| 另立项目 | Android、iOS／iPadOS、鸿蒙、浏览器 | 当前是原生桌面应用；UI、输入、窗口／文件权限和分发模型均需重新适配 | 复用核心引擎并开发对应前端；不纳入本轮桌面安装格式扩展 |

[Rust 目标支持表](https://doc.rust-lang.org/rustc/platform-support.html)只能证明编译器目标的支持级别，不能替代 JoyOffice 的依赖与运行验收。现有 `cargo xtask package --headless` 尚未实现，LoongArch／RISC-V 的 CLI 单独分发也需要补打包入口、资产校验和发布说明。飞腾／鲲鹏等 ARM64 和海光／兆芯等 x86_64 设备通常优先沿用已有 CPU 目标，按具体系统、驱动及 CPU 指令基线补兼容验证；旧 MIPS 龙芯不能使用 LoongArch 包。

保留六组现有包作为每次 release 的必需矩阵，新增平台单独定义产物与验证条件。信创真机暂不可用时继续开发及自动验证，按根 AGENTS.md 保留“真机未验证”，不阻塞现有平台发布。

## 历史验证（v0.2.0）

- `python3 -m unittest discover -s tools/xtask -p 'test_*.py'`：17 项通过，含产品版本路由及带后缀／非规范版本拒绝。
- `PYTHONPATH=scripts/tests python3 -m unittest test_release_workflow test_verify_release_assets test_package_archive test_package_windows test_release_archive_members`：29 项通过。工作流测试执行实际 Bash 步骤并使用本地 GitHub CLI 替身，覆盖三产品普通草稿创建／续跑／公开，以及已公开、预发布草稿和说明不匹配时拒绝修改。
- `cargo metadata --locked --offline --no-deps --format-version 1`：61 个第一方 workspace 包均为 0.2.0；逐条核对 Cargo.lock，第三方版本、来源、checksum 及依赖记录不变。
- `cargo check --locked --offline -p joyoffice-xtask`、Word／Deck 文档门禁、10 个发布 Bash 块语法检查和本次文档本地链接检查通过。

本次验证针对版本与发布策略，没有构建六平台新发布包、执行真实 GitHub 发布或增加 GUI／信创真机验收。新增格式和架构仍为上文候选。
