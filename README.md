# Nimbus SSH 1.5.0

以白色为主、蓝色为辅的纯 Rust 原生全能型 SSH 桌面工作台。集成多会话终端、主机资产、SFTP 文件管理、端口转发、代码片段、SSH 密钥管理、本地与远端代码编辑器、systemd 服务管理、Docker 容器管理、Linux 系统监控（含进程管理）与设置，界面与数据全部留在本机。

- 技术栈：Rust 2021、eframe / egui 0.31.1、russh 0.51.1、russh-sftp 2.1.1、vt100 0.15、portable-pty 0.9、ssh-key 0.6、Tokio 1.44、egui-phosphor 0.9
- 窗口：1440x900 默认尺寸，最小 1080x680；支持自由拖动缩放，无边框自绘标题栏与八向窗口缩放手柄
- 视觉：中性灰工作区画布 + 纯白面板 + 墨蓝强调色；卡片圆角 6px、控件圆角 4px，细描边分层，无投影、无渐变色块、无营销式胶囊标签
- 字体：内置 Noto Sans SC 与 JetBrains Mono，不依赖系统字体
- 图标：Windows 可执行文件已嵌入多尺寸应用图标（256 PNG + 128 / 64 / 48 / 32 / 24 / 16 BMP）与 `VERSIONINFO` 1.5.0 资源，桌面快捷方式与资源管理器直接读取 exe 内嵌图标；运行时窗口 / 任务栏图标同步使用同一套设计
- 状态：Linux x86_64 已通过本地模拟 SSH 服务端联调（debug 构建验证交互，release 构建生成交付产物）并重拍主要页面与 1.5.0 新增功能截图；Windows x64 release 已交叉编译为单文件 PE32+ GUI 程序，`wrestool -l` 验证包含 7 个 `RT_ICON`、1 个 `RT_GROUP_ICON` 与 1 个 `RT_VERSION` 资源，版本信息为 1.5.0。已实测 Toast 覆盖下层按钮时点击穿透生效、主机多选批量面板交互正常、文件管理内嵌编辑器可编辑并按 `Ctrl+S` 写回远端文件；本轮构建环境未安装 Wine，未在 Wine 中重跑 Windows 界面，建议在 Windows 10 / 11 实机确认桌面图标与 SSH 网络层

## 1.5.0 更新要点

### 1. Toast 点击穿透与自动淡出

- **问题修复**：此前的成功 / 提示 Toast 通过 `egui::Area` 注册在窗口右下角，会拦截鼠标点击；连续删除主机或在 Toast 覆盖区域操作下层按钮时表现为“点了没反应”。1.5.0 不再为 Toast 注册任何 Area 或 Widget：`src/shell.rs` 将 Toast 直接绘制到独立的 `Order::Tooltip` 绘制层，鼠标事件完全穿透到下层界面
- **验证**：在 1080x680 窗口的文件管理内嵌编辑器中，让“已从远端打开”Toast 覆盖右下角“自动换行”开关，直接点击 Toast 区域即可切换下层开关，Toast 本身保持显示；右上角关闭按钮 X 通过绘制坐标命中关闭，不再拦截下层点击
- **生命周期**：成功 / 提示 Toast 3.2 秒自动淡出，错误 Toast 5.5 秒淡出；淡入 0.18 秒、淡出 0.35 秒；`src/app.rs` 仅保留 8 秒兜底清理
- **视觉保持**：白底、1px 细描边、状态图标（成功绿色对勾 / 提示蓝色信息 / 错误红色警告）、最多 296px 文本截断，多条 Toast 自下而上堆叠
- **动画与重绘**：淡入淡出期间每 50ms 重绘，过期后自动移除

### 2. 主机资产多选与批量操作面板

- **批量模式**：主机资产页右上角新增“批量管理 / 退出批量”按钮；进入后顶部显示批量操作面板，主机卡片图标位变为复选框，整卡点击即可切换选中；选中卡片显示浅蓝底与蓝色描边
- **选择工具**：面板显示“已选 N 台 · 当前筛选 M 台”，提供“全选当前筛选 / 清除选择 / 退出批量”；筛选与搜索变化时已选集合保留
- **八项批量操作**：
  1. **批量连接**：仅对本机已保存密码、或使用未加密私钥、且当前没有活动会话的主机发起连接；跳过的主机及原因（如活动会话、未保存凭据、已加密私钥）汇总提示
  2. **批量克隆**：为所选主机逐台生成唯一名称副本并复制凭据、清空最近使用时间，完成后提示克隆数量
  3. **移动分组**：弹窗输入或点选已有分组，将所选主机统一移动分组
  4. **添加标签**：按逗号 / 空格 / 分号拆分标签，自动去除 `#` 前缀与重复项，追加到所选主机
  5. **连通性检测**：后台线程逐一做真实 TCP 连接探测（2.5 秒超时），完成后汇总可达 / 不可达数量
  6. **复制 SSH 命令**：为所选主机生成 `ssh -p <端口> <用户>@<地址>` 命令（IPv6 自动加方括号）并复制到剪贴板
  7. **导出所选配置**：只把所选主机写入 OpenSSH config 文件（不含密码与私钥口令）
  8. **批量删除**：二次确认弹窗列出待删除主机数量与名称，确认后同时删除所选主机及其关联端口转发规则，并清理选中与检测状态
- **批量面板布局**：1440 宽度下一行展示全部操作；窄窗口自动换行，不遮挡卡片

### 3. 主机卡片增强

- **排序**：新增排序下拉框，支持“最近使用 / 名称 A-Z / 按分组 / 按地址”；选择后写入 `Settings.host_sort` 并即时重排
- **单卡连通性检测**：每张主机卡片提供“检测连通性”，后台真实建立 TCP 连接（2.5 秒超时）；检测中显示环形 spinner，成功以绿色圆点显示“延迟 N ms”，失败显示不可达原因并给出重试入口
- **主机详情弹窗**：卡片备注行右侧新增“详情”，弹窗展示主机名称、所属分组、连接地址、登录用户、认证方式、标签、备注、关联隧道数量、最近使用、创建时间、当前连通性；底部提供“关闭 / 检测连通性 / 编辑主机 / 连接终端”
- **克隆与删除**：保留单卡克隆、编辑、删除二次确认；单删时同步清理该主机的选中与检测状态

### 4. 文件管理内嵌远端编辑器（连接后直接编辑服务器）

