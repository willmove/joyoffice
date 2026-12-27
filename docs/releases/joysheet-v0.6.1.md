# JoySheet v0.6.1

## English

This release improves financial calculations, regional formats and XLSX file properties in the desktop spreadsheet editor and `joysheet-cli`.

- Fixed depreciation in `AMORDEGRC` and accrued interest in `ACCRINT`. Tests matched Excel across 12,412 cases covering both the 1900 and 1904 date systems.
- Cell displays and `TEXT` now respect explicit locale tags for month names, weekdays and time markers in Simplified and Traditional Chinese, English, Japanese and Korean. Some WPS results differ from Excel.
- XLSX export preserves creation time, modification time and the last editor. Saving edits updates the session's modification details only after the file is written successfully.

Windows offers Setup EXE and ZIP, macOS offers DMG and ZIP, and Linux offers DEB, RPM, TAR.GZ and ZIP. Each format comes in x64 and ARM64 builds with SHA-256 checksums. [Financial tests](https://github.com/willmove/joyoffice/blob/joysheet-v0.6.1/docs/joysheet/validation/20261226-financial.md) · [Regional formats](https://github.com/willmove/joyoffice/blob/joysheet-v0.6.1/docs/joysheet/validation/20261226-regional-formats.md)

## 中文

本次更新改进了桌面表格编辑器和 `joysheet-cli` 的财务计算、地区格式和 XLSX 文件属性。

- 修复 `AMORDEGRC` 折旧和 `ACCRINT` 应计利息计算。覆盖 1900 和 1904 两种日期系统的 12,412 项样本均与 Excel 一致。
- 单元格显示和 `TEXT` 函数按显式地区标记显示月份、星期和上下午，覆盖简繁中文、英语、日语和韩语。WPS 与 Excel 的部分计算和显示结果仍有差异。
- XLSX 导出保留创建时间、修改时间和最后修改人。保存编辑内容时，文件写入成功后才会更新会话中的修改信息。

Windows 提供 Setup EXE 和 ZIP，macOS 提供 DMG 和 ZIP，Linux 提供 DEB、RPM、TAR.GZ 和 ZIP。各格式均提供 x64 与 ARM64 版本和 SHA-256 校验文件。[财务计算实测](https://github.com/willmove/joyoffice/blob/joysheet-v0.6.1/docs/joysheet/validation/20261226-financial.md) · [地区格式实测](https://github.com/willmove/joyoffice/blob/joysheet-v0.6.1/docs/joysheet/validation/20261226-regional-formats.md)
