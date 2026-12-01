# winget 清单

本目录存放 [Windows Package Manager](https://learn.microsoft.com/windows/package-manager/) 清单，用于把 fuyun_tools 提交到社区仓库 [microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs)。

```
manifests/f/fuyun/tools/<版本>/
├── fuyun.tools.yaml                  # 版本清单
├── fuyun.tools.installer.yaml        # 安装器与 SHA256
├── fuyun.tools.locale.zh-CN.yaml     # 默认语言（ManifestType: defaultLocale）
└── fuyun.tools.locale.en-US.yaml     # 英文（ManifestType: locale）
```

## 本地校验

```powershell
cd packaging/winget/manifests/f/fuyun/tools/0.8.59
winget validate --manifest .
winget show --manifest .          # 预览展示效果
```

## 发新版时怎么更新

1. 复制上一版目录为新的版本号目录（例如 `0.8.60`）。
2. 四个文件里的 `PackageVersion` 全部改成新版本；locale 文件里的 `ReleaseNotesUrl` 同步。
3. 取新安装包的 SHA256——**不必下载**，直接用 GitHub API 的 digest 字段：

   ```powershell
   curl("https://api.github.com/repos/zRq1351/fuyun_tools/releases/tags/v0.8.60") |
     ConvertFrom-Json | Select-Object -ExpandProperty assets |
     Where-Object name -like '*-setup.exe' |
     Select-Object name, digest
   ```

   把 `digest` 里的 `sha256:` 后面的值填入 `InstallerSha256`（大写）。
4. 更新 `InstallerUrl` 里的版本号与 `ReleaseDate`。
5. `winget validate --manifest .` 通过后提交到本仓库。

## 提交到 winget-pkgs

1. Fork `microsoft/winget-pkgs`。
2. 把本目录下的 `f/fuyun/tools/<版本>/` 整个复制到 fork 的 `manifests/f/fuyun/tools/` 下。
3. 开 PR，标题：`New version: fuyun.tools version 0.8.60`。
4. 机器人会跑 `wingetbot` 校验；首次提交（新包）通常需要几天人工审核，之后的新版本通常几小时内合并。

合并后用户即可：

```powershell
winget install fuyun.tools
```

## 注意

- `InstallerType` 用 `nullsoft`：Tauri 的 NSIS 安装包即此类型，静默参数 `/S`。
- `Scope: user` + `InstallModes` 保留 `silent` / `silentWithProgress`，避免 winget 调用交互式安装卡住。
- `AppsAndFeaturesEntries.ProductCode` 填注册表里卸载键的名字（本项目为 `fuyun_tools`），便于 winget 识别已安装版本。
- 清单 schema 版本升级时（`ManifestVersion`），四个文件的 `$schema` 注释也要一起改。