- **直接入口**：终端工具栏“SFTP”更名为“文件管理”，连接 SSH 主机后一键进入文件管理；在文件列表中双击文本文件、点击行尾 `</>` 编辑按钮，或在搜索结果中点击编辑图标 / 双击文件，都会直接在文件管理右侧打开内嵌编辑器，不再需要切换到“代码编辑”页面
- **VS Code 式分栏**：左侧保持文件浏览器与批量操作，右侧在“内嵌编辑器”与“传输队列”之间切换。打开远端文件后右侧自动切换为编辑器；没有打开文件时自动回到传输队列；编辑器右上角“传输队列”按钮与传输队列头部的 `</>` 按钮可双向切换
- **多标签与远端隔离**：内嵌编辑器只展示属于当前 SFTP 会话的远端标签，多个文件可同时打开并点击标签切换；标签带关闭 X 与未保存圆点，关闭未保存标签会弹出确认弹窗
- **完整编辑体验**：18 类语言语法高亮、行号与当前行高亮、自动换行开关、`Ctrl+F` 查找替换与全部替换、`Ctrl+S` 保存写回远端、顶部蓝色“保存”按钮；保存中标签显示 spinner 与右上角“正在保存到远端…”提示，成功后底部状态栏变为“已同步到远端”
- **状态栏**：显示“行 / 列 · 语言 · 修改状态”，未保存显示蓝点“未保存”，保存中显示“正在保存到远端…”，干净状态显示“已同步到远端”；右下角提供“自动换行：开 / 关”切换
- **自适应分栏**：编辑模式下右侧宽度约为内容区的 53%（400 - 720px），左侧文件列表保留完整文件名与编辑 / 下载 / 重命名 / 删除四个行内操作；窗口较窄时路径栏的“上传文件 / 新建文件夹”自动压缩为 32px 纯图标按钮并带 tooltip，避免与路径栏重叠
- **加载与错误**：打开文件时在编辑区显示“正在从远端读取文件…”环形 spinner 遮罩与路径；读取失败通过 Toast 提示；非文本或超过 4 MB 的文件会被拒绝并提示
- **窄窗口适配**：1080x680 下仍保持左文件列表 + 右编辑器双栏，不出现按钮重叠或文字压盖

### 5. 紧凑工具栏与细节修复

- 文件管理左侧宽度小于 560px 时自动启用紧凑工具栏（上传 / 新建文件夹改为图标按钮，面包屑路径保持可读）；常规宽度恢复带文字的按钮
- 内嵌编辑器的 `Ctrl+S` / `Ctrl+F` 仅在编辑器面板显示且当前激活标签属于当前 SFTP 会话时生效，切到传输队列后不会误触发保存
- 1.4.0 已实现的远程代码编辑器、systemd 服务管理、Docker 容器管理、SFTP 批量下载 / 删除 / 递归搜索、系统监控进程结束 / 强杀等全部保留

## 1.4.0 更新要点

### 1. 代码编辑器升级为“本地 + 远程”双模式（直接编辑服务器）

用户选中“远程”后，通过 SFTP 直接浏览、打开、编辑并写回远端服务器文件：

- **模式切换**：编辑器顶部新增“本地 / 远程”分段开关；远程模式右侧显示已连接的 SSH 主机下拉框，带 `●`（SFTP 已就绪）/ `○`（正在初始化）状态标记
- **远端资源管理器**：显示远端目录树，支持刷新、返回上级、隐藏文件开关；点击顶部路径栏弹出“跳转到远端路径”弹窗，可输入 `/etc/nginx`、`~/mcserver` 等绝对 / 相对路径
- **打开远端文件**：点击远端文件后立即显示“正在从远端读取文件…”居中环形加载遮罩，读取完成后在新标签中打开；远端标签带主机图标，可与本地标签共存，同一远端文件不会重复打开
- **编辑并写回远端**：保留原有语法高亮（18 类语言）、行号与当前行高亮、多标签、查找替换与全部替换；按 `Ctrl+S` 或“保存到远端”直接写回远端，保存期间右上角显示“正在保存到远端…”spinner 提示，成功后状态变为“已同步到远端”
- **远端新建文件**：顶部“新建文件”在远端当前目录创建空白文本文件，拒绝覆盖同名文件；创建成功后自动刷新目录并打开编辑
- **只读浏览器外不改动文件**：远端编辑器只做列目录、读取、写入、新建四类操作；远端读写单文件上限 4 MB，检测到 NUL 字节按二进制文件拒绝读取
- **错误与断线处理**：远端目录读取失败时在资源管理器顶部显示错误条并提供“重试”；SSH 会话断开后自动复位加载状态并提示重新连接，进行中的保存状态同步复位
- **状态栏**：底部显示行 / 列、UTF-8 · LF、语言、保存状态，以及“文件名 · 远端路径 · 主机”；窄窗口自动隐藏次要尾部信息，不会重叠

### 2. 服务管理（systemd）

侧栏“效率工具”新增“服务管理”页面（`--page services`）：

- 选择已连接的 SSH 会话后，通过独立 exec 通道执行 `LC_ALL=C systemctl list-units --type=service --all --no-pager --no-legend --plain 2>&1` 读取真实服务列表
- 列表展示服务名、描述、运行状态（运行中 / 失败 / 已停止）与统计（全部 / 运行中 / 失败 / 已停止筛选），支持按名称或描述搜索
- 每行提供“日志 / 启动 / 停止 / 重启”：启动、停止、重启执行 `systemctl --no-pager <verb> -- <unit>`，操作期间对应行显示小 spinner 并禁用全部按钮，完成后自动刷新列表并弹出结果提示
- “日志”打开日志查看器，执行 `LC_ALL=C journalctl --no-pager -n 160 -o short-iso -u <unit>`，支持复制日志与滚动查看
- 远端未使用 systemd 引导、无权限或命令失败时显示明确错误卡片与原始错误说明，不会伪造服务数据；容器环境可看到“System has not been booted with systemd…”等真实报错

### 3. Docker 容器管理

侧栏“效率工具”新增“Docker 容器”页面（`--page docker`）：

- 执行 `docker ps -a --no-trunc --format '{{.ID}}\t{{.Names}}\t{{.Image}}\t{{.Status}}\t{{.State}}' 2>&1` 读取本机全部容器（含已停止 / 已创建 / 已暂停）
- 展示容器名、镜像、短 ID、状态标签与详细状态文本（如 `Up 2 days`、`Exited (137) 6 hours ago`）
- 支持按名称、镜像、状态或 ID 搜索，按全部 / 运行中 / 已暂停 / 已停止筛选
- 每行提供“日志 / 启动 / 停止 / 重启”：执行 `docker <verb> <container_id>`，操作中行内 spinner 与按钮禁用，完成后自动刷新并提示结果
- “日志”打开日志查看器，执行 `docker logs --tail 200 --timestamps <container_id>`，支持复制
- 远端未安装 Docker、daemon 未运行或权限不足时显示明确错误卡片与原始错误说明；容器状态与操作结果全部来自真实 `docker` CLI

### 4. SFTP 批量操作与递归文件名搜索

