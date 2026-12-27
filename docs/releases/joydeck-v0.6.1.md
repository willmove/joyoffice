# JoyDeck v0.6.1

## English

This release improves editing, slide timing and PowerPoint compatibility in JoyDeck. Each package includes the desktop editor and `joydeck-cli`.

- Use Format Painter, reset placeholder geometry and change text case from the Home tab.
- When you paste styled text into another presentation, JoyDeck keeps web links and prevents internal links from jumping to unrelated slides with the same ID.
- Timed slide shows carry elapsed time across multiple slides, even if a single update spans several transitions.
- PPTX export keeps comments attached to the right objects and avoids duplicate threads in PowerPoint. Older viewers may hide modern comments. JoyDeck preserves imported table and chart rotations and blocks unsupported rotation edits.

Windows offers Setup EXE and ZIP, macOS offers DMG and ZIP, and Linux offers DEB, RPM, TAR.GZ and ZIP. Each format comes in x64 and ARM64 builds with SHA-256 checksums. [Playback and PPTX tests](https://github.com/willmove/joyoffice/blob/joydeck-v0.6.1/docs/joydeck/evidence/R9-TIMING-REVIEW/README.md)

## 中文

本次更新改进了 JoyDeck 的编辑操作、放映计时和 PowerPoint 兼容性。每个软件包均包含桌面编辑器和 `joydeck-cli`。

- 在“开始”选项卡中可使用格式刷、重置占位符的位置和尺寸、转换文字大小写。
- 跨文稿粘贴富文本时保留网页链接，避免内部跳转误连到目标文稿中编号相同的幻灯片。
- 自动放映跨过多页时保留已用时间，避免换页后丢失剩余计时。
- PPTX 导出保留批注所指的对象，并修复 PowerPoint 重复显示批注的问题。仅支持传统批注的旧版软件可能无法显示现代批注。导入的表格和图表旋转会保留，无法准确保存的旋转编辑会被阻止。

Windows 提供 Setup EXE 和 ZIP，macOS 提供 DMG 和 ZIP，Linux 提供 DEB、RPM、TAR.GZ 和 ZIP。各格式均提供 x64 与 ARM64 版本和 SHA-256 校验文件。[放映与 PPTX 实测](https://github.com/willmove/joyoffice/blob/joydeck-v0.6.1/docs/joydeck/evidence/R9-TIMING-REVIEW/README.md)
