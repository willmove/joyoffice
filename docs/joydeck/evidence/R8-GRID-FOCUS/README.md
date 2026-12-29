# JD-308、JD-804 图表数据网格焦点

## 问题与修复范围

[上一轮 Windows 实窗](../../../joyoffice/validation/20261229-joydeck/README.md)出现过网格接收输入、辅助功能工具却显示「演讲备注」的现象。复核时，工具在点击类别 2、系列 1 和按 Tab 后也显示备注。该字段本身无法区分 Windows 的系统焦点、工具选择的可编辑节点或其他回退行为。

GPUI Kit 1.1.0 的按钮在鼠标按下时保留原来获得焦点的控件，打开对话框时则记录窗口当前的焦点。先编辑备注再单击「编辑数据」，旧流程可能在对话框关闭后把键盘交还给备注。现在「编辑数据」使用独立且稳定的焦点句柄，打开前成为返回目标。网格在打开时直接聚焦第一格，之后使用 Kit 的输入控件和 Tab 顺序。每格只有一个编辑实体，元素 ID 和辅助功能 ID 共用行列坐标。画布所在的编辑区亦有名称和辅助功能角色。

## 自动回归

[网格测试](../../../../crates/joydeck-ui-gpui/src/chart_grid.rs)使用 GPUI 的测试窗口、实际 Viewer、图表命令、备注输入框及 Kit 对话框。定向运行命令如下。

```powershell
cargo test --locked -p joydeck-ui-gpui --features validation grid_and_notes
```

2026-12-29 Windows x64 开发构建，在 930 × 760 的深色测试窗口中先聚焦备注再点击「编辑数据」。第一格、点击类别 2 系列 1、Tab 到值为 4.1 的类别 2 系列 2、Shift+Tab 返回各步均检查输入控件中的唯一焦点。19 个网格编辑节点和 1 个备注节点的 ID 互不重复。输入 9 后 Esc 取消，备注与文稿修订不变，焦点返回「编辑数据」。再次打开时首格获得焦点，先前的 2.8 未变。点「应用」后也回到「编辑数据」。

单独去除打开前的按钮聚焦后，同一测试的 Esc 返回焦点断言失败，所测网格内导航仍通过。恢复该行后，完整定向测试通过。

该测试读取 GPUI Kit 登记的辅助功能属性和键盘焦点。现有证据能确认退出后的回焦问题，无法确认上次实窗工具在网格打开期间报告备注的原因。

## Windows UIA 复验步骤

在前台打开有三系列、四类别柱形图的演示文稿，显示备注窗格，先让备注获得焦点。依次操作下表控件，在每一步从后台运行[只读检查](../../../../scripts/joydeck/check-grid-focus.ps1)。传入实际测试进程号，多窗口时用 `-Handle` 指定目标窗口。

```powershell
pwsh.exe -NoProfile -File scripts/joydeck/check-grid-focus.ps1 -OwnerProcessId $deck.Id -ExpectedId chart-grid-2-2 -ExpectedValue 4.1
```

| 操作 | 预期 AutomationId |
| --- | --- |
| 单击备注 | `speaker-notes` |
| 在图表设计中打开「编辑数据」 | `chart-grid-0-1` |
| 单击类别 2、系列 1 | `chart-grid-2-1` |
| Tab | `chart-grid-2-2` |
| Shift+Tab | `chart-grid-2-1` |
| Esc 退出，或重新打开后点「应用」 | `chart-data` |

该脚本对比系统 `FocusedElement`、指定窗口内唯一的 `HasKeyboardFocus` 节点与预期 ID，另检查备注节点及可选的输入值。分支验证时桌面锁定。随后在集成构建的 Windows 深色实窗执行上述检查，加测 Esc 后按 Enter 重开，再点「应用」。[8 步原始数据](../../../joyoffice/validation/20261229-joydeck-media/desktop.json)均通过。实窗样本两格为 9 和 4.1。窗口工具的 focused_element 字段始终显示备注，同一时刻 Windows UIA 报告的唯一键盘焦点与可见输入框一致。实际读屏播报尚未验证。