- **多选与批量下载**：文件列表每行新增复选框，表头支持全选 / 半选状态；勾选后表头切换为批量操作栏（不改变列表高度、不引起行位移），显示“已选择 N 项 · 文件合计大小”，提供“取消 / 批量删除 / 批量下载”；批量下载只处理文件并自动跳过文件夹
- **批量删除**：弹出二次确认，列出待删项目名称；确认后逐项删除，空文件夹可删除，非空目录或权限不足的项目会失败并在完成后汇总提示（成功数 / 失败数与前几条失败原因）
- **递归文件名搜索**：路径栏新增搜索按钮，展开搜索栏；在当前远端目录下通过 SFTP 广度优先递归遍历（深度上限 10 层、最多访问 2000 个目录、最多返回 300 条、25 秒超时、跳过符号链接目录），按文件名不区分大小写匹配
- **搜索结果操作**：显示名称、匹配路径、大小；点击定位图标自动关闭搜索、跳到所在目录并加载列表（文件跳到其父目录，文件夹直接进入）；文件支持直接下载，双击文件夹进入（1.5.0 起双击文件改为内嵌编辑，搜索行同时提供编辑图标）；搜索期间列表区显示“正在递归搜索远端目录…”spinner，结果截断或失败均有明确提示

### 5. 系统监控：进程管理

- “进程快照”表格新增“操作”列，每个进程提供“结束”（`kill -s TERM <pid>`）与“强杀”（`kill -s KILL <pid>`）
- 点击后弹出确认弹窗，说明将向指定 PID 发送的信号与影响；确认后通过 SSH exec 执行，成功或失败（无权限、进程已退出等）均有 Toast 提示，并立即刷新监控数据

### 6. 其他同步改进

- 侧栏“效率工具”顺序调整为：端口转发、代码片段、密钥管理、服务管理、Docker 容器、系统监控；`Ctrl+K` 命令面板与 `--page` 参数同步支持 `services`、`docker`
- 文件管理副标题、代码编辑副标题、系统监控副标题更新为新能力描述
- 1.3.0 已实现的断线自动重连、隧道随主机自动启动、主机克隆、导出 OpenSSH config、广播命令、终端日志导出、SFTP 隐藏文件 / 拖拽上传 / 打开下载目录、编辑器“打开所在位置”等全部保留

## 此前版本要点

### 1.3.0

- 本地代码编辑器：本地工作区资源管理器、多标签、18 类语言语法高亮、行号当前行、未保存标记与关闭确认、新建 / 打开 / 另存为、`Ctrl+S`、`Ctrl+F` 查找替换与全部替换、“打开所在位置”
- 断线自动重连、隧道随主机自动启动、主机克隆、导出 OpenSSH config
- 广播命令（`{{host}}` / `{{user}}` / `{{port}}` / `{{name}}`）、终端会话日志导出（去 ANSI）
- SFTP 隐藏文件开关、拖拽上传提示层、打开下载目录按钮
- 系统监控进程快照（`ps` 按 CPU 排序前 8 项）

### 1.2.0 第三轮改造

1. **修复 Windows 桌面 / 资源管理器图标缺失**：新增多尺寸 `assets/icons/nimbus.ico`、`assets/nimbus.rc` 与 `build.rs`，在 Windows 目标下编译并链接 PE 图标与 `VERSIONINFO` 资源；Linux 目标自动跳过，无新增 crate 依赖。
2. **重新设计界面样式**：中性灰画布 `#F4F5F6`、纯白卡片与侧栏、墨蓝主色 `#1F5FAD`；统一 6px 卡片圆角 / 4px 控件圆角，1px 细描边建立层级；移除彩色图标底块、亮色胶囊标签、渐变蓝卡片与大圆角。
3. **功能与动画保留**：页面切换、弹窗、Toast、加载 spinner、悬停过渡与窗口缩放适配全部保留。

### 1.1.0 第二轮改造

1. **彻底移除内置演示数据**：首次启动只创建空白 `data.json`、`known_hosts.json`、`keys/`、`downloads/`、`backups/`，所有内容由用户自行配置。
2. **环形加载动画**：连接主机、SFTP 读取 / 刷新 / 新建 / 重命名 / 删除 / 上传 / 下载、系统监控首次采样、隧道连接、密钥生成等等待环节均显示环形 spinner 或进度反馈。
3. **过渡动画**：页面切换淡入上移、弹窗与命令面板淡入、按钮与侧栏 0.10 - 0.16s 悬停过渡、Toast 淡入、传输进度与监控环形指标平滑插值。
4. **窗口缩放**：最小 1080x680，各页面与编辑器在窄窗口自动收缩或堆叠。
5. **新增实用功能**：导入 OpenSSH config、SFTP 路径跳转、配置脱敏备份导出 / 导入、主机指纹管理、命令面板操作扩展。

> 说明：应用本身不包含任何假数据；下文截图中的 `final-1`（本地联调主机）、`staging-02`、`远端 Web 转发`、`nimbus_test` 密钥、两条示例代码片段、最近动态、`/home/user/nimbus-test/workspace` 代码文件，以及服务管理 / Docker 页面的测试输出，均为验证功能时在临时数据目录 `/home/user/nimbus-test/final` 中手动配置并连接本地模拟服务端（测试时在模拟服务端进程的 `PATH` 中放入仅用于验证界面的 `systemctl` / `journalctl` / `docker` shim）产生的测试数据，不会出现在默认交付的空白配置中，也不会随应用分发。

## 页面截图

| 工作台 | 终端会话 | 主机资产 |
| --- | --- | --- |
| ![工作台](screenshots/dashboard.png) | ![终端会话](screenshots/terminal.png) | ![主机资产](screenshots/hosts.png) |

| 文件管理（SFTP） | 文件管理内嵌远端编辑器 | 代码编辑（远程模式 / 双标签） |
| --- | --- | --- |
| ![文件管理](screenshots/sftp.png) | ![文件管理内嵌远端编辑器](screenshots/sftp-editor.png) | ![代码编辑](screenshots/editor.png) |

| 主机资产批量管理 | 端口转发 | 代码片段 |
| --- | --- | --- |
| ![主机资产批量管理](screenshots/hosts-batch.png) | ![端口转发](screenshots/tunnels.png) | ![代码片段](screenshots/snippets.png) |

| 密钥管理 | 服务管理（systemd） | Docker 容器 |
| --- | --- | --- |
| ![密钥管理](screenshots/keys.png) | ![服务管理](screenshots/services.png) | ![Docker 容器](screenshots/docker.png) |

| 系统监控（含进程操作） | 设置 | 设置：备份与主机指纹 |
| --- | --- | --- |
| ![系统监控](screenshots/monitor.png) | ![设置](screenshots/settings.png) | ![设置备份](screenshots/settings-data.png) |

| 内嵌编辑：查找替换 | 内嵌编辑：切换传输队列 | 内嵌编辑 1080x680 窄窗口 |
| --- | --- | --- |
| ![内嵌编辑查找](screenshots/extras/sftp-editor-find.png) | ![切换传输队列](screenshots/extras/sftp-editor-queue.png) | ![内嵌编辑窄窗口](screenshots/extras/sftp-editor-narrow.png) |

| 主机详情弹窗 | 主机连通性检测 | 远端编辑器：查找替换 |
| --- | --- | --- |
| ![主机详情](screenshots/extras/host-detail.png) | ![主机连通性检测](screenshots/extras/host-check.png) | ![编辑器查找](screenshots/extras/editor-find.png) |

