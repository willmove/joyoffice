# JoyDeck DrawingML 预设网纹自研替换

用 PowerPoint 16.0.20625.20142 按 Office 枚举创建并导出 54 种预设，从齐相的原生重复单元测得遮罩。新的绘制模块使用这些遮罩，负责前景与背景预乘、平铺采样及画布相位。54 页与上一轮逐像素一致。与 PowerPoint 整帧比较仍有既有的网纹边缘采样差异。 [Office 预设枚举](https://learn.microsoft.com/en-us/office/vba/api/office.msopatterntype)

Windows 桌面插页、撤销重做、保留另存和独立进程重开通过，原 54 页幻灯片 XML 保持原字节。保留另存和重新生成均经 PowerPoint 16 回存并由当前和冻结版重开。回存前后按演示顺序核对 54 页的预设值与前后景色。另复验 17 份交换样本，234 次读回、100 次写出、50 对解包输出逐字节一致。

Windows 实际编译输入中的 DeckCraft 映射由 109 个降至 108 个。按发布归档核对 mac 的 12 个文件和 seahash 的 14 个非打包生成文件，其 Git blob 与对应上游树一致。上游树均未发现独立许可原件。 [mac 上游树](https://api.github.com/repos/reem/rust-mac/git/trees/66afc663b68a65633ea165c742b5a9c6734581c2?recursive=1) · [seahash 上游树](https://archive.softwareheritage.org/api/1/directory/0903f041ae9759df8be982b638be18bd3790df63/)

[Windows、PowerPoint 和生产来源台账](regression.json) · [原生样本生成器](author-powerpoint-patterns.ps1)
