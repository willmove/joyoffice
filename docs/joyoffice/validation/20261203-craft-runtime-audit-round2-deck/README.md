# JoyDeck 渐变插值自研替换

用 PowerPoint 16.0.20625.20142 原生创建并导出 11 页 DrawingML 渐变。用不透明黑白和色对测量线性光插值的分段权重，透明度变化的区间按编码通道和透明度分别取样。保留原始断点，限制大型色标新增的采样点数量。色彩空间换算使用 sRGB 标准传递函数。 [PowerPoint 原生导出接口](https://learn.microsoft.com/en-us/office/vba/api/powerpoint.slide.export) · [sRGB 转换](https://www.w3.org/TR/css-color-4/#color-conversion-code)

六页不透明样本与替换前像素完全一致。五页含透明度的样本中，沿渐变轴比较 PowerPoint 原图，最大单通道误差由 51 降至 6。不透明样本距原生图最大仍有 12 级误差，主要出现在轴的低亮度边缘。

Windows 实测打开 11 页，在编辑器中插入页面、撤销重做、PPTX 另存并启动新进程重开。11 个原幻灯片 XML 原样保留。保留另存和重新生成的输出都在 PowerPoint 16 回存，再由当前和冻结版读回。扩展回归共 17 份样本、234 次读回、100 次写出和 50 对解包逐字节对照。

Windows 两个生产入口仍有 109 个带 DeckCraft 来源映射的运行时文件，按组件记录在台账。Debian 的 seahash 4.1.0 版权文件作为下游来源旁证。该版本的上游独立许可原件、mac 的上游独立许可原件和 Pathfinder 公布的发行提交仍缺。

[实测和生产来源台账](regression.json) · [PowerPoint 样本生成器](author-powerpoint-gradient.ps1)
