# JoyWord v0.6.0

## English

JoyWord, JoySheet, and JoyDeck now ship together at version **0.6.0**. Each JoyWord package includes the desktop document editor and `joyword-cli`.

- The suite upgrades to GPUI Kit 1.1.0 on the official GPUI 0.3.0 backend, refreshing the window, input, and rendering stack shared by all three apps.
- Markdown documents render with rich formatting and edit source-preserving: equations and Mermaid diagrams are rendered offline and can be edited in place in JoyWord's native page editor, with visual and LaTeX equation editors and fine strokes retained at low zoom.
- An opt-in document-tabs and multi-window mode is available from **File → Options**; it is off by default, so documents keep opening in separate windows.
- JoyWord now starts on a blank document.
- Desktop packages bundle the versioned GPUI Kit, Taffy, and XIM license texts.
- This is the first JoyWord release using the shared `-release` package names. The v0.5.0 updater only recognizes the old names, so download this release manually once; in-app updates resume from the next release.

Choose Windows Setup EXE or ZIP (x64/ARM64), macOS DMG or ZIP (Apple silicon/Intel), or Linux DEB, RPM, TAR.GZ, or ZIP (x64/ARM64). Each download has a SHA-256 checksum file. See the [GPUI Kit 1.1.0 upgrade record](https://github.com/willmove/joyoffice/blob/joyword-v0.6.0/docs/joyoffice/GPUI-KIT-1.1.0-UPGRADE.md) for the source adaptations and verification scope of the new UI runtime.

## 中文

JoyWord、JoySheet 和 JoyDeck 本次统一发布 **0.6.0**。每个 JoyWord 软件包均包含桌面文档编辑器和 `joyword-cli`。

- 套件升级到 GPUI Kit 1.1.0 与官方 GPUI 0.3.0 后端，刷新三款应用共用的窗口、输入与渲染栈。
- Markdown 文档支持富文本渲染与保留源码的编辑：公式与 Mermaid 图离线渲染，并可在 JoyWord 原生页面编辑器中就地编辑，提供可视化和 LaTeX 公式编辑器，低缩放下保留细笔画。
- 可在**文件 → 选项**中开启文档标签页与多窗口模式；默认关闭，文档仍按独立窗口打开。
- JoyWord 启动时默认新建空白文档。
- 桌面包随附带版本号的 GPUI Kit、Taffy 和 XIM 许可文本。
- 这是 JoyWord 首次使用带 `-release` 的统一包名。v0.5.0 的更新器只识别旧命名，请手动下载安装本次更新一次，之后的版本可继续使用应用内更新。

Windows（x64／ARM64）提供 Setup EXE 和 ZIP，macOS（Apple 芯片／Intel）提供 DMG 和 ZIP，Linux（x64／ARM64）提供 DEB、RPM、TAR.GZ 和 ZIP。每个下载均附 SHA-256 校验文件。新 UI 运行时的源码适配与验证范围见 [GPUI Kit 1.1.0 升级记录](https://github.com/willmove/joyoffice/blob/joyword-v0.6.0/docs/joyoffice/GPUI-KIT-1.1.0-UPGRADE.md)。
