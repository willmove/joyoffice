# JoyOffice v0.5.0 本机集成验证

2026-12-14，验证源码提交 `ab131df3`。本轮在 Lenovo 21TL、Windows 11 x86_64 和 Rust 1.98.1 上运行；桌面程序为本机 debug 构建。三个产品使用隔离配置和 `target/v050-native-20261214/` 下的临时文件，通过 Windows 实际窗口及系统合成输入操作；这不等同于物理键盘或系统输入法验收。

## 自动检查

| 检查 | 结果 |
| --- | --- |
| `cargo xtask check joyword` | fmt、产品范围严格 Clippy 通过；4,209 项测试通过，2 项忽略 |
| `cargo xtask check joysheet --validation` | fmt、严格 Clippy 通过；1,551 项测试通过，1 项忽略 |
| `cargo xtask check joydeck --validation` | 来源、依赖、文档、fmt 和严格 Clippy 通过；1,133 项测试通过 |
| `cargo clippy --workspace --locked --lib --bins --features joydeck/validation,joysheet/automation -- -D warnings` | 通过 |
| `cargo test --workspace --locked --features joydeck/validation,joysheet/automation` | 6,826 项测试通过，3 项忽略 |

产品测试数包含各产品使用的公共库，不能直接相加为去重后的工作区测试数。完整日志保存在本机被忽略的 `target/v050-check-*.log`、`target/v050-workspace-production-clippy.log` 和 `target/v050-workspace-test.log`。

工作区全目标严格 Clippy 命令 `cargo clippy --workspace --locked --all-targets --features joydeck/validation,joysheet/automation -- -D warnings` 未通过。Word 测试代码触发 `unwrap`、`expect`、`panic` 和无效转换等告警；例如 `joyword-model/src/tests.rs:993` 的 `panic!` 在本轮之前的 `origin/main` 中已经存在。Word 产品检查按工程工具既定范围对库和二进制运行严格 Clippy，避免将这些测试夹具告警视为生产代码通过；联合生产目标检查另行通过。完整失败日志为本机 `target/v050-workspace-clippy.log`。

`python scripts/check_docs.py`、版本路由及打包工具测试通过；三个产品的 `v0.5.0` 标签均路由到对应应用和 CLI。Cargo 元数据确认 66 个第一方工作区包均为 0.5.0，锁文件的 898 个第三方来源／版本／校验和条目保持不变。发布工具测试中的两个 POSIX shell 用例及产物检查中的两个 `dpkg-deb`／`ar` 用例因 Windows 环境按条件忽略。

## Windows 实际窗口

| 产品 | 实际操作与读回 |
| --- | --- |
| JoyWord | 打开 DOCX 副本，输入文本并确认保存原文件；CLI 独立读回。再编辑并从外部替换原文件，保存冲突对话框拒绝覆盖，散列与外部文件一致；“另存为”副本独立读回两处新增文本。 |
| JoySheet | 打开 XLSX 副本，输入 `123` 和 `=A1*2`，画面计算为 `246`；保存后 CLI 读回数值和公式。再输入 `777` 并从外部替换原文件，冲突对话框拒绝覆盖；另存副本的三个值及公式独立读回。 |
| JoyDeck | 打开三页 PPTX 副本，新建一页并保存，CLI 读回四页。再新建一页并从外部替换原文件，冲突对话框拒绝覆盖；另存副本独立读回五页。 |

冲突测试分别比较了磁盘原件与外部替换文件的完整字节。副本、隔离配置及 JoyDeck 启动日志保存在本机被忽略的 `target/v050-native-20261214/`，不作为源码检出必需文件。

| 本机测试文件 | SHA-256 |
| --- | --- |
| JoyWord GUI | `412225d8adf9847f8eeeecb5a70b6e5ffb801dfd3e7188827de2e5b6e190a4b4` |
| JoySheet GUI | `d5e2deb0bb8598e30dce2bb3d4e04d30eed9c87316ae8e2950b4410799b599a2` |
| JoyDeck GUI | `717fbf1be1eabe974e874b07566670e5d1f1f3f79975c8678376b61a9159152f` |
| Word 冲突副本 | `10c1ae2e2095032f63342d61b21134b27c1fe266a8b20fde960b4441b9f61c87` |
| Sheet 冲突副本 | `c5372f1091840b7342528fe9c59e024a4d4ff3256e571e13c54daa5edfd90b63` |
| Deck 冲突副本 | `ee949b09fcae68eb2947ce53254583bd0a9df9195971d8291e28768f3bafc053` |

本轮未执行其他系统／架构实机、完整输入法与读屏、物理打印、安装器或正式发布产物验收；未创建发布标签。
