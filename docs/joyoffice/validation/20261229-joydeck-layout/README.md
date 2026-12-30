# JoyDeck 图表、路径、读屏与媒体验证

2026-12-29，Windows x64，PowerPoint 16.0 Build 20625、WPS 演示 12.1.0.30323。基线 `68330b42`，图表与路径集成版本 `db4db4c9`，在 `5395dff6` 上补做 NVDA 修改前后对照。本页记录开发构建，不适用于已发布的 0.6.1。

## 图表设计

- [快速布局](../../../joydeck/evidence/R5-QUICK-LAYOUT/README.md)对照原生 `ApplyLayout`，覆盖二维簇状柱形图 8 种、普通折线图 8 种和饼图 7 种。两个程序在本机的参数起点不同，按实际元素核对。含原生源稿、原生另存、插入、撤销重做和再编辑共 230 份检查，其中 92 次导入编辑保留原工作簿字节。
- [现代样式](../../../joydeck/evidence/R5-MODERN-STYLES/README.md)支持柱形 201 和 202、折线 227、饼图 251，每种可选配色 10、11、13。两个原生应用各打开并另存 34 份，68 份副本均由 JoyDeck 检查样式、配色、系列和分类。未知样式只保留，切换图表类型前需先切回经典样式。
- 界面验证使用 930 × 760 深色窗口。打开 PowerPoint 保存的三系列柱形图，选「图表设计 → 全部样式 → 202 · 13」，再选「快速布局 → 布局 5」。图例改为下方数据表，出现纵轴标题。按 Ctrl+S，两个原生程序均读到 202、13、有标题、有数据表、无独立图例。另对布局 2、5、7 执行 202 → 201 → 202，两款程序的 12 次读取均未回退。

### 组合故障与复验

仅核对样式部件 ID 会漏掉一次实际的数据展示故障。两个原生程序可能读到独立样式部件，却以经典样式 2、配色 2 显示图表。标题、图例和坐标轴补齐后，快速布局新建的数据标签、轴标题、次网格或表格仍会触发回退。第一轮 46 份组合稿中，PowerPoint 有 36 份回退，WPS 有 16 份。最后四份失败均为 PowerPoint 的 202 号样式与带数值的布局 2、4。在同一份文件中分别改变文字自适应、标签位置和段末语言，七份对照里只有带 `a:spAutoFit` 的四份读回 202。

[写入逻辑](../../../../crates/joydeck-pptx/src/modern_chart/formatting.rs)为缺失的角色补齐画笔和文字默认值，保留显式格式和已有的文字自适应设置。[Rust 回归](../../../../crates/joydeck-pptx/src/chart_exchange_tests.rs)检查布局 2、5、7 的新建导出和保留原包导出。

[组合矩阵](combinations.csv)每行代表一份输入及两份另存文件。先选现代样式再选布局，或先选布局 4 和现代样式、保存重开后再切换布局。柱形用 202，折线用 227，饼图用 251，配色均为 13。23 种布局 × 2 种顺序共 46 份，原生应用共另存 92 份。138 份的布局元素、JoyDeck 读回的样式和配色全部符合预期，原生另存后的系列名、类别与数值未变。23 次重开后切换布局的嵌入工作簿字节相同。此矩阵不代表所有配色的笛卡尔积、标签避让或像素一致性。

在仓库根目录用 PowerShell 7 复验，输出目录须为新的临时目录。仅使用脚本生成的测试稿。在安装两款程序的 Windows 独立测试会话中，若 WPS 接管了 PowerPoint 的 COM 注册，先启动 PowerPoint 并核实版本。两个程序分开运行，避免同时写同一目标。普通回归可仅执行第一、二行和末行，末行去掉 `--native`。

```powershell
$dir = 'docs/joyoffice/validation/20261229-joydeck-layout'
python -X utf8 "$dir/combinations.py" ./target/chart-check --cli ./target/debug/joydeck-cli.exe
pwsh.exe -NoProfile -File "$dir/read-native.ps1" MS ./target/chart-check
pwsh.exe -NoProfile -File "$dir/read-native.ps1" WPS ./target/chart-check
python -X utf8 "$dir/combinations.py" ./target/chart-check --native --readback ./target/debug/joydeck-cli.exe
```

## 动画路径

[独立对照与样本脚本](../../../joydeck/evidence/R7-FREE-PATH/README.md)包含两来源、两种操作、两个另存程序的 8 次交叉验证，以及 JoyDeck 渲染的 20 对同刻帧。支持顶层单对象、点击折点或拖绘、删除末点、取消、完成、撤销重做和重绘。上限为含起点的 512 个折点，未提供贝塞尔控制柄。

