# JD-701 自定义动画路径

2026-12-29，Windows x64，基线 `68330b42`。本页仅覆盖 JD-701 的自定义路径创作、预览采样和文件往返。反向转场、完整动画窗格和跨平台放映仍待验收。

本分支通过 JoyDeck 产品构建、`cargo xtask check joydeck --validation`、来源指纹、分层、文档和仓库检查。产品回归共 1,256 项通过，0 项失败。安装升级测试按仓库配置忽略 1 项，需要 NSIS 3.11 和匹配的 Visual Studio 运行库。

## 在 JoyDeck 中绘制

1. 单选一个未锁定的顶层对象，打开「动画 → 自定义路径」。绿色起点固定在对象中心。
2. 在幻灯片内单击添加折点，也可按住左键拖绘。蓝线显示已采集的线段，红点显示终点，浅色引导线跟随指针。按 Backspace 或「删除末点」可以逐点回退。
3. 双击、按 Enter 或用「完成绘制」提交。默认单击开始，时长 2 秒。按 Esc、「取消」或切出当前标签页会丢弃草稿。
4. 在「动画」中选中对象可查看它最后一条自定义路径。动画窗格中的「重绘路径」替换对应效果的几何，原触发器、延迟和时长保持不变。新增及重绘各占一条撤销记录。「预览」从本页放映，按当前动画的触发方式播放。

[画布交互](../../../../crates/joydeck-ui-gpui/src/free_motion.rs)按屏幕距离采样，拖绘间隔约 4 个逻辑像素，松手时保留相距至少 1 个逻辑像素的末点。创作采用最多 512 点的折线，包含起点，达到上限会提示。重绘不提供贝塞尔控制柄或导入节点逐点拖动。复杂路径仍由既有放映采样器解析，超过创作预算的路径不显示编辑叠层。

