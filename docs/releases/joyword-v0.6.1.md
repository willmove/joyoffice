# JoyWord v0.6.1

## English

This release improves tracked changes and Chinese document layout in the desktop editor and `joyword-cli`.

- Rejecting inserted footnotes, endnotes, hyperlinks, equations, fields, captions and tables now restores the original text. We checked all seven cases after saving in Microsoft Word and WPS Writer.
- Tables of contents and link targets use the revised headings and skip deleted entries while changes are pending.
- Character spacing and line placement now follow the Chinese document grid more closely. In the A4 test with 28 characters per line and 22 lines per page, character 1,233 starts page three. Mixed Chinese and Latin text can still differ slightly from Word.

Windows offers Setup EXE and ZIP, macOS offers DMG and ZIP, and Linux offers DEB, RPM, TAR.GZ and ZIP. Each format comes in x64 and ARM64 builds with SHA-256 checksums. If you use JoyWord v0.5.0, install this release manually once to resume in-app updates. [Compatibility tests](https://github.com/willmove/joyoffice/blob/joyword-v0.6.1/docs/joyword/r8/REVIEW-061.md)

## 中文

本次更新改进了桌面编辑器和 `joyword-cli` 的修订处理与中文公文排版。

- 拒绝插入的脚注、尾注、超链接、公式、域、题注和表格后，可恢复原文。七类样本均经过 Microsoft Word 和 WPS 文字另存复验。
- 修订未决时，目录和链接目标采用修订后的标题，跳过已删除的条目。
- 改进中文文档网格的字距和行位置。在每行 28 字、每页 22 行的 A4 样本中，第 1,233 字进入第三页。中西文混排与 Word 仍有少量位置差异。

Windows 提供 Setup EXE 和 ZIP，macOS 提供 DMG 和 ZIP，Linux 提供 DEB、RPM、TAR.GZ 和 ZIP。各格式均提供 x64 与 ARM64 版本和 SHA-256 校验文件。仍在使用 JoyWord v0.5.0 的用户请手动安装一次，此后可继续使用应用内更新。[兼容性实测](https://github.com/willmove/joyoffice/blob/joyword-v0.6.1/docs/joyword/r8/REVIEW-061.md)
