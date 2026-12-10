# JoyDeck 不透明渐变边缘

对横向、纵向和反向原生渐变的暗端加密取样，对应 Windows PowerPoint 16 的原生 PNG。暗端不再用跨度较大的线性区间代替。黑白横向最大通道误差从 12 降至 2，黑白纵向从 11 降至 2，红蓝从 12 降至 3。蓝橙仍为 3。原样本中七页的像素逐字节保持一致，包括透明度、内缩及多色标。

Windows 桌面插页、撤销重做、保留另存和重开通过，前 11 页 XML 保持原字节。PowerPoint 16 回存并由冻结 14cbb296 与当前版读回。Windows 生产路径仍有 109 个带 DeckCraft 来源映射的运行时文件。

另查 Software Heritage，Pathfinder 元数据所列精确提交未收录。现存匹配源码树及两份上游许可原文继续作为证据。

[像素、Windows 和来源审计](regression.json)
