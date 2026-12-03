# JoyDeck 放映链路替换

本轮替换三处生产实现。运动路径按 PresentationML 命令流式解码并按弧长采样，旧预设路径数据和有效前缀恢复继续兼容。时间缓动以归一化速度曲线计算加速、匀速和减速段，保留已有弹跳节奏。转场网格统一由齐次权重计算屏幕位置，并对纹理及角点透明度做双线性插值。生产编译中带 DeckCraft 来源映射的 Rust 文件由 104 降到 101。 [运动路径](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-oe376/20acd8bd-6ba0-461d-ae9f-f7e0f90e1ff7) · [时间缓动](https://www.w3.org/TR/REC-smil/smil-timemanip)

- 两份 PowerPoint 路径运动样本的点击顺序和 22 帧与冻结版一致。对象、单词和字符 Morph 的 21 帧也与冻结版一致。
- 在 Windows Intel Arc Vulkan 比对 64×36 和 193×109 共 1,850 帧，GPU／CPU 最大通道差为 1。两种尺寸的 CPU 帧清单与冻结版一致。
- Windows 桌面完成插页、撤销重做、保留另存及独立进程重开，原幻灯片 XML 逐字节保留。PowerPoint 16 回存 5 份运动动画和 Morph 样本，冻结版和本版重开通过。
- 17 份交换样本通过 234 次读取及 100 个写出，50 对解包数据一致。
- 工程门禁通过 1,107 项测试。交互打印实际落盘及依赖许可原件缺口仍开放。

[帧对照、包交换和来源审计](regression.json)