| SFTP 批量选择 | SFTP 递归搜索 | SFTP 路径跳转 |
| --- | --- | --- |
| ![SFTP 批量](screenshots/extras/sftp-batch.png) | ![SFTP 搜索](screenshots/extras/sftp-search.png) | ![SFTP 路径跳转](screenshots/extras/sftp-goto.png) |

| 服务日志查看器 | 容器日志查看器 | 结束远端进程确认 |
| --- | --- | --- |
| ![服务日志](screenshots/extras/services-log.png) | ![容器日志](screenshots/extras/docker-log.png) | ![结束进程](screenshots/extras/monitor-kill.png) |

## 功能概览

### 1. 工作台

- 快速连接：地址、端口、用户名与认证方式（密码 / 私钥）直接建立会话；主机匹配到已有资产时复用凭据
- 真实统计：主机数、活跃会话数、运行中 / 全部隧道数、代码片段数；最近动态只记录真实操作
- 首次使用显示空态与“新建主机”入口；主机资产表窄宽度时自适应列宽
- 顶部为紧凑的快速连接面板，右侧以竖线分隔的纯文本连接流程说明，不包含任何虚构地址或在线状态

### 2. 终端会话

- 多会话标签栏，同时支持本地 PTY（本机 Shell）与远程 SSH 会话；`Ctrl+Tab` 循环切换
- 自绘 VT100 / ANSI 256 色终端（truecolor 单元格渲染），支持回滚、清屏、重置尺寸、复制屏幕、粘贴、重连、断开
- 工具栏显示连接状态、地址、SSH 延迟、本地 PTY 标记，“文件管理”按钮一键进入 SFTP 文件管理并可直接编辑远端文本文件
- 连接中显示居中白色卡片：环形 spinner、“正在连接 {主机名}”、端点与协商说明；顶部横幅、标签与工具栏同步显示小 spinner
- 延迟测量、窗口尺寸同步、自动聚焦、终端内 `Ctrl+Shift+C` / `Ctrl+Shift+V`
- 底部状态栏显示列 / 行 / VT100 / 字号 / 延迟；“导出日志”写入 `downloads/session-*.log`（去除 ANSI）
- 断线自动重连（设置开启且会话曾成功连接、无需临时凭据时生效）

### 3. 主机资产（多选批量 / 连通性检测 / 详情）

- 主机卡片双列布局（窄窗口自动一列），支持按名称 / 地址 / 用户名 / 标签搜索，按分组筛选；支持按“最近使用 / 名称 A-Z / 按分组 / 按地址”排序并持久化到 `Settings.host_sort`
- 新建 / 编辑主机：密码认证或私钥认证（含私钥路径与口令）、分组、标签、备注、记住凭据
- 每张主机卡片操作：克隆、删除（二次确认）、编辑、连接；“连接中”显示内联环形 spinner 并阻止重复点击；备注行右侧“详情”打开主机详情弹窗
- 连通性检测：单卡“检测连通性”与批量检测均通过后台线程真实建立 TCP 连接（2.5 秒超时），显示 spinner、延迟毫秒数或不可达原因
- 批量管理：右上角进入批量模式，整卡选择 / 复选框选择，面板显示“已选 / 当前筛选”数量，支持全选当前筛选、清除选择、退出批量；批量操作包括批量连接、批量克隆、移动分组、添加标签、连通性检测、复制 SSH 命令、导出所选配置、批量删除（均带结果汇总或二次确认）
- 顶部操作：新建主机、导入 SSH 配置、导出 SSH 配置（按所选或全部，不含密码与私钥口令，权限 0600）
- 导入 OpenSSH config 支持 `Host` / `HostName` / `User` / `Port` / `IdentityFile`，跳过通配符 Host，按别名生成稳定 ID，重复主机自动跳过
- TOFU 主机密钥校验：首次连接记录 SHA256 指纹到 `known_hosts.json`，指纹变化立即中止连接
- 克隆主机自动生成唯一名称并复制凭据，清空最近使用时间

### 4. 代码编辑（本地 + 远程）

- **模式切换**：“本地 / 远程”分段开关，远程模式选择已连接的 SSH 主机并检测 SFTP 就绪状态
- **本地工作区**：资源管理器打开文件夹、刷新、上级、隐藏文件开关、路径栏与项目计数；新建文件、打开文件、另存为；`Ctrl+Shift+S` 另存为
- **远端工作区**：通过 SFTP 列出远端目录、返回上级、刷新、点击路径栏跳转目录、显示 / 隐藏隐藏文件；点击文件读取并打开；`Ctrl+S` / “保存到远端”写回远端；顶部“新建文件”在远端新建空白文件
- **编辑体验**：多标签（远端标签与本地标签可共存，远端标签带主机图标与蓝点未保存标记）、未保存关闭确认、18 类语言语法高亮、行号与当前行高亮、自动换行开关、底部行列 / 编码 / 语言 / 保存状态 / 远端路径
- **加载反馈**：远端目录切换在列表上覆盖“正在读取远端目录…”遮罩；打开远端文件在编辑区显示“正在从远端读取文件…”遮罩；保存远端文件时右上角显示“正在保存到远端…”spinner 提示
- **查找替换**：`Ctrl+F` 打开查找栏，实时显示“N 处匹配”，支持替换输入与“全部替换”，`Esc` 关闭；远端文件替换后同样通过保存写回
- **打开所在位置**：本地文件 / 目录调用系统文件管理器选中当前文件（Windows `explorer /select,`、macOS `open -R`、Linux `xdg-open`）；远端标签下自动禁用
- **安全边界**：本地与远端单文件上限 4 MB，检测到 NUL 字节按二进制文件拒绝打开；不执行文件内容；远端只做 SFTP 目录读取 / 文件读取 / 文件写入 / 新建空白文件

### 5. 文件管理（SFTP，内嵌远端编辑器）

- 独立 SFTP 通道；路径栏包含返回上级、刷新、路径跳转（绝对 / 相对 / `~`）、新建文件夹、上传文件、隐藏文件开关、递归搜索开关；左侧宽度不足 560px 时上传 / 新建自动切换为纯图标按钮
- 首次加载、切换目录、刷新、新建 / 重命名 / 删除 / 批量删除时显示环形 spinner：已有条目列表上覆盖加载遮罩并阻止交互，操作期间顶部出现带 spinner 的“正在…”横幅
- 文件列表：文件夹优先排序；按宽度自适应显示 / 隐藏权限与时间列；双击目录进入；双击文本文件或点击 `</>` 行内编辑按钮直接在右侧内嵌编辑器打开（不再跳转到代码编辑页）；每行复选框用于批量选择，表头全选 / 半选
- 内嵌远端编辑器：右侧与传输队列互切，多标签（仅当前 SFTP 会话的远端标签）、语法高亮、行号与当前行、查找替换（`Ctrl+F`）、保存（`Ctrl+S` 或“保存”按钮）直接写回远端、自动换行开关、未保存关闭确认、保存中 spinner 与状态栏“未保存 / 正在保存到远端 / 已同步到远端”
- 批量操作栏：显示已选数量与文件合计大小，“取消 / 批量删除 / 批量下载”；批量删除需二次确认，逐项执行且完成后给出成功 / 失败汇总
- 递归文件名搜索：在当前目录向子目录广度优先遍历，结果包含名称、匹配路径、大小；支持“定位到所在目录”、内嵌编辑与下载；搜索期间有 spinner 与结果截断提示
- 重命名 / 删除二次确认；上传 / 新建在加载或操作中禁用
- 本地文件可拖入窗口上传到当前远端目录，拖拽时列表区显示释放提示层
- 传输队列：上传 / 下载任务、平滑进度条、速率、状态、保存路径、清除已结束任务；头部文件夹按钮直接打开下载目录；存在远端编辑标签时头部显示 `</>` 按钮切回编辑器
- 下载目录：`<数据目录>/downloads/`

