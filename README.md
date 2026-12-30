# Physics ｜ VR 物理实验室

**戴上头显，亲手改变一个条件，再用自己测出的数据检验猜想。**

[六组动画分镜](specs/experiments/README.md)　·　[96 个实验](specs/catalog.md)　·　[产品需求](SPEC.md)　·　[首版范围](specs/milestones/M01.md)　·　[开发路线](specs/roadmap.md)

> M01 已交付中文单摆实验室，Quest 3 可独立离线运行。[验收与未测项](ACCEPTANCE.md) · [单摆算例](specs/experiments/pendulum.md) · [实现边界](specs/milestones/M01.md)。这是已发布的开发基线。

**本轮目标 · 尚待启动**　一个 Ultra 根会话完成 12 领域 96 项实验、M02–M05 和全部原候选能力。原有单摆保留并补强，新增目标 95 项。下述操作和命令对应当前 M01，开发进度与已验收版本分开记录。

[全量 ACP 执行稿](specs/planning/FULL-ACP.md)　·　[96 项逐题验收](specs/planning/coverage.md)　·　[功能全表](specs/planning/capabilities.md)　·　[任务依赖](specs/planning/tasks.toml)　·　[单次成绩](specs/acceptance/full.md)

## 两分钟复查

从头显的应用库「未知来源」启动 **Physics 单摆实验室**（`com.dsoyet.physics`）。坐姿，任一只 Touch 即可。默认静音，面向正前方。想先看效果，点右下「示例回放」，再点「退出示例」返回手动实验。

1. **定位与释放**　摇杆上下调高低、左右调远近。按住 A 或 X 再上下调比例，按摇杆或点「重定位」回到面前。用扳机射线拖左侧调节扣到 0.25 m，猜摆长四倍时的周期比或跳过。拉球到 +5°，松手后点「开门计时」。也可把台面移近，用握把近抓。拖动时摇杆左右微调，B 或 Y 取消。
2. **找出半周期**　等约 11 秒，十周期均值应约 1.0035 s。暂停，点曲线上相邻实心和空心方块，看反向提示。再选两个实心点。试单步、继续和慢放。实心代表向负角方向过门，自动读数只用开门后的前 11 个实心点。
3. **换手与对照**　保留 A、复位。换另一手，轻扣扳机让射线切换过来。选 1.00 m，试在待发抓球时暂时失去追踪，恢复后先松开，球应保持待发。重新抓取到 +5°、松开、开门。等约 21 秒，均值约 2.0070 s。暂停，拖曲线或下方整段时间条回到前 10 秒，看两只摆和游标同步。A 记录结束后会提示缺测。
4. **重开**　点「保存导出」，看到成功提示后「退出应用」。重开点「恢复记录」，应在暂停状态看到最近保存的实验。可复位再试 60° 与「小角预测」，或只改重力。注意双眼清晰度、重影、目标可达性和舒适度。

单轮上限 180 s，曲线窗口最多 24 s。继续从最新状态推进，回看不会重写测量。调整摆长和重力前先复位。每次释放创建新运行，保留 A 后 B 从新的静止初态开始。十周期完成、保留、复位或正常退出时自动保存当前运行。导出位置为应用外部文件目录的 `runs/`（不可用时退到内部目录），每个边界保留 CSV 和 JSON，`recent.json` 指向最近一次保存。「删除」须二次点击，会删除当前运行的本地记录。示例与手动记录隔离。

## 构建和离线复验

CS64 工具链为 Windows、Git、Task、uv、Rust stable 与 `aarch64-linux-android`、JDK、Android SDK 36 / Build Tools 36.0.0、NDK 30。沿用 `ANDROID_HOME`、`ANDROID_NDK_HOME`。首次准备需访问锁定的 xr、字体、OpenXR loader 和包管理器。可用 `PHYSICS_XR_SOURCE` 指向只读本地 Git 镜像。签名身份由本机首次构建生成在仓库外的 LocalAppData / Physics / signing 下，升级需保留此目录。

```powershell
task prepare
task test
task science
task frames
task build
```

