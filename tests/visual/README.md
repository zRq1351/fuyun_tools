# 视觉回归

对关键窗口页面截图，与仓库中的基线做像素比对，防止改样式时误伤其他页面。

## 用法

```bash
# 仓库根目录
node scripts/visual-regression.mjs --update     # 首次使用：先生成本机基线
node scripts/visual-regression.mjs              # 比对，有差异退出码 1
node scripts/visual-regression.mjs --filter=clipboard
node scripts/visual-regression.mjs --list
```

产物：

| 路径 | 说明 |
| --- | --- |
| `tests/visual/baselines/*.png` | 基线图，**不入库**（本机生成，见下方说明） |
| `.workbuddy/tmp/visual-diff/*.diff.png` | 失败时的差异图：红色=变化像素，灰色幽灵=当前画面 |
| `.workbuddy/tmp/visual-diff/*.actual.png` | 失败时的实际截图 |

## 覆盖用例

| 用例 | 页面 | 尺寸 | 主题 |
| --- | --- | --- | --- |
| settings-dark / settings-light | 设置中心 | 1160×780 | 深 / 浅 |
| clipboard-dark / clipboard-light | 剪贴板 | 900×620 | 深 / 浅 |
| image-clipboard-dark | 图片剪贴板 | 900×620 | 深 |
| launcher-dark | 启动器 | 640×620 | 深 |
| document-manager-dark | 文档管理（关闭欢迎弹窗） | 1000×640 | 深 |
| mirror-dark | 手机投屏 | 900×620 | 深 |

新增用例：在 `scripts/visual-regression.mjs` 的 `CASES` 里加一行，然后 `--update` 生成基线。

## 实现要点

- **零 npm 依赖**：通过 CDP 驱动本机 Edge/Chrome，像素比对在浏览器里用 `canvas` 完成，差异图直接由 canvas 导出。
- **稳定性**：截图前注入 CSS 关闭所有 transition/animation、隐藏滚动条与光标，固定 `deviceScaleFactor=1`，并等待字体就绪。
- **容差**：单通道差 ≤ 12 视为相同；变化像素占比 ≤ 0.1% 判通过（抗抗锯齿噪声）。
- **主题**：通过给 `html` 设置 class 与 `data-theme` 切换，不依赖真实后端。

## 什么时候跑

- 改任何页面样式 / 主题令牌后
- 发版前
- 拿到别人的 UI 改动 PR 时

## 为什么基线不入库

基线是**本机渲染结果**：字体、抗锯齿、Edge 版本、DPI 都会影响像素。换一台机器几乎必然出现整体轻微差异，入库的基线反而会制造噪音。

因此基线由使用者本地生成（`--update`），仓库只保留脚本与用例定义——这样：
- clone 体积不受影响
- 每次 `--update` 得到的都是「和你本机一致」的参照
- 想长期留存某次改版前的样子，可以自行把 PNG 拷到别处或提交到自己的分支

## 注意

- 首次 clone 后必须先跑 `--update`，否则所有用例都会提示「缺少基线」
- 换了 Edge 大版本或改过系统缩放后，先 `--update` 一次再继续比对
