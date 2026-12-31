# JoySheet v0.6.2

## English

- On macOS, copying and pasting a formula between cells now keeps the formula so the result updates when its inputs change.
- When opening XLSX files on macOS, JoySheet now follows Excel for Mac more closely for conditional calculations, text positions, Chinese currency formatting and engineering functions. Recalculation matched Excel in all 604 cells across eight test workbooks and in 578 additional cases.
- Fixed edge cases in statistical and financial functions, including `BINOM.INV` and `TBILLEQ`, and improved `FORECAST.ETS` calculations for timestamps less than a second apart.

Each download includes JoySheet and `joysheet-cli`. Windows offers Setup EXE and ZIP, macOS offers DMG and ZIP, and Linux offers DEB, RPM, TAR.GZ and ZIP. All formats include x64 and ARM64 builds with SHA-256 checksums.

[Excel for Mac test results](https://github.com/willmove/joyoffice/blob/joysheet-v0.6.2/docs/joysheet/validation/20261228-excel-mac.md) · [Formula and file tests](https://github.com/willmove/joyoffice/blob/joysheet-v0.6.2/docs/joyoffice/validation/20261227-desktop/README.md)

## 中文

- 修复了 macOS 上复制公式后只粘贴计算结果的问题。粘贴后仍保留公式，源数据变化时会重新计算。
- 在 macOS 上打开 XLSX 文件时，条件计算、文本位置、人民币格式和工程函数的处理更接近 Excel for Mac。8 份测试工作簿的 604 个单元格和另测的 578 个样本，重算结果均与 Excel 一致。
- 修复 `BINOM.INV`、`TBILLEQ` 等统计和财务函数在部分边界值上的计算偏差，并改进 `FORECAST.ETS` 对亚秒级时间间隔的处理。

每个软件包均包含 JoySheet 和 `joysheet-cli`。Windows 提供安装程序和 ZIP，macOS 提供 DMG 和 ZIP，Linux 提供 DEB、RPM、TAR.GZ 和 ZIP。各格式均提供 x64 与 ARM64 版本和 SHA-256 校验文件。

[Excel for Mac 重算实测](https://github.com/willmove/joyoffice/blob/joysheet-v0.6.2/docs/joysheet/validation/20261228-excel-mac.md) · [公式与文件交换实测](https://github.com/willmove/joyoffice/blob/joysheet-v0.6.2/docs/joyoffice/validation/20261227-desktop/README.md)