### 6. 端口转发

- 本地转发（`-L`）与动态 SOCKS5 代理（`-D`）
- 隧道卡片展示状态、转发路径、备注、自动启动标记、运行统计（活动连接 / 累计连接 / 上行 / 下行字节）与错误信息
- 连接中状态显示环形 spinner；一键开关、编辑、删除（删除会先停止运行中的隧道）
- 新建 / 编辑隧道可勾选“随主机自动启动”：连接该主机后自动启动所有开启此选项的隧道
- 统计卡片：转发规则、运行中隧道、活动连接、累计流量

### 7. 代码片段

- 不内置任何片段，由用户自行新建；支持搜索与分类筛选
- 新建 / 编辑 / 删除片段；命令等宽预览与多行提示
- 一键复制或发送到当前已连接会话并回车执行
- “广播命令”向全部已连接会话批量发送，支持 `{{host}}` / `{{user}}` / `{{port}}` / `{{name}}` 变量

### 8. 密钥管理

- 仅管理应用自有密钥库（`<数据目录>/keys/`），不会自动扫描或展示系统 `~/.ssh` 中的私钥；系统中的私钥需通过“导入私钥”显式复制到密钥库
- 生成 Ed25519 密钥（支持口令加密、注释、私钥 0600 权限）、导入 OpenSSH 私钥
- 查看详情：算法、SHA256 指纹、公钥内容、文件位置；一键复制公钥；删除应用密钥

### 9. 服务管理（systemd）

- 选择已连接的 SSH 会话，显示连接的主机端点；无连接时给出前往主机资产 / 新建主机的空态
- 通过 `systemctl list-units` 读取真实服务列表，统计与筛选（全部 / 运行中 / 失败 / 已停止）、搜索名称或描述
- 每行“日志 / 启动 / 停止 / 重启”：根据运行状态自动禁用不适用按钮（如运行中禁用“启动”、已停止禁用“停止”）；操作中行内 spinner 与按钮禁用，完成后自动刷新
- 日志弹窗展示 `journalctl -n 160` 最近日志，支持复制日志
- 远端无 systemd、权限不足或命令失败时展示中文错误卡片与原始错误文本，可重试
- 页脚提示控制服务通常需要 root 或 polkit 授权

### 10. Docker 容器

- 选择已连接的 SSH 会话；通过 `docker ps -a` 读取全部容器（运行中 / 已暂停 / 已停止 / 已创建），显示名称、镜像、短 ID、状态标签与状态描述
- 搜索容器名 / 镜像 / 状态 / ID，按全部 / 运行中 / 已暂停 / 已停止筛选
- 每行“日志 / 启动 / 停止 / 重启”：根据容器状态自动禁用不适用按钮；操作中行内 spinner 与按钮禁用，完成后自动刷新
- 日志弹窗展示 `docker logs --tail 200 --timestamps` 输出，支持复制日志
- Docker 缺失、daemon 不可达或权限不足时展示中文错误卡片与原始错误文本，可重试

### 11. 系统监控（含进程管理）

- 通过 SSH exec 通道采集远端 Linux 指标：OS、内核、主机名、核心数、运行时间、进程数、负载
- 四张环形指标卡：CPU 使用率、内存使用、磁盘使用、系统负载；窄窗口自动切换为 2x2
- 首次加载显示居中环形 spinner 与说明；刷新中标题区显示小 spinner；环形进度平滑过渡
- CPU 使用趋势面积图（最近 64 次采样）、网络吞吐（下行 / 上行实时速率、累计值与迷你趋势图）
- “进程快照”表格按 CPU 占用展示前 8 个进程（PID / 进程 / CPU / 内存），支持“结束”（SIGTERM）与“强杀”（SIGKILL），点击后二次确认
- 支持选择监控会话、立即刷新与 1 / 2 / 3 / 5 / 10 / 15 / 30 秒采样间隔

### 12. 设置

- 终端外观：浅色 / 深色主题卡片、字号 12.0 - 20.0 px 滑块与步进、光标闪烁开关，左侧实时配色语义预览（无虚构主机或运行数据）
- 连接与安全：默认用户名（默认留空）、默认端口、监控刷新间隔、断线自动重连开关、TOFU 状态、数据目录与复制路径
- 配置备份：导出脱敏备份、导入合并（预填最近备份文件或 `backups/` 目录）、复制数据目录
- 已信任的主机指纹：列出端点与 SHA256 指纹，逐条移除需二次确认；空态提供说明
- 关于卡片：版本（读取 Cargo 包版本）、Rust 原生描边标签、功能标签、快捷键、本地存储说明；布局在窄窗口自动上下堆叠
- 所有设置修改即时落盘

### 全局能力

- `Ctrl+K` 命令面板：搜索页面（12 个页面）、主机、代码片段与快捷操作，支持上下键与 Enter
- 自绘标题栏：品牌、搜索按钮、状态摘要、最小化 / 最大化 / 关闭，支持拖动与双击最大化
- 侧边栏导航与计数徽标、全局提示 Toast（不拦截鼠标点击，成功 / 提示 3.2 秒、错误 5.5 秒自动淡出，可点 X 关闭）、模态弹窗 `Esc` 关闭、页面切换与弹窗过渡动画

## 快速开始

### 环境要求

- Rust 稳定工具链（开发环境：Rust 1.100.1；建议 1.85+）
- 运行环境：
  - Linux x86_64：X11 或 Wayland + OpenGL / Mesa 软件渲染
  - Windows x64：Windows 10 / 11（推荐 Windows 11）；单文件 exe，仅依赖系统 DLL，无需安装运行库
- 首次构建需要联网拉取 crates；构建后运行不依赖网络（SSH 功能除外）

### 构建

Linux 本机构建：

```bash
cd /home/user/Doubao/chats/38461564906056450
export PATH="/home/user/.cargo/bin:$PATH"
cargo build --release
cp target/release/nimbus-ssh dist/nimbus-ssh
```

Windows x64 构建（在 Windows 上使用 Rust 工具链，MSVC 或 GNU 均可）：

