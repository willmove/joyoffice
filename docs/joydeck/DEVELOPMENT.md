# JoyDeck 开发入口（R9）

<img src="../../assets/brand/joydeck.svg" width="56" height="56" alt="JoyDeck">

只在 JoyOffice 仓库开发，原 joydeck-new 目录退出开发。先读 [交接](../joyoffice/JOYDECK-R9-HANDOFF.md)、[状态](STATUS.md)、[任务](TASKS.md)、[界面对照](UI-PARITY.md)。

```powershell
cargo fetch --locked # fresh checkout before offline dependency gates
cargo xtask check joydeck --headless
cargo xtask check joydeck
cargo xtask run joydeck
cargo xtask package joydeck --release
python scripts/joydeck/check_sources.py
python scripts/joydeck/check_dependencies.py
python scripts/check_gates.py
python scripts/check_docs.py
```

Windows 使用 PowerShell 7，`scripts/joydeck/dev.ps1` 和产品工具会定位 VS 的 CMake。修改根锁、feature 或公共库时同时验证 Word/Sheet 与联合 workspace。

Windows 的 Cargo 构建使用系统 .NET Framework 的 `csc.exe` 和 Windows SDK 的 `UnionMetadata/<版本>/Windows.winmd`，将放映、打印和静态 MP4 导出适配器编入桌面和 CLI。调用相应功能时，JoyDeck 在各次操作的临时目录中运行适配器。打包会核对两个主程序中的适配器字节，并将编译器、SDK 和适配器的指纹写入 `native-helpers.json`。

JoyDeck 采用陶土橙底放映三角标识。Windows EXE、macOS 应用包和 Linux 启动器的图标资源见 [产品标识与图标](../joyoffice/BRANDING.md)。

旧 M* 脚本/报告保留历史含义，不可作为本次产品检查。可用的真实 CLI 回归为 `verify-r1.py`、`verify-r2.py`、`verify-r3.py`、`verify-r4-r5.py`、`verify-r6-r7.py`；见 [R9 验证](evidence/R9/README.md)。
