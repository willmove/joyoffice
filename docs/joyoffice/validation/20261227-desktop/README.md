# UOS 25 桌面回归与兼容性续验

2026-12-27，基于 `9adb320a` 及上轮修复。实机仍为 [UOS 25 专业版、DDE / X11、125%](../20261227-061-uos/README.md)。桌面自动化使用隔离的文稿和配置。

## X Present 漏采

[原始样本、程序指纹和事件计数](presentation.json) 来自已发布的两版 Linux x86_64 程序。沿用原来的观察器并加日志，重现 Deck 校准或匹配超时。Sheet 的 100 行和 10 万行测试分别有 91 / 145 和 88 / 161 个事件因时间戳稍早于 UST 被丢弃，最大偏差为 0.211129 ms。原逻辑会等待后面的重绘，p95 达 1,822.39 和 1,410.98 ms。

[观察器](../../../../scripts/desktop_frames/xpresent.c) 同时发送 UST、收到事件时的单调时钟与像素哈希。[匹配器](../../../../scripts/desktop_frames/__init__.py) 仅在 UST 领先不超过 1 ms 时取收到时刻，拒绝更大偏差和超过 16 ms 的旧帧。跳过未呈现的 pixmap，保留每个命令的时间下界和目标像素哈希。Deck 用编辑后稳定画面校准，不再依赖查询状态触发新一帧。macOS 仍直接使用 WindowServer 时间，本次只验证解析分支。

| 正式版本 | Deck 媒体页 | Sheet 100 行 | Sheet 10 万行 |
| --- | ---: | ---: | ---: |
| 0.6.0 | 54.94 / 55.39 | 42.75 / 46.64 | 117.80 / 117.60 |
| 0.6.1 | 60.63 / 58.67 | 48.50 / 50.07 | 118.59 / 130.96 |

表中为两轮各 20 次的 p95（毫秒）。12 组 240 个样本均完成，最大修正量 0.218 ms，过期与无效事件均为 0。使用同一批二进制修正了观察偏差，未据此推断产品提速。窗口裁剪读取发生在事件交付后，无法证明物理面板响应时间。GPU 资源消耗、更多设备及物理输入仍待验证。

在有 X11、Xpresent 开发库和 xdotool 的环境，从仓库根目录重新编译观察器。环境变量 DECK、SHEET 分别指向待测 GUI 可执行文件。每次运行使用新输出目录。

```sh
out=$(mktemp -d)
cc -O2 -Wall -Wextra -Werror scripts/desktop_frames/xpresent.c -lXpresent -lX11 -o "$out/xpresent"
python3 scripts/joydeck/measure-presentation.py "$DECK" "$out/xpresent" "$out/deck"
for rows in 100 100000
do
    python3 scripts/joysheet/measure-presentation.py "$SHEET" "$out/xpresent" "$out/sheet-$rows" --rows "$rows"
done
```
