# JD-308、704、804 读屏与跨平台媒体检查

## 中文读屏

2026-12-29 在 Windows x64 前台运行 JoyDeck 深色窗口 930 × 760，使用 [NVDA 2026.1](https://api.nvaccess.org/releases/2026.1/documentation/en/userGuide.html) AMD64 便携版，禁用附加组件、隔离配置，语言 zh_CN。eSpeak NG 的本次测试音量设为零，记录 NVDA 发送给合成器的文本。系统音量保持原值。原始日志不入库。

[朗读序列](speech.json)记录 12 条预期文本。使用三系列四类别的柱形图，第二类的前两个值为 9 和 4.1。在备注可见时从「图表设计」开始。

1. 单击备注，再点「编辑数据」。NVDA 先报告备注和「编辑数据 修改系列名、类别和数值。」，随后报告「图表数据 · 3 系列 / 4 分类」对话框和系列 1 编辑框。
2. 单击第二类第一系列，按 Tab 再按 Shift+Tab。依次报告「类别 2，系列 1」值 9、「类别 2，系列 2」值 4.1、原格值 9。中间一步另由 [Windows UIA](../../../../scripts/joydeck/check-grid-focus.ps1) 核实唯一焦点。窗口工具静态字段仍显示备注，读屏实际收到的焦点事件与 UIA 一致。
3. Esc 后报告「编辑数据，按钮」。按 Enter 重开，重新报告对话框和首格。点击「应用」后再次报告「编辑数据，按钮」。两个版本使用同一三系列文件及相同鼠标位置。旧版的名称和描述相同，NVDA 会报告「编辑数据 编辑数据」。集成版改为说明可编辑的字段，鼠标提示和两次键盘回焦的名称均只出现一次。回归会拒绝旧版重复播报。

使用仅含测试稿的短时会话，以 NVDA 的输入输出日志级别 12 采集上述步骤。执行 `python -X utf8 docs/joydeck/evidence/R8-NVDA-MEDIA/verify.py <日志路径>`。脚本仅输出固定样本中的允许字段，拒绝错误值、错焦或缺少任一回焦。详细日志可能包含屏幕上的其他内容，请勿提交。未验收实际发音、其他读屏器及完整键盘矩阵。

## 媒体

2026-12-30 补验发现 [macOS 的首个实际执行](https://github.com/willmove/joyoffice/actions/runs/52548448058/job/162666768308)已经生成 Swift 辅助程序，但 Cargo 在 `build/joydeck-shell/<16 位哈希>/out` 中运行测试。旧逻辑只从同目录和 `deps` 查找，因而漏掉上层构建目录。[查找逻辑](../../../../crates/joydeck-shell/src/helpers.rs)现识别这两种 Cargo 测试目录，并保留应用包内同目录优先。回归同时拒绝其他包名、错误哈希和任意目录。该修复不改变缺少后端时的失败条件。

[桌面 CI](../../../../.github/workflows/ci-joydeck.yml) 在 Linux x64、ARM64 安装 FFmpeg，macOS 用现有产品命令构建 AVFoundation 辅助程序，Windows 使用 WPF。桌面作业设置 `JOYDECK_REQUIRE_MEDIA=1`。在该模式下缺少播放器或解码工具会导致测试失败。普通无界面构建仍可不携带本机解码器。

- [嵌入媒体](../../../../crates/joydeck-shell/tests/insert_media.rs)把本地 WAV 和 MP4 插入同页，保存重开后点第二个海报。要求合成帧的时标前进且像素与底图不同。
- [播放回归](../../../../crates/joydeck-shell/tests/playback_phase_c.rs)校验实际后端、时长、音视频轨、播放暂停、定位前后帧差、损坏输入和三种独立音频。
- [切换声音](../../../../crates/joydeck-shell/src/show_sound.rs)从 Windows 扩展到 Linux 和 macOS，要求静音播放时钟前进、暂停、继续、跨无声页、定位到 4.6 秒、实际到达流末端再循环及停止。Windows 托管机若无音频设备，只有指定 WPF 错误会转入无设备回归，验证单次失败后换页正常。此时不计作原生音频播放成功。

本机 Windows 开发构建执行 `cargo xtask check joydeck --validation` 和 `cargo xtask build joydeck`，独立分支修复后 1,252 项通过、0 失败、1 个 NSIS 安装升级用例默认忽略。真实 WPF 走到流末端并重启成功。另见[集成复验及端点电平](../../../joyoffice/validation/20261229-joydeck-layout/README.md)。运行器结果只证明相应后端在该环境中的自动化表现，实体扬声器、蓝牙切换与多屏仍需实机补验。