```powershell
cargo build --release
# 产物：target\release\nimbus-ssh.exe
```

在 Linux 上交叉编译 Windows x64 版本：

```bash
sudo apt-get install gcc-mingw-w64-x86-64 binutils-mingw-w64-x86-64 icoutils
rustup target add x86_64-pc-windows-gnu
cargo build --target x86_64-pc-windows-gnu --release
cp target/x86_64-pc-windows-gnu/release/nimbus-ssh.exe dist/nimbus-ssh.exe
```

当前交付的 `dist/nimbus-ssh.exe` 由上述 Linux 交叉编译方式生成（MinGW-w64 GCC + Rust GNU target，Cargo 包版本 1.5.0）。导入表仅包含 Windows 系统 DLL（`kernel32`、`user32`、`gdi32`、`opengl32`、`dwmapi`、`bcrypt`、`bcryptprimitives`、`ws2_32`、`ole32`、`shell32` 等），无 MinGW 运行库依赖。

Windows 版构建与图标资源说明：

- release 模式使用 GUI 子系统（`Subsystem 00000002`），双击运行不会弹出控制台黑框；在 PowerShell / CMD 中传 `--help` 时会附着父控制台输出帮助文本
- 构建脚本 `build.rs` 在 Windows 目标下编译 `assets/nimbus.rc` 并链接进 exe：
  - GNU 工具链（MinGW-w64 / `x86_64-pc-windows-gnu`）需要 `windres`（或 `x86_64-w64-mingw32-windres`）在 `PATH` 中；
  - MSVC 工具链需要 Windows SDK 的 `rc.exe`（或 `llvm-rc`）在 `PATH` 中；
  - Linux / macOS 目标自动跳过资源编译，不依赖 MinGW 或 windres。
- 图标资源包含 `RT_ICON` 7 个尺寸（256 PNG + 128 / 64 / 48 / 32 / 24 / 16 BMP）、1 个 `RT_GROUP_ICON` 图标组与 1 个 `RT_VERSION` 版本信息（文件版本 / 产品版本 1.5.0）。Windows 资源管理器、桌面快捷方式读取 exe 内嵌图标，运行时窗口与任务栏图标由 `src/main.rs` 生成的同款 RGBA 图标提供
- 可用 `wrestool -l dist/nimbus-ssh.exe` 与 `x86_64-w64-mingw32-objdump -p dist/nimbus-ssh.exe | grep Subsystem` 验证资源与 GUI 子系统

当前 1.5.0 构建产物校验值（SHA256）：

- `dist/nimbus-ssh.exe`：`4b63d294507d73cc7887c35d79acff5483dee155b991117db724fd05ea2fb09e`
- `dist/nimbus-ssh`：`1d0d0755f656704a7dbff48de9b9024baacd5a62f79b3a3166e00746a74fe14f`

### 运行

Linux：

```bash
./dist/nimbus-ssh
```

Windows（PowerShell 或 CMD）：

```powershell
.\dist\nimbus-ssh.exe
```

首次运行会自动在数据目录创建空白配置，不需要也不存在演示数据。默认数据目录：

- Linux：`~/.config/nimbus-ssh`（遵循 `dirs::config_dir()`）
- Windows：`%APPDATA%\nimbus-ssh`（即 `C:\Users\<用户名>\AppData\Roaming\nimbus-ssh`）

常用示例：

```bash
# 首次启动：自动创建 data.json / known_hosts.json / keys / downloads / backups
./dist/nimbus-ssh --data-dir /tmp/nimbus-home --page dashboard

# 使用自定义数据目录并直接打开本地终端（无需远程主机）
./dist/nimbus-ssh --data-dir /tmp/nimbus-home --local

# 连接已配置的主机资产（主机 ID 为用户新建时生成，可从 data.json 查看）
./dist/nimbus-ssh --data-dir /tmp/nimbus-home --connect <host-id> --page terminal

# 直接打开代码编辑器（在页内切换到“远程”即可编辑服务器）
./dist/nimbus-ssh --data-dir /tmp/nimbus-home --page editor

# 打开文件管理：连接主机后双击文本文件，直接在右侧内嵌编辑器编辑并保存到服务器
./dist/nimbus-ssh --data-dir /tmp/nimbus-home --connect <host-id> --page sftp

# 打开服务管理 / Docker 容器页面
./dist/nimbus-ssh --data-dir /tmp/nimbus-home --page services
./dist/nimbus-ssh --data-dir /tmp/nimbus-home --page docker
```

Windows 示例：

```powershell
# 本地终端（使用 Windows 自带 PowerShell 的 ConPTY 会话，无需任何远程主机）
.\dist\nimbus-ssh.exe --data-dir "$env:TEMP\nimbus-home" --local

# 查看空白配置文件是否已在自定义数据目录中创建
.\dist\nimbus-ssh.exe --data-dir "$env:TEMP\nimbus-home"
dir "$env:TEMP\nimbus-home"
```

Windows 本地终端说明：

- 通过 ConPTY 启动本机 `powershell.exe -NoLogo`，支持 ANSI 色彩、回滚、缩放与 `Ctrl+Shift+C` / `Ctrl+Shift+V`
- 可通过环境变量 `NIMBUS_SHELL` 指定其他 Shell，例如 `pwsh.exe` 或 `cmd.exe`
- `--local --demo-shell` 仅控制本地终端是否打印 Nimbus 欢迎信息，与业务数据无关

命令行参数：

| 参数 | 说明 |
| --- | --- |
| `--data-dir <目录>` | 指定本地数据目录；优先级：`--data-dir` > 环境变量 `NIMBUS_DATA_DIR` > 系统配置目录 `nimbus-ssh` |
| `--page <页面>` | 启动页：`dashboard` / `terminal` / `hosts` / `sftp` / `tunnels` / `snippets` / `keys` / `monitor` / `settings` / `editor` / `services`（`systemd`）/ `docker`（`containers`）；`editor` 也接受 `code` / `edit` |
| `--connect <主机ID>` | 启动后自动连接指定主机资产；未同时指定 `--page` 时切换到终端页 |
| `--local` | 启动后立即打开本地终端会话 |
| `--demo-shell` | 与 `--local` 搭配，在本地终端打印 Nimbus 欢迎信息 |
| `--demo-data` | 已移除，仅为兼容旧脚本保留；传入时仅在 stderr 提示“不再内置演示数据”，不会写入任何数据 |
| `--help`, `-h` | 打印帮助 |

在无显示器的 Linux 服务器上可使用 Xvfb（或 Xvnc）：

```bash
Xvfb :99 -screen 0 1440x900x24 &
DISPLAY=:99 LIBGL_ALWAYS_SOFTWARE=1 ./dist/nimbus-ssh --data-dir /tmp/nimbus-home
```

## 数据目录与首次初始化

数据目录包含：