[编辑命令](../../../../crates/joydeck-engine/src/content.rs)以对象中心为原点，横纵坐标分别除以页宽、页高，向右和向下为正。首点须为 `[0,0]`，每个分量须在 ±2 页内。坐标量化至小数点后 6 位，相邻点不能重合。[模型](../../../../crates/joydeck-model/src/motion.rs)输出 `M 0 0 L … E`。交互参照 [PowerPoint 自定义路径操作](https://support.microsoft.com/en-gb/powerpoint/add-a-motion-path-animation-effect)，文件语义参照 [PresentationML AnimateMotion](https://learn.microsoft.com/en-us/dotnet/api/documentformat.openxml.presentation.animatemotion?view=openxml-3.0.1)。

## 原生应用对照

本机 PowerPoint 16.0，Build 20625，及 WPS 演示 12.1.0.30323 各生成两份单页文稿。页宽高 960 × 540 pt，矩形左上角为 (120, 140) pt，尺寸 130 × 74 pt，文本为「销售部」。每个应用各有一份无动画样本和一份设置了 2 秒自定义路径的样本。后者由 COM 的 `MainSequence.AddEffect` 和 `MotionEffect.Path` 设置。

两款应用的 COM 样本都将路径写成带有可见性设置的 `presetClass="entr"`、`presetID="0"`。原读入逻辑会将它归入进入效果。[识别逻辑](../../../../crates/joydeck-pptx/src/animation_xml.rs)只在该组直接含有一个明确的运动行为，且没有其他对象或不兼容行为时识别为自定义路径。普通飞入等带编号效果不受影响。对于原生文稿中唯一可定位的路径，[保留写回](../../../../crates/joydeck-pptx/src/preserve_motion.rs)只更新对应的 `path`。重绘涉及无法同步的顶点标记、其他未知计时树变化或多个无法安全重建的动画时，保留保存继续拒绝覆盖原始 PPTX，可以另存为 `.joydeck`。

| 对照项目 | 结果 |
| --- | --- |
| JoyDeck 在两款应用样本上新增或重绘，再分别保存为 PPTX 和 .joydeck | 8/8 重开均为一条自定义路径，两个原生样本重绘后的 PPTX 仅改变计时树内的路径值 |
| 四个 .joydeck 通过 `exchange --mode preserve` 导回 PPTX | 4/4 重开后的路径字符串一致 |
| PowerPoint 和 WPS 各自打开上述 4 个 PPTX，读取主序列及每个运动行为，再用 SaveCopyAs 另存 | 8/8 主序列恰有一项，运动行为的路径字符串精确匹配 |
| JoyDeck 读回两款应用另存的 PPTX，再次重绘、保存和重开 | 8/8 坐标精确匹配，屏蔽路径属性值后 `p:timing` 字节完全一致 |

[交叉核验矩阵](matrix.json)记录各次读回路径与文件 SHA-256。列 `application` 为另存应用，`sample` 前缀为初始样本来源，MS 代表 PowerPoint。该对照核验了原生应用实际读写，没有逐帧比对两款原生应用放映的速度曲线。

## 同时刻帧对照

用 `joydeck-cli control` 分别加载两份原生带路径样本，以及从相应无动画样本新增同路径后写出的 PPTX 和 .joydeck。依次执行 `show.start`、`show.action next`，从 0 秒起每次 `show.tick` 前进 0.5、0.5、0.5、0.6 秒，在 5 个时刻用 `show.frame` 输出 960 × 540 图像。对每个来源，两个输出的 RGB 均与 JoyDeck 加载该原生样本的对应帧逐字节一致，20/20 对通过。[帧记录](frames.json)含 RGB 摘要与最小通道值低于 185 的像素外接矩形。

| 来源 | 0 秒左上角 | 0.5 秒 | 1 秒 | 1.5 秒 | 2.1 秒 |
| --- | --- | --- | --- | --- | --- |
| PowerPoint | 119,139 | 213,111 | 377,147 | 513,186 | 580,139 |
| WPS 演示 | 119,139 | 213,111 | 377,148 | 514,186 | 580,139 |

两组矩形均向右移动 461 像素并回到起始高度，与终点横向偏移 `0.48 × 960 = 460.8` 一致。此处所有帧都由 JoyDeck 放映引擎输出。

## 复验

在包含上述矩形的文稿中，第一页目标形状编号为 2。将两份原生样本命名为 `shape.pptx` 与 `path.pptx`，在仓库根目录运行以下命令，另存目标须尚未存在。

```powershell
cargo xtask build joydeck
$evidence = "docs/joydeck/evidence/R7-FREE-PATH"
$cli = "target/debug/joydeck-cli.exe"
& $cli edit shape.pptx --script "$evidence/add.json" --output added.pptx
& $cli edit path.pptx --script "$evidence/redraw.json" --output redrawn.pptx
& $cli content redrawn.pptx
# 用 PowerPoint 或 WPS 另存 redrawn.pptx 为 resaved.pptx 后再次重绘
& $cli edit resaved.pptx --script "$evidence/second.json" --output second.pptx
& $cli content second.pptx
cargo test --locked -p joydeck-ui-gpui --lib free_motion
cargo test --locked -p joydeck-shell --features native-transitions --test editing free_path
cargo xtask check joydeck --validation
```

[GPUI 窗口回归](../../../../crates/joydeck-ui-gpui/src/free_motion_tests.rs)用测试窗口验证真实按钮、键盘和指针事件。包括点击和拖绘、退点、Esc、切换功能区取消、Enter、双击、重绘、撤销重做。该测试不代替实机桌面人工验收。

[编辑和放映回归](../../../../crates/joydeck-shell/tests/editing/free_path.rs)覆盖输入预算、非法空段、预设保护、两种格式重开、原生未知计时保留及有损写回拒绝。播放断言检查起点、1 秒转折点、2 秒后的终点，以及相同播放时刻的演示者当前帧和观众缓存输出。路径动画使用相同的栅格帧，未据此验收独立 GPU 转场。
