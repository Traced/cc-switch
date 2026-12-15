# Ubuntu 上的 GPT-6.3 Astra 持续模式

AI Lab 的 Ubuntu amd64 安装包从 4.0.53.4 起提供自动适配。它适用于通过 apt 或 dpkg 安装的 ChatGPT Linux 桌面版。模型目录需要提供 `persistent`，客户端也要允许这个档位。适配器保留原生的选择、保存和键盘操作。对已打开会话调整强度时，保留新会话默认值。

## 首次启用

先安装 AI Lab 的 deb 安装包。在需要此功能的机器上执行一次以下命令。

```sh
sudo cc-switch-effort enable
cc-switch-effort status
```

启用对本机所有桌面用户生效。每次软件包更新 `/usr/lib/chatgpt/resources/webview.asar`，Ubuntu 的软件包管理器 dpkg 都会自动通知 CC Switch 检查新版。CC Switch 主窗口可以关闭。升级时不会强制重启正在工作的客户端，新界面在下次打开 ChatGPT 时生效。手动替换文件、AppImage、Flatpak 和其他系统不触发这项检查。

## 查看结果与还原

`cc-switch-effort status` 显示最近一次检查结果和启用状态。

| 结果 | 含义 |
| --- | --- |
| adapted | 已应用并校验，重复运行会保留相同文件。 |
| preexisting | 已识别先前手动安装的兼容版本，保留原样。 |
| skipped | 无法确认适配条件，原文件未被替换。查看 reason 了解原因。后续升级仍会自动检查。 |
| absent / disabled | 未找到目标文件或尚未启用。 |
| restored / unchanged | 已还原本包写入的内容，或没有可还原的改动。 |

需要重新检查时，可运行 `sudo cc-switch-effort sync`。用 `sudo cc-switch-effort disable` 关闭。关闭或卸载时，仅当文件仍匹配本包保存的校验值才会还原，先前手动安装的版本会保留。

本包只在本机处理选择器文件，检查目标片段唯一性、JavaScript 语法、资源校验值和还原后一致性。它不读取账户、密钥、会话或附件。软件包状态保存在 `/var/lib/cc-switch-ai-lab`。若新版改写了选择器逻辑，需要复核匹配规则。远程会话同步由单独的桌面代理负责。

## 构建验证

在 Ubuntu 24.04 的普通用户环境运行以下命令。第二项测试在临时目录中使用独立的 dpkg 数据库，模拟安装、升级、跳过不兼容版本、恢复及卸载。可设置 `TEST_STOCK_ASAR` 指向 26.1204.51411 的原始资源做逐字节校验。

```sh
python3 -B scripts/ubuntu/test_effort.py
edition=$(node -p 'require("./src/ai-lab.json").version')
bash scripts/ubuntu/test_package.sh "./CC-Switch-$edition-AI-Lab-Linux-amd64.deb"
```