- `data.json`：主配置（`version: 2`），包含 `hosts`、`tunnels`、`snippets`、`settings`、`activities` 五个字段；首次启动全部为空数组 / 默认设置，Unix 权限 0600
- `known_hosts.json`：TOFU 记录的主机端点与 SHA256 指纹（空对象 `{}` 起步）；Unix 权限 0600
- `keys/`：应用密钥库（生成的 Ed25519 私钥权限 0600，公钥为 `<名称>.pub`）
- `downloads/`：SFTP 下载文件默认保存目录，也是终端会话日志导出目录
- `backups/`：配置备份导出目录，导出文件名形如 `nimbus-config-YYYYMMDD-HHMMSS.json`

默认 `data.json` 首次初始化内容：

```json
{
  "version": 2,
  "hosts": [],
  "tunnels": [],
  "snippets": [],
  "settings": {
    "term_theme": "light",
    "term_font_size": 14.0,
    "cursor_blink": true,
    "default_user": "",
    "default_port": 22,
    "auto_reconnect": false,
    "monitor_interval": 2,
    "editor_workspace": ""
  },
  "activities": []
}
```

初始化与容错规则：

- `data.json` 不存在：创建空配置并落盘
- `data.json` 解析失败：原文件重命名为 `data.corrupt.<时间戳>.json` 保留现场，再创建一份空白配置
- `known_hosts.json` 不存在：写入 `{}`
- `keys/`、`downloads/`、`backups/` 不存在：自动创建
- 将整个数据目录复制到另一台机器并配合 `--data-dir` 即可迁移；导出的配置备份不含密码，迁移后需要重新输入凭据
- 代码编辑器工作区路径保存在 `settings.editor_workspace`，下次打开自动恢复本地目录树；远端编辑不持久化远端路径与会话，重新连接后在远程资源管理器中选择主机即可

## 本地联调：内置模拟 SSH 服务端

项目附带一个仅用于开发联调的轻量 SSH 服务端示例 `examples/mock_sshd.rs`，基于 russh 与 russh-sftp：

- 账号：`nimbus` / `nimbus-demo`（也接受任意公钥，仅用于本地联调）
- 交互式行模式 Shell：支持 `ls`、`cat`、`uname -a`、`clear`、`exit`、退格、Ctrl+C；支持 `ps` 等普通命令
- 为保护运行环境信息，示例会把 exec / Shell 输出中的真实主机名统一替换为固定的 `mock-web-01`
- exec 通道：执行系统监控、systemd、Docker、进程管理相关的真实 `sh -c` 命令，返回真实输出与退出码
- SFTP 子系统：映射到 `--root` 指定的本地目录，支持列目录、读、写、创建、重命名、删除、stat，可用于联调远端编辑器、批量删除、递归搜索
- direct-tcpip：支持端口转发联调

启动方式：

```bash
mkdir -p /home/user/nimbus-test/sftp-root/config /home/user/nimbus-test/sftp-root/docs
printf 'server {\n    listen 8080;\n    root /var/www/html;\n}\n' > /home/user/nimbus-test/sftp-root/config/nginx.conf
printf '# Runbook\n\n1. 检查服务状态\n2. 查看日志\n' > /home/user/nimbus-test/sftp-root/docs/runbook.md
cargo run --example mock_sshd -- --port 2222 --root /home/user/nimbus-test/sftp-root
```

随后在应用里新建主机：地址 `127.0.0.1`、端口 `2222`、用户名 `nimbus`、密码 `nimbus-demo`，即可完整体验 SSH 终端、SFTP 文件管理、远端代码编辑、系统监控、进程管理、服务管理错误态与 Docker 错误态、端口转发。该示例仅用于本地联调，不具备生产环境所需的安全加固。注意：`mock_sshd` 每次启动会生成新的临时主机密钥，重启后需要删除数据目录中的 `known_hosts.json` 或移除对应指纹，否则 TOFU 校验会按设计中止连接。

服务管理与 Docker 页面的成功列表路径需要远端存在可用的 `systemctl` / `journalctl` 或 `docker` CLI；在普通 Linux VPS 上直接使用真实命令。若仅在开发机验证界面，可以在启动 `mock_sshd` 时临时在 `PATH` 前置测试 shim，但应用本身不附带、也不会自动调用任何模拟输出。

## 安全设计

- 主机密钥首次连接记录指纹，后续指纹不一致会中止连接并提示可能的中间人风险
- 仅当勾选“记住密码 / 凭据”时才保存密码或私钥口令到本机 `data.json`；未勾选时仅当次会话使用
- 配置备份导出强制清空 `password` / `passphrase` 并关闭 `remember_secret`，导入时保留本机已有凭据
- 导出 OpenSSH config 只写连接字段，不包含密码与私钥口令，Unix 权限 0600
- 终端会话日志导出由用户主动触发，写入本机 `downloads/`，内容为去除 ANSI 控制符的纯文本
- 密钥管理仅操作应用数据目录下的 `keys/`；系统 `~/.ssh` 中的密钥需要用户显式导入
- 代码编辑器仅读写用户主动打开的文件：本地文件经文件对话框选择，远端文件经 SFTP 读取 / 写回；本地与远端均限制 4 MB 并拒绝二进制文件；不执行文件内容
- 服务管理、Docker、进程结束通过独立 SSH exec 通道执行固定形式的命令，单元名 / 容器 ID / PID 参数经 shell 引号转义；操作结果完全以远端退出码与输出为准
- 无遥测、无云端同步、无内置演示数据

## 快捷键

| 快捷键 | 作用 |
| --- | --- |
| `Ctrl+K` | 打开 / 关闭命令面板 |
| 上下方向键 + `Enter` | 在命令面板中选择并打开条目 |
| `Esc` | 关闭命令面板、编辑器查找栏或当前弹窗 |
| `Ctrl+1` .. `Ctrl+9` | 切换工作台 / 终端 / 主机 / SFTP / 代码编辑 / 隧道 / 片段 / 密钥 / 系统监控 |
| `Ctrl+Shift+E` | 进入代码编辑器 |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | 在所有终端会话间循环切换 |
| `Ctrl+Shift+C` | 复制终端屏幕内容 |
| `Ctrl+Shift+V` | 粘贴到终端 |
| `Ctrl+=` / `Ctrl++` / `Ctrl+-` / `Ctrl+0` | 增大 / 减小 / 重置终端字号（14 px） |
| `Ctrl+S`（编辑器 / 文件管理内嵌编辑器） | 保存当前标签（远端标签直接写回远端） |
| `Ctrl+Shift+S`（编辑器） | 本地标签另存为；远端标签提示直接写回远端 |
| `Ctrl+F`（编辑器 / 文件管理内嵌编辑器） | 打开 / 关闭查找替换栏 |
| `Enter` | 在快速连接输入框中触发连接 / 在 SFTP 搜索框中触发搜索 / 在命令面板打开选中条目 |

## 项目结构