- `task science` 写入 `dist/science/`，含七组过门表、配方、能量漂移、减半步长与小角反演。`cargo run --locked -p model -- replay dist/science/run-6.json dist/check.csv` 从命令复演到新文件。把 `replay` 换成 `samples` 只读原始样本。
- `task frames` 在开发机 Vulkan 上无声导出三张应用离屏帧。禁止在性能窗口执行。普通包不带图片读取、指令注入、网络或 Operator 层。
- `task build` 验证并签署 `dist/physics.apk`。单独部署用 `task install`。所有设备任务要求当前进程的 `PHYSICS_ADB_TARGET` 为已授权的唯一无线端点。先 `task probe`。需要完整串行复验时另构建 `task scripted`，然后 `task verify`。单项分别为 `task script`、`task perf`。测试包独立，验收结束保留普通包。
- `install`、`script`、`perf` 和 `verify` 在 CS64 自动使用 [XR 公共 PowerShell 7.4+ 工具](https://github.com/dsoyet/xr/blob/815aa071a15a1db4cf6b16393103cc629efc65bb/quest-test.ps1)。一次 `verify` 全程持有 `Global\Quest3-XR-Test`。只读探测、离线任务和构建可并行。[启动器](tools/quest.py) 校验固定 SHA-256，优先复用同级 XR 仓库，缺失或版本不符时从 GitHub 获取指定提交并缓存在 `dist/`。此版本独立于 Rust 适配器。环境变量 `QUEST3_TEST_TIMEOUT_SECONDS` 控制最长等待秒数，默认 300。遇到中断记录先按 [XR 恢复说明](https://github.com/dsoyet/xr/blob/815aa071a15a1db4cf6b16393103cc629efc65bb/README.md#shared-quest-3-test-lock-on-cs64) 核查，保留其他项目资源。
- [XR 依赖与资产来源、补丁和性能口径](ACCEPTANCE.md) · [协作约定](AGENTS.md)。

## 全量开发分镜

[参考项目与需求对应表](specs/research/README.md)　·　[调研原文](specs/research/physics-vr-references-20261230.md)　·　[Look / XR 复用清单](specs/contracts/look-xr.md)　·　[历史 M01 执行稿](specs/planning/M01-ACP.md)

![单粒子双缝实验。标记态相同与正交时，落点积累出不同的分布](specs/figures/double-slit.svg)

### 如果只看一个实验

从[水波、光与单粒子](specs/experiments/interference.md)开始。用双手分开两列水波，再把它们合起来，让探针安静下来。换上光具座，只动缝宽，让第三级亮纹消失。最后把光源切到逐次发射，每次只出现一个落点。保持双缝开放，改变路径标记，观察干涉条纹怎样消失。

本轮要求 AI 能把“这里为什么暗”定位到你指着的探针、屏幕位置和当前时刻。只看一张水面截图时，它应当请你再看一段时间。只有一个落点时，它应当说明缺哪些证据。一个问题可以留下预测、操作、原始读数和能重做的对照。

### 按兴趣看分镜

| 想试什么 | 关键动作 | 能学到什么 |
|---|---|---|
| [单摆重力计](specs/experiments/pendulum.md) | 拉长摆绳，选取两次过门 | 测量怎么定义，小角近似何时失效 |
| [三种干涉](specs/experiments/interference.md) | 消掉节点、亮纹或条纹对比度 | 位移、强度与概率的区别 |
| [磁体穿线圈](specs/experiments/induction.md) | 用手推磁体，触摸磁通曲线的切线 | 变化率如何决定电动势 |
| [双光子干涉](specs/experiments/hom.md) | 对齐波包，转动偏振环，诊断未知失配 | 不可区分性如何影响联合探测 |
| [光钟与同时性](specs/experiments/relativity.md) | 把时间轴提起来，移动接收相机 | 发生顺序和接收顺序有什么差别 |
| [双星反演](specs/experiments/binary.md) | 从谱线拉出两套不同轨道 | 为什么观测相同，质量却可相差八倍 |

### 从单摆扩展到完整实验室

1. **第一版的大小。** [M01 单摆](specs/milestones/M01.md)已经验证核心路径。本轮干涉三站与其他实验全部纳入，不在单个里程碑处等待反馈。
2. **空间表现。** [15 类可视化](specs/modules/visualization.md)覆盖从场切片、相位叠加到时空图。每一层都对应一个可测的问题。
3. **AI 介入程度。** [AI 实验伙伴](specs/modules/ai.md)默认按需唤起，能引用、标记、建议、设计对照。应用改动需预览并确认，离线也能完成实验。

继续查阅 [技术架构](specs/architecture.md)、[协作规则](AGENTS.md)、[任务依赖](specs/planning/tasks.toml) 或 [物理验收](specs/acceptance/science.md)。动图为原创教学示意，若客户端只显示静态帧，可在[分镜页](specs/experiments/README.md)查看读图说明。