另在 1120 × 800 的 JoyDeck 浅色窗口中打开 PowerPoint 单矩形稿，选择「销售部 → 动画 → 自定义路径」，从中心向右依次点击上、下和接近原高度的三点。按 Enter、Ctrl+S，点击预览并按空格。PowerPoint 和 WPS 分别以只读方式打开同一文件并窗口放映。均读到一个时长 2 秒的效果，路径为 `M 0 0 L 0.189018 -0.107561 L 0.35653 0.145146 L 0.479373 -0.001063 E`。

| 实窗 | 画布宽度约值（像素） | 首尾矩形中心横坐标约值 | 位移占页宽 |
| --- | ---: | --- | ---: |
| JoyDeck | 1973 | 417 → 1363 | 47.9% |
| PowerPoint | 867 | 167 → 582 | 47.9% |
| WPS 演示 | 347 | 187 → 353 | 47.8% |

按窗口画面估读，扣除画布外黑边。手绘稿先上折、再下折、最终回到接近起始高度。该对照验证终点与运动方向，未做三款程序的时钟同步逐帧比较。

## 读屏与媒体

[中文 NVDA 和媒体测试说明](../../../joydeck/evidence/R8-NVDA-MEDIA/README.md)列出采集步骤、12 条预期朗读及无设备处理。NVDA 在备注可见的深色窄窗中正确读出所属系列、类别、数值与退出回焦。记录的是传给合成器的文本。鼠标初次移入时的重复名称已修复，复验合成器输入为「编辑数据 修改系列名、类别和数值。」实际发音、VoiceOver、Orca 和完整键盘矩阵未验。

在 Windows 实窗用 5 秒 PCM 测试音设置首张幻灯片循环切换声。为减少干扰，样本振幅缩至原测试音的六分之一，系统音量及静音设置保持原值。WPF 播放器出现两个会话，第一个空闲。活动会话峰值 0.009153，应用静音后该会话的表头仍有读数。改用 Windows Core Audio 默认播放端点的 `IAudioMeterInformation`，在稳定状态各取 25 次峰值，间隔约 20 毫秒。未录制声音。

| 操作 | 端点峰值约值 | 超过 0.000001 的样本 |
| --- | ---: | ---: |
| 放映前 | 0 | 0/25 |
| 切换声静音 | 0 | 0/25 |
| 按 V 恢复并继续循环 | 0.00003243 | 25/25 |
| 再次按 V 静音 | 0 | 0/25 |

启动初期部分采样为零，本次未测起播延时。独立调用 WPF 播放、静音、恢复、暂停也得到相同的电平变化，暂停后两次位置均为 1.31 秒。端点峰值只说明系统输出信号，未验实体扬声器、听感、蓝牙、热插拔或多屏。

[Linux x64](https://github.com/willmove/joyoffice/actions/runs/52543378008/job/162566672470) 和 [Linux ARM64](https://github.com/willmove/joyoffice/actions/runs/52543378008/job/162566672291) 的桌面作业均通过。两份日志中 `JOYDECK_REQUIRE_MEDIA=1` 生效，视频定位与合成、重开点选第二个海报、压缩媒体预检、切换声暂停循环及停止在普通和 validation 两轮各通过一次。CI 只计自动化，macOS 和 Linux 实体设备仍待补验。

2026-12-30 在 `361d7d88` 同步 [macOS 辅助程序查找修复](../../../joydeck/evidence/R8-NVDA-MEDIA/README.md)。[修复后的桌面回归](https://github.com/willmove/joyoffice/actions/runs/52577781111)以 AVFoundation 后端、非空视频合成帧和真实时钟推进作为验收条件。作业被取消或缺少运行器均不计通过。

## 回归结果

- Windows 开启 `JOYDECK_REQUIRE_MEDIA=1` 运行 `cargo xtask check joydeck --validation` 及 `cargo xtask build joydeck`。格式、Clippy、构建通过，1,270 项通过、0 失败。按仓库默认设置忽略 1 项依赖 NSIS 3.11 及匹配运行库的安装升级测试。
- R1 注册表对账保留 329 个上游 ID。R1 至 R7 共 128 次可执行检查，另有 76 次 MCP 响应通过。20 项工程脚本测试通过。文档和命令矩阵按实际入口更新，父任务状态总数不变。