```
.
├── Cargo.toml / Cargo.lock        # 包版本 1.5.0
├── README.md
├── build.rs                       # Windows 目标下编译并链接 .rc 图标 / 版本资源
├── assets/fonts/                  # 内置 Noto Sans SC 与 JetBrains Mono 字体
├── assets/icons/nimbus.ico        # 多尺寸应用图标（256 PNG + 16/24/32/48/64/128 BMP）
├── assets/nimbus.rc               # Windows 图标资源与 VERSIONINFO 1.5.0
├── examples/mock_sshd.rs          # 本地联调模拟 SSH / SFTP / exec / 转发服务端（主机名脱敏）
├── screenshots/                   # 十二个页面 + settings-data + hosts-batch + sftp-editor，共 15 张 1440x900 截图
│   └── extras/                    # 内嵌编辑查找 / 传输队列 / 窄窗口、主机详情 / 连通性、SFTP 批量 / 搜索 / 跳转、编辑器查找 / 窄窗口、服务 / 容器日志、进程结束确认
├── dist/nimbus-ssh                # Linux x86_64 release 可执行文件
├── dist/nimbus-ssh.exe            # Windows x64 release 可执行文件（单文件 GUI，内嵌图标与版本资源）
├── src/
│   ├── main.rs                    # 入口、CLI 参数、运行时窗口图标、Windows 父控制台附着
│   ├── app.rs                     # 状态机、会话管理、事件处理、页面过渡、连接遮罩、SFTP 状态、远端编辑事件分发
│   ├── models.rs                  # 主机、隧道、片段、密钥、设置、进程快照、远端条目等数据模型
│   ├── remote_ops.rs              # systemd 服务 / Docker 容器数据模型、输出解析、错误友好化与状态结构
│   ├── store.rs                   # 数据目录初始化、持久化、容错、脱敏备份导出
│   ├── config_ops.rs              # known_hosts 管理、备份导入合并、OpenSSH config 解析 / 导出
│   ├── events.rs                  # 后台线程到 UI 的事件定义
│   ├── ssh.rs                     # russh 客户端、SFTP 工作线程、exec 命令、监控 / 服务 / Docker / 进程管理、端口转发
│   ├── pty.rs                     # 本地伪终端会话（Unix PTY / Windows ConPTY）
│   ├── terminal.rs                # vt100 终端状态、ANSI 去除与单元格渲染
│   ├── editor.rs                  # 编辑器状态、语言识别、语法高亮、本地文件读写、远端标签与远端请求模型
│   ├── keys.rs                    # 应用密钥库生成、导入、指纹（仅应用 keys/ 目录）
│   ├── theme.rs                   # 中性灰 / 纯白 / 墨蓝配色、字体注册与无阴影全局样式
│   ├── widgets.rs                 # 按钮、输入框、下划线标签页、切换、图表、环形 spinner、加载遮罩
│   ├── shell.rs                   # 自绘标题栏、侧边栏、命令面板、点击穿透 Toast 绘制层、全局连接遮罩、缩放手柄
│   ├── modals.rs                  # 业务弹窗与表单提交（主机 / 主机详情 / 批量分组 / 批量标签 / 隧道 / 片段 / 密钥 / SFTP / 远端编辑器 / 日志查看器）
│   └── pages/                     # 十二个页面：dashboard/terminal/hosts/sftp/editor/tunnels/snippets/keys/ops(services,docker)/monitor/settings；sftp.rs 含内嵌远端编辑器面板
└── target/                        # 构建产物（debug/release）
```

## 功能边界与已知限制

- 代码编辑器为轻量编辑器：不提供 LSP、语法检查、调试、Git 集成或终端面板；查找栏支持匹配计数与全部替换，不解析正则表达式
- 远端编辑器（“代码编辑”的远程模式与“文件管理”内嵌编辑器共用同一编辑器状态）通过 SFTP 直接读写远端文件，单文件上限 4 MB，检测到 NUL 字节按二进制文件拒绝打开；不做远端变更冲突检测，保存采用最后写入覆盖；不持久化远端路径与会话，断线后需要重新进入远程模式 / 重新打开文件
- 文件管理内嵌编辑器仅展示当前 SFTP 会话的远端标签；切换到传输队列后编辑内容保留在标签中，但不会自动保存；内嵌编辑器的上传 / 新建文件夹按钮在窄宽度下为纯图标按钮（悬停有 tooltip）
- 主机批量连接只对已保存密码或未加密私钥的主机发起，未保存凭据、已加密私钥或已有活动会话的主机会被跳过并在 Toast 中汇总原因；连通性检测为 TCP 端口探测，不验证 SSH 认证与主机指纹
- 主机批量面板在 1080x680 窄窗口下操作按钮会自动换行（8 个按钮分两行显示）
- 服务管理仅支持使用 systemd 的 Linux 主机；日志固定读取最近 160 行；操作服务通常需要 root 或 polkit 授权；非 systemd 环境会如实显示错误
- Docker 页面依赖远端 `docker` CLI 与可访问的 Docker daemon；固定展示 `docker ps -a` 全部容器（不提供创建 / 删除 / 进入容器终端）；日志固定读取最近 200 行
- SFTP 批量删除与单个删除一样只删除文件或空目录，不递归删除非空目录；失败项会在完成后汇总提示
- SFTP 递归搜索只匹配文件名（不区分大小写的子串），深度上限 10、目录访问上限 2000、结果上限 300、超时 25 秒，跳过符号链接目录，不搜索文件内容
- 进程管理只支持发送 SIGTERM / SIGKILL，不提供进程树、信号选择或交互式终端；无权限或进程已退出时会在 Toast 中提示失败
- 系统监控仅支持远端 Linux 主机（依赖 `/proc`、`free`、`df`、`ps` 与 `/etc/os-release`）；进程快照取 `ps` 按 CPU 排序的前 8 项，在使用 BusyBox `ps` 的精简系统上可能无法返回
- 动态隧道实现的是 SOCKS5 `CONNECT`（TCP），不支持 SOCKS5 UDP 或 BIND
- 终端为本机自绘 VT100 渲染器，已覆盖常用 ANSI 256 色 / truecolor / 回滚 / 窗口缩放；未实现完整的 xterm 鼠标上报与六格线协议
- 应用密钥生成支持 Ed25519；可导入 OpenSSH 格式私钥
- `known_hosts.json` 采用独立 JSON 格式，不与 `~/.ssh/known_hosts` 共用
- 模拟 SSH 服务端仅用于开发联调，不用于生产环境，且依赖 Unix Shell 与 `/proc`，仅在 Linux / macOS 上运行
- Windows 1.5.0 已通过 `wrestool -l` 验证 7 个 `RT_ICON`、1 个 `RT_GROUP_ICON` 与 1 个 `RT_VERSION` 资源已嵌入 exe，`objdump -p` 确认子系统为 Windows GUI，`strings -el` 确认版本信息为 1.5.0；本轮构建环境未安装 Wine，未在 Wine 中重跑 Windows 界面。桌面图标显示与 SSH / SFTP / 远端编辑 / 服务管理 / Docker / 进程管理行为建议在 Windows 10 / 11 实机确认
- Windows 上生成的密钥文件依赖用户配置目录的 NTFS ACL，不额外调用 icacls 收紧权限

## 许可证

MIT