# 逸扉面板 · EffiPanel

<p align="center">
  <img src="docs/screenshots/icon.png" width="88" alt="逸扉面板图标" />
</p>

轻量 Windows 效率面板：`Alt+Space` 唤起 + 键位绑定直达 + 剪贴历史 + 选区截图标注 / 贴图 + 草稿。

当前源码版本 **0.1.2**，此仓库提供界面优化与安全修复后的开发预览。

<p align="center">
  <img src="docs/screenshots/panel.png" alt="逸扉面板主面板：键位网格与首页 Dock" />
</p>

## 功能

| 能力 | 说明 |
|------|------|
| **面板唤起** | 默认 `Alt+Space`；出现在光标所在显示器正中；`Esc` 隐藏；可选手失焦隐藏、始终置顶 |
| **键位绑定** | 网格绑定 App / 文件夹 / 网页 / 内置操作；拖拽交换；右键菜单；网页显示站点图标 |
| **直达热键** | 默认修饰键 `Ctrl` + 已绑定键，不弹面板直接执行。已运行的应用再按一次会切前台 / 最小化 |
| **统一搜索** | 面板内 `Space`：应用 / 键位 / 收藏 / 最近 / 内置操作 / 剪贴文本；拼音与最近使用排序；空查询显示最近+收藏。索引含开始菜单、桌面、商店快捷方式，设置里可加扫描目录 |
| **首页** | 最近使用、收藏、截图 / 剪贴 / 草稿等快捷操作 |
| **剪贴历史** | 文本 / 图片 / 文件；搜索筛选、收藏；`↑↓` / `1–9` / Enter 贴回；去空白、JSON、大小写、时间戳变换；忽略名单与贴回策略 |
| **选区截图** | 全屏冻结 + 窗口吸附；矩形 / 箭头 / 文字 / 马赛克 / 画笔 / 高亮 / 序号；撤销重做；延迟 3 秒截图；贴到屏幕；取色；复制或保存 |
| **草稿** | 多单元格草稿，简单算式求值，Enter 复制 |
| **外观** | 浅色 / 深色 / 跟随系统；强调色 |
| **托盘常驻** | 左键打开面板；菜单：显示面板 / 设置 / 重新注册热键 / 退出。热键部分失败时弹窗提示 |
| **开机启动** | 设置中可选（HKCU Run） |
| **配置备份** | 设置页导出 / 导入 `config.json` |

## 界面

统一搜索（`Space`）、剪贴历史、热键设置：

<p align="center">
  <img src="docs/screenshots/search.png" width="49%" alt="统一搜索：最近、收藏、键位与剪贴" />
  <img src="docs/screenshots/clipboard.png" width="49%" alt="剪贴历史：文本、文件与键盘贴回" />
</p>

<p align="center">
  <img src="docs/screenshots/settings.png" alt="设置：唤起键、直达修饰键与系统保留组合" />
</p>

## 默认热键

| 项 | 默认值 |
|----|--------|
| 唤起面板 | **`Alt+Space`** |
| 直达修饰键 | **`Ctrl`**（即 `Ctrl+A`… 触发已绑定键） |

可在 **设置** 中修改，并可用 **检测热键冲突**。若注册失败，托盘菜单可选 **重新注册热键**。

已有安装若 `config.json` 里仍是 `Ctrl+Space`，不会自动改写，请在设置里重新录制。

绑定 `C` / `V` / `A` / `Z` 等键时，默认**不会**注册 `Ctrl+C/V/A/Z` 这类系统保留组合，以免复制粘贴失灵；这些键仍可在面板里点按执行。

### 热键冲突

默认 **`Alt+Space`** 可能与当前窗口的系统菜单、PowerToys Run 等冲突。若唤起无效：

1. 在逸扉面板 **设置** 中改成其他组合，或
2. 关闭占用该组合的软件，或
3. 托盘 → **重新注册热键**（改键或冲突解除后）

若改回 `Ctrl+Space`，Windows 上常被输入法占用（切换中英文）。

## 安装

### 安装包

本仓库当前先公开源码，尚未发布优化版安装包。后续安装包将在 [GitHub Releases](https://github.com/mesiphy/EffiPanel/releases) 提供；目前可按下方步骤从源码运行。推送 `v*` tag 或在 Actions 里手动跑 **Release** 工作流，会构建并上传 NSIS 安装包。

本机发布构建：

```powershell
npm ci
npm run tauri build
```

产物路径：

- 安装包：`src-tauri/target/release/bundle/nsis/*-setup.exe`
- 可执行文件：`src-tauri/target/release/effipanel.exe`

双击 `-setup.exe` 安装（默认当前用户，无需管理员）。需要 **WebView2** 运行时（Win10/11 通常已自带）。

### 开发运行

```powershell
git clone https://github.com/mesiphy/EffiPanel.git
cd EffiPanel
npm ci
npm run tauri dev
```

仅前端：

```powershell
npm run dev
```

核心模型测试：

```powershell
cd src-tauri
cargo test -- --nocapture
```

## 配置目录

运行时数据默认保存在本地 `%APPDATA%\EffiPanel\`：

| 文件 | 用途 |
|------|------|
| `config.json` | 热键、绑定、主题、设置 |
| `state.json` | 首次运行提示等 UI 状态 |
| `draft.json` | 草稿单元格 |
| `favorites.json` | 首页收藏 |
| `recent-launches.json` | 最近启动 |
| `clipboard/` | 剪贴历史元数据与图片 |

截图默认保存到 `%USERPROFILE%\Pictures\逸扉截图\`，可在设置中改目录。

### 隐私与使用边界

- 剪贴历史和草稿保存在本地，当前没有加密。进程忽略规则不能保证过滤所有密码或验证码；处理敏感内容时应暂停记录，重新启动后需检查记录状态。
- 仅导入可信来源的配置；应用和文件绑定本身具有启动本机程序的能力。网址绑定仅接受 HTTP(S)。
- 截图会话结束或取消后清理受管原图及中间文件；主动保存的图片和贴图副本按各自生命周期保留。文件删除不等于磁盘安全擦除。
- 网站图标加载可能联系第三方图标服务并发送网站域名，绑定内部地址前应考虑这一行为。
- 本次为源码开发预览，已进行依赖扫描及自动化回归；完整桌面交互、多显示器和安装包仍需后续测试。

## 技术栈

- **桌面壳:** [Tauri 2](https://tauri.app/)
- **前端:** React + TypeScript + Vite
- **后端:** Rust（纯逻辑 `cargo test`）

## 标识

| 项 | 值 |
|----|-----|
| 正式名称 | 逸扉面板 · EffiPanel |
| 中文名 / 英文名 | 逸扉面板 / EffiPanel |
| 版本 | `0.1.2` |
| identifier | `io.github.mesiphy.effipanel` |
| 默认唤起 | `Alt+Space` |
| 默认直达修饰键 | `Ctrl` |
| 安装包 | NSIS（`bundle.targets: ["nsis"]`），GitHub 资源名为 `EffiPanel_[version]_[arch]-setup.exe` |

源码包名与可执行文件使用 `effipanel`。当前仓库为 [mesiphy/EffiPanel](https://github.com/mesiphy/EffiPanel)。
