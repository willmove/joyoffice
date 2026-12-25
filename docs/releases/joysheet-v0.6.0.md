# JoySheet v0.6.0

## English

JoyWord, JoySheet, and JoyDeck now ship together at version **0.6.0**. Each JoySheet package includes the desktop spreadsheet editor and `joysheet-cli`.

- The suite upgrades to GPUI Kit 1.1.0 on the official GPUI 0.3.0 backend, refreshing the window, input, and rendering stack shared by all three apps.
- An opt-in document-tabs and multi-window mode is available from **Settings**; it is off by default, so workbooks keep opening in separate windows.
- Typing formulas with a Pinyin IME no longer corrupts the formula: ASCII formula syntax is routed outside IME composition while text contexts keep composing, Pinyin closing quotes are normalized, and column AutoFit insets now match cell painting.
- Row and column resize cursors are shown on the grid, and the narrow-header rendering and ribbon scrolling issues are fixed.
- Desktop packages bundle the versioned GPUI Kit, Taffy, and XIM license texts.

Choose Windows Setup EXE or ZIP (x64/ARM64), macOS DMG or ZIP (Apple silicon/Intel), or Linux DEB, RPM, TAR.GZ, or ZIP (x64/ARM64). Each download has a SHA-256 checksum file. See the [GPUI Kit 1.1.0 upgrade record](https://github.com/willmove/joyoffice/blob/joysheet-v0.6.0/docs/joyoffice/GPUI-KIT-1.1.0-UPGRADE.md) for the source adaptations and verification scope of the new UI runtime.

## 中文

JoyWord、JoySheet 和 JoyDeck 本次统一发布 **0.6.0**。每个 JoySheet 软件包均包含桌面电子表格编辑器和 `joysheet-cli`。

- 套件升级到 GPUI Kit 1.1.0 与官方 GPUI 0.3.0 后端，刷新三款应用共用的窗口、输入与渲染栈。
- 可在**设置**中开启工作簿标签页与多窗口模式；默认关闭，工作簿仍按独立窗口打开。
- 使用拼音输入法输入公式不再破坏公式内容：ASCII 公式语法在输入法组合外直接录入，文本场景仍保留组合输入，规范拼音右引号，并使列宽自适应的边距与单元格绘制一致。
- 网格的行、列调整显示对应的光标，修复窄窗口表头渲染和功能区滚动问题。
- 桌面包随附带版本号的 GPUI Kit、Taffy 和 XIM 许可文本。

Windows（x64／ARM64）提供 Setup EXE 和 ZIP，macOS（Apple 芯片／Intel）提供 DMG 和 ZIP，Linux（x64／ARM64）提供 DEB、RPM、TAR.GZ 和 ZIP。每个下载均附 SHA-256 校验文件。新 UI 运行时的源码适配与验证范围见 [GPUI Kit 1.1.0 升级记录](https://github.com/willmove/joyoffice/blob/joysheet-v0.6.0/docs/joyoffice/GPUI-KIT-1.1.0-UPGRADE.md)。
