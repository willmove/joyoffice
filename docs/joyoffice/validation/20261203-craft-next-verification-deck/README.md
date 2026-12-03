# JoyDeck 文字 Morph 替换

单词和字符 Morph 按段落及字形单元分词。重复词按出现次序配对，同词内逐字形核对字体、颜色、透明度、描边和模拟样式。字形外观发生变化时按两端样式交叉渐变。新增用例覆盖同一个词内首字形一致而后续字形变色的场景。生产编译中仍有 DeckCraft 来源映射的 Rust 文件由 105 降到 104 个。

## 放映、PowerPoint 16 和 Windows 验证

对象、单词和字符 Morph 各比较起点、中间及终点的七帧。本版 21 帧分别与冻结版及上一版逐字节一致。54 帧网纹栅格与上一版一致。Windows 桌面在单词样本中执行新增页、撤销重做、保留另存及独立进程重开。原有两份幻灯片 XML 原样保留。PowerPoint 16.0.20625.20142 回存三份原生 Morph 样本及桌面另存件，冻结版与本版重开对照通过。完整验证门通过 1,106 项测试。17 份交换样本完成 234 次读取与 100 个写出，其中 50 对解包数据与上一版逐字节一致。

## 许可原件

`mac` 精确发行提交的上游 README 与现存通知逐字节一致，明确声明 Apache。对该提交的历史查询未找到独立许可文件。`seahash` 精确发行提交已定位至 Software Heritage 归档树，尚缺独立通知。`pathfinder_geometry` 精确发行提交仍缺归档证据，两份许可正文已从源码一致的树核对。 [mac README](https://raw.githubusercontent.com/reem/rust-mac/66afc663b68a65633ea165c742b5a9c6734581c2/README.md) · [seahash 精确归档](https://archive.softwareheritage.org/api/1/revision/94b632aeac099031c373599313d5b5f0acbbaec0/)

## Windows 交互打印

本轮使用冻结的独立打印助手和三页打印任务。Windows 电脑操作助手启动时报目录名称无效。截至本轮回归收尾，打印助手尚未返回提交结果，目标位置未出现 PDF。交互打印落盘待验。

[来源、帧散列和兼容性记录](regression.json)
