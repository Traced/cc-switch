# CC Switch · AI Lab

## Windows、macOS 和 Ubuntu 统一专属版

[GitHub Release](https://github.com/Traced/cc-switch/releases/latest) 每版由同一份源码生成 Windows x64、macOS Apple Silicon、macOS Intel 和 Ubuntu amd64 四个包。在 **设置 → 关于** 核对 AI Lab 版本号，点 **发行说明** 可打开该版本的下载页。

1. 从 [GitHub Release](https://github.com/Traced/cc-switch/releases/latest) 下载对应的压缩包并解压。Windows 把程序放在固定目录，macOS 把 CC Switch.app 移到“应用程序”。Ubuntu 安装对应的 deb 包。工具会使用这个位置启动。
2. 在 CC Switch 的 **Codex** 中添加并选用 AI Lab 直连供应商。地址填 `https://ai-lab.yanclex.com/api/v1`，格式选 Responses，填写自己的业务 Key 并选择可用模型。升级前已选中该供应商的用户，重新保存一次当前供应商。
3. 保存生效后，CC Switch 自动登记生图工具。未设置过搜索偏好时默认开启原生实时搜索，保留已有的缓存搜索、禁用或限制设置。等当前任务结束后重启 ChatGPT 客户端，在 Codex 中新建会话即可使用。实际权限和用量取决于业务 Key。
4. 如需手动调整，打开 **MCP → AI Lab**。MCP 是客户端连接本地工具的协议。在这里可以修改搜索偏好，或在移动程序后重新登记工具。主动关闭或删除工具后，切换回来不会自动重开。

自动配置只适用于当前生效的 AI Lab 直连供应商。其他供应商、官方账号登录和代理接管不自动启用。切换到其他直连供应商时，AI Lab 工具不提供服务，CC Switch 只清理自己添加且未被改动的搜索默认值。手动设置的搜索偏好对 Codex 全局生效。

本版本在供应商表声明 `supports_standalone_web_search`，在 Codex 的功能设置启用 `standalone_web_search`。网关必须提供 `POST /alpha/search`。新版客户端负责展示原生搜索过程。网关把网页查询交给 Responses 的 web_search 工具，每次单独计量。仅支持文本网页查询和基于 URL 的网页操作。图片搜索、PDF 截图以及临时结果编号等未支持的操作会明确报错。读取已有搜索时，用 `get_search_result` 和返回的原搜索编号。

生图工具通过 MCP 协议启动同一个 CC Switch 程序，无需 Python。若已启用独立的 `ai_lab_images`，保留它并跳过重复注册。新接入使用 `generate_image` 和 `get_image_result`，网关必须允许生图模型 gpt-6.2-astra。结果未知时只使用原编号读取。不要重新生成。生成文件在 Codex 配置目录的 `generated_images/cc-switch-ai-lab`。

在 **MCP → 添加** 中可以单独选择 Notion 或 Linear 的官方服务器，选择 Codex 并保存。按 Codex 提示以本人的工作区账号授权。它们走各自的连接，AI Lab Key 只用于网关。ChatGPT 账号专属功能仍需对应登录和授权。

停用时，在 AI Lab 对话框把搜索改为需要的偏好，在 MCP 列表关闭或移除 `ai_lab_tools`。如要彻底还原，请把 Codex 中上述两个搜索开关和 `web_search` 恢复为启用前的值。移动 CC Switch 后重新启用以更新路径。保留旧版程序可回退。


## Ubuntu 持续模式

Ubuntu deb 包保留 [GPT-6.3 Astra 原生持续模式自动适配](../scripts/ubuntu/README.md)。首次需要时运行 `sudo cc-switch-effort enable`。已经开启的机器升级时保留原有状态。

## 发布

在 `src/ai-lab.json` 中维护唯一的专属版号。基于该提交创建对应的 `ai-lab-<版本号>` 标签，GitHub Actions 会检查版本是否一致，在云端构建四个包，并为每个包生成 SHA-256。检查所有平台的测试和产物后，将四个安装包和对应的校验文件放到同一个 Release。保留上游的三段式基础版本用于框架和更新日志。
