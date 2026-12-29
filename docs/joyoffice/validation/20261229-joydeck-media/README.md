# 2026-12-29 JoyDeck 音视频、切换声音、图表样式与焦点

Windows x64，开发构建基于 `64960643`，集成代码 `9baa7dcb`。PowerPoint 16.0 build 20625 与 WPS 演示 12.0 build 12.1.0.30323。对应[缺口清单](../../GAP-BACKLOG-20261225.md) JD-308、503、508、701、704、804。当前记录不适用于已发布的 0.6.1。

## 文件互操作

两款原生应用分别新建五页 PPTX 和带切换声的对照稿。JoyDeck 对每个来源生成下面五份文件，再分别交给两款应用打开、查询对象模型并另存。独立读取另存的包，再用 JoyDeck 读回。[20 组结果](results.json)全部通过。文件标签 MS 代表 PowerPoint。哈希用于追踪这次生成的文件，重复另存时原生应用会改写元数据。

| 文件后缀 | 操作与检查 |
| --- | --- |
| clips | 第 1 页嵌入 WAV，第 2 页嵌入 H.264/AAC MP4。两款应用读出音频和视频，PowerPoint 识别为各 5 秒。另存后两个媒体的 SHA-256 与输入一致 |
| sound | 在 clips 上第 3 页复用同一 WAV，淡化并循环，第 4 页停止前一声音。第 5 页插入柱形图，选样式 42，撤销重做，数值改为 81.25。另存后核对样式号、类别、系列名、所有缓存值与嵌入 XLSX，含 B3 |
| clear | 在 sound 上清除第 3 页播放和第 4 页停止指令，五页均无切换声，前两页媒体和第 5 页图表仍在 |
| once | 将原生对照稿第 3 页的循环关掉，保留 WAV 和第 4 页的停止指令 |
| all | 在干净源稿第 2 页设 WAV 和循环，应用全部，五页均可读回播放与循环标记 |

**组合场景发现的故障。** 同一 WAV 用作页内音频及切换声时，先前两个关系共用包内部件。两种来源文稿在 PowerPoint 都无法打开。只改显示名仍失败，分开部件后两份均可打开。现按用途隔离 `p14:media` 和 `p:snd` 的目标，同类仍可复用。[回归](../../../../crates/joydeck-shell/tests/insert_media.rs)覆盖两种插入顺序和新建、保留保存两条路径。清除切换声只移除播放指令，保留保存不会清洗原包资源。

## 界面和放映

- [本地音视频](../../../joydeck/evidence/R5-INSERT-MEDIA/README.md)支持 PCM WAV、MP3、M4A 和 MP4，单文件至多 32 MiB，去重后媒体总量至多 64 MiB。GPUI 测试窗口通过模拟文件选择器验证取消、WAV 和 MP4 插入。使用仓库[原创样本](../../../../tests/fixtures/joydeck/r6-r7/README.md)。
- 「切换 → 声音」支持无声音、停止前一声音、其他声音及循环至下一声音。无声音允许先前的循环继续，停止指令会终止它。仅接受本地 PCM WAV，至多 16 MiB、1 小时。选择文件后若编辑目标已变更则拒绝应用。放映[独立声音通道](../../../../crates/joydeck-shell/src/show_sound.rs)通过 Windows 静音播放器暂停、重启与停止测试。测试窗口覆盖选择 WAV、循环、停止及清除。文件用例另测应用全部。
- [经典图表样式](../../../joydeck/evidence/R5-CHART-STYLES/README.md)覆盖三类图表与 48 种编号。Windows 930 × 760 深色实窗展开 6 行 8 列图库，选择 42，检查深色底的标题、刻度及图例，保存后再设「停止前一声音」并保存。两款原生应用打开该实窗副本，均读回样式 42 和停止值 1。独立样式部件、快速布局及像素级还原未验收。
- [网格焦点](../../../joydeck/evidence/R8-GRID-FOCUS/README.md)从备注开始逐步对比系统 FocusedElement、窗口中唯一 HasKeyboardFocus 节点和 AutomationId。单击、Tab、Shift+Tab 依次读出 9、4.1、9。Esc 及「应用」均回到「编辑数据」，按 Enter 可重开。[8 步实测和原生读回](desktop.json)通过。窗口工具的 focused_element 字段仍报告备注，实际读屏播报待验。

| 放映实测 | 观察结果 |
| --- | --- |
| PowerPoint | 对两个媒体各调用 Play 和 Pause。WAV 位置从 486 增至 1611 ms，暂停后两次均为 1670 ms。MP4 从 240 增至 1295 ms，暂停后两次均为 1340 ms |
| WPS | COM 的 CurrentPosition 对两项一直返回 1，原生对照也如此。另在前台只读打开 MS-clips，第 2 页 Shift+F5 点按视频，两次观察间隔约 1.1 秒，色块与进度条都变化。返回第 1 页，定位到约 2.6 秒，放大窗口点击扬声器，约 1.4 秒内进度从六成推进至接近末端 |

播放时钟与画面有证据，扬声器实际出声、切换声听感、其他平台和外接设备未验收。WPS COM 进度不作为播放通过的依据。

## 复验

在仓库根目录使用 PowerShell 7。原生交叉验证需要本机两款应用的 COM 接口、Python、python-pptx 1.0.2 和 openpyxl 3.1.5。[脚本](verify.py)调用 [PowerShell](native.ps1)，输出到新建临时目录并保留文稿、导出图与 JSON。前台操作、播放器采样和系统焦点检查需另行执行。

```powershell
cargo xtask build joydeck
cargo xtask check joydeck --validation
python docs/joyoffice/validation/20261229-joydeck-media/verify.py --cli target/debug/joydeck-cli.exe
```

产品检查含格式、Clippy 与测试，1,250 通过、0 失败、1 默认忽略。忽略的是依赖 NSIS 3.11 与指定 Visual Studio 运行库的安装升级测试。R1 至 R7 另验 128 次 CLI 调用及 76 个 MCP 响应。命令核对仍为 329 个上游静态 ID。

公开接口依据见 [SoundEffect.Type 枚举](https://learn.microsoft.com/en-us/office/vba/api/powerpoint.ppsoundeffecttype)、[ChartStyle](https://learn.microsoft.com/en-us/office/vba/api/powerpoint.chart.chartstyle)、[SlideShowView.Player](https://learn.microsoft.com/en-us/office/vba/api/powerpoint.slideshowview.player) 和 [Player.CurrentPosition](https://learn.microsoft.com/en-us/office/vba/api/powerpoint.player.currentposition)。
