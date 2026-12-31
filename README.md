# Physics ｜ VR 物理实验室

**戴上头显，亲手改变一个条件，再用自己测出的数据检验猜想。**

[六组动画分镜](specs/experiments/README.md)　·　[96 个实验](specs/catalog.md)　·　[产品需求](SPEC.md)　·　[首版范围](specs/milestones/M01.md)　·　[开发路线](specs/roadmap.md)

**0.4.0-dev（2）体验版已装到 Quest 3。** 普通版代码 `73cb91f`，本阶段已暂停。打开中文实验目录即可浏览 12 个领域、96 个实验。优先试单摆、斜坡滚动、水波干涉、单粒子双缝和熔化实验。用「测量图与对照」选取样本，点「固定此读数」后可从台面回到该点。单摆使用自己的过门记录与回看控件。

[体验范围、未结项与恢复方式](progress/quality/q04/pause.md) · [构建与设备证据](ACCEPTANCE.md) · [首次成绩](progress/summary.md) · [Fork 记录](progress/fork/summary.md)

## 从头显开始

应用库 → 未知来源 → **Physics 物理实验室**。普通版与增强版默认打开「实验目录」。先选领域，再选实验。默认八题属于经典力学，第一项是单摆，第三项是斜坡。查找时按中文或编号逐字选择，换页浏览其他候选。选题后点上方「实验目录」暂停并返回。已有存档需主动恢复。

普通「上一项」「下一项」按全目录顺序循环。只有主动点「三站课」才会在水波、经典光和单粒子双缝之间轮换。点「退出课程 · 实验目录」即可结束。不要在找不到入口时盲点删除键。

1. **先留一条测量。** 进入 WAV-01。点「播放」，观察两路水波，点「暂停」和「采样」。相同位置的一次过零足以证明节点吗？点「保留 A」。
2. **只改一个条件。** 横拖相位圆环，或先选右边参数再用增减键。把相位调至半周（π rad）。重新播放、暂停、采样。用「翻读数」比较两周期振幅与瞬时水位，注意两种读数的含义。在三站课中可用「三站轮换」转到经典光和单粒子双缝。
3. **回到证据。** 「测量图与对照」中换通道、选组、点「定位这一刻」。回看只读。「证据助教」可切换样本和读数、查看讲解和推导，或用「核对 A/B」比较实测。缺少同名、同单位、同一时刻的对照时会提示补测。遇到“缺测”不能按零处理。QO-08 可分别指向球心和选基拨盘。
4. **保存与复验。** 点「保存导出」，等待成功提示。重开同题后点「恢复」。实验记录保存在应用文件目录的 `runs/`。开课请选「课程 / 教师与学生」，内含「双缝两站课」「双光子诊断」和本地双席预览。头显预览不代表已与另一台设备连接。

普通包无网络与麦克风权限。助教默认使用本地规则。增强包 `com.dsoyet.physics.plus` 独立签装，提供需要额外权限的路径，本次未部署。隔离包 `com.dsoyet.physics.test` 仅供受锁测试。没有已授权的模型时，仍可做实验并查阅本地证据。

## 逐题离屏复核

在激活 MSVC 的干净候选检出中运行 `task prepare`。以源码提交的 40 位 SHA 为 REV。不要重用旧证据目录。原图、运行样本和 APK 留在 `dist/quality/q04/REV/`，评审原文在 `progress/quality/q04/review/`。

1. 运行 `task quality-check`。设置本进程的 `PHYSICS_TOUR_DIR` 指向该轮绝对路径下的 `tour`，执行 `task tour`。它从目录开始，分题抓持、松手、快进、采样、回看与查证。真机脚本使用相同动作。
2. 设 `PHYSICS_IDS=MEC-03`（多题逗号分隔，未设时全量），执行 `task quality-frames`，然后 `task quality -- REV --seal MEC-03`。用 `manifest.json` 对照每眼视图和样本。主机按 M01 的 1680 × 1760 分辨率模拟左右非对称视锥，瞳距 64 mm。该输出不代表合成器画面。
3. 未写过相关实现的独立席位先看首版基准，再逐题逐张打开原图，按[六维标准](specs/acceptance/visual-review.md)记录画面事实、图名、提交、索引摘要和查看回执。退回时保留原件，在修复提交另建证据。汇总器不能代替看图。
4. 清除选题过滤，运行 `task quality-observations -- REV`、`task quality-science -- REV`。将同源构建三件套 apk、build、sha256 放入 `packages/`。补齐证据后用 `task quality-observations -- REV --reuse` 归并。真机结果加 `--device` 和本轮脚本目录。运行 `task quality -- REV --output dist/quality/q04/report.json` 重算。缺证、未测和未审留在分母内。

## 两分钟复查

从头显的应用库「未知来源」启动 **Physics 物理实验室**（`com.dsoyet.physics`）。坐姿，任一只 Touch 即可。默认静音，面向正前方。选择经典力学第一项。想先看效果，点右下「示例回放」，再点「退出示例」返回手动实验。

1. **定位与释放**　摇杆上下调高低、左右调远近。按住 A 或 X 再上下调比例，按摇杆或点「重定位」回到面前。用扳机射线拖左侧调节扣到 0.25 m，猜摆长四倍时的周期比或跳过。拉球到 +5°，松手后点「开门计时」。也可把台面移近，用握把近抓。拖动时摇杆左右微调，B 或 Y 取消。
2. **找出半周期**　等约 11 秒，十周期均值应约 1.0035 s。暂停，点曲线上相邻实心和空心方块，看反向提示。再选两个实心点。试单步、继续和慢放。实心代表向负角方向过门，自动读数只用开门后的前 11 个实心点。
3. **换手与对照**　保留 A、复位。换另一手，轻扣扳机让射线切换过来。选 1.00 m，试在待发抓球时暂时失去追踪，恢复后先松开，球应保持待发。重新抓取到 +5°、松开、开门。等约 21 秒，均值约 2.0070 s。暂停，拖曲线或下方整段时间条回到前 10 秒，看两只摆和游标同步。A 记录结束后会提示缺测。
4. **重开**　点「保存导出」，看到成功提示后「退出应用」。重开后选择单摆，再点「恢复记录」，应在暂停状态看到最近保存的实验。可复位再试 60° 与「小角预测」，或只改重力。注意双眼清晰度、重影、目标可达性和舒适度。

单摆单轮上限 180 s，曲线窗口最多 24 s。继续从最新状态推进，回看不会重写测量。调整摆长和重力前先复位。每次释放创建新运行，保留 A 后 B 从新的静止初态开始。十周期完成、保留、复位或正常退出时自动保存当前运行。导出位置为应用外部文件目录的 `runs/`（不可用时退到内部目录），每个边界保留 CSV 和 JSON，`recent.json` 指向最近一次保存。「删除」须二次点击，会删除当前运行的本地记录。示例与手动记录隔离。

单摆的「秒表」独立于光门。三轮分别取 0.25、0.50、1 m，固定 5° 与重力。完成十周期后用「收集拟合」，按过原点斜率估算重力。可先「隐藏重力」，再「揭示重力」。用 60° 组检验小角近似，别把它混入小角拟合。点「能量」查看随游标变化的动能和势能。

## 构建和离线复验

CS64 工具链为 Windows、Git、Task、uv、Rust stable 与 `aarch64-linux-android`、JDK、Android SDK 36 / Build Tools 36.0.0、NDK 30。沿用 `ANDROID_HOME`、`ANDROID_NDK_HOME`。首次准备需访问锁定的 xr、字体、OpenXR loader 和包管理器。可用 `PHYSICS_XR_SOURCE` 指向只读本地 Git 镜像。签名身份由本机首次构建生成在仓库外的 LocalAppData / Physics / signing 下，升级需保留此目录。

在激活 MSVC 的终端，从仓库根执行。以下是新工作目录的构建入口。已有本地证据时先读验收记录，避免覆盖原输出。

```powershell
task prepare
task test
task science
task tour
task build
```

- `task build` 默认写入 `dist/physics.apk`。**已安装的普通版保留在 `dist/quality/q04/73cb91f0a4c16f742498f8a1c80267d8dd953401/packages/physics.apk`**。原工作树的 `dist/physics.apk` 是上次暂停的 9615239，不能混用。需要重新部署时，从目标提交在单独工作目录生成同签名包，经受锁入口操作。
- `task scripted` 和 `task enhanced` 分别生成自动化包和增强包。三种构建均检查签名、对齐、权限与编入包的目录。离屏验收 `task frames` 使用主机 Vulkan，不在性能采集期间运行。
- 设备入口为 `task install`、`task catalog`、`task script`、`task perf`、`task verify`。只在当前进程设置经授权的唯一 `PHYSICS_ADB_TARGET`。入口通过[共享启动器](tools/quest.py)核验 XR 固定脚本并持有 `Global\Quest3-XR-Test`，在锁内检查身份、占用和清理。不要在锁外单跑探测、嵌套加锁、操作 Look 或启用系统截图。场景与复查条件见[验收记录](ACCEPTANCE.md)。
- `task fork-report` 只读校验已提交的历史 Fork 台账，不依赖头显。加 `-- --local` 会核对 CS64 本次保留的原始证据。首次记录单独保存在 `progress/`，不与 Fork 合分。

使用 `task quality-view -- REV` 从封存目录重建本地 `viewer.html`。打开后可按题名检索、切换时刻、并排核对左右眼及对应样本。页面不联网，不改原图，也不为评审签字。复核历史提交 `23ccf10` 的成绩时使用 `task quality -- 23ccf109748ca97b6c71e77e359ebafc333b8580`。该提交的实际隔离包来自 `6dd416e`，详见[设备记录](ACCEPTANCE.md)。

## 从两次真实操作编排复验题

开发机上的 `task guide` 读取单个已导出的模拟实验配方。单摆选择两个过门编号，其他题选择两个采样组号。只取共同的公开读数，排除预测和未到达的探头事件。引用无法重演时拒绝导出。以下命令使用本地示例，输出须为新文件。

```powershell
task guide -- draft dist/science/run-6.json 1 3 "只改变释放角，测量结果如何改变？" dist/question.json
task guide -- preview dist/science/run-6.json dist/question.json
task guide -- export dist/science/run-6.json dist/question.json dist/student.json --confirm
```

可在教师草稿中编辑 question、transfer 与 teacher_note。学生版只带题目、模型版本、样本号、时刻、量名和单位。教师批注、读数、答案和模型候选均不会复制给学生。另给学生提供允许使用的实验环境，勿发送包含答案的教师原档。

如有已获授权的本机 Ollama 模型，`task guide -- suggest RUN DRAFT MODEL NEW` 先预览选中字段和请求预算。只有用户明确追加 `--allow-local` 才请求本机服务，并将经引用验证的问题候选写入新教师草稿。模型无法修改原实验或自动采用建议。关闭命令可中断，离线编排不依赖服务。

## 开发机上复用记录

这些命令读取本地实验档案和开发端材料。示例的 `dist/` 输入取自验收工作目录，输出请指定新的文件或目录。授课时只给学生副本，不要分发教师草稿、评语或参考答案。

| 目的 | 示例 |
|---|---|
| 观察同一时刻与 A/B | `task observer -- dist/paths/runs/WAV-01.json`，无图形设备可加 `--headless` |
| 查仪器和误差来源 | `task registry -- 涡量 --detail` |
| 读取流场和升力 | `task field -- --probe 26.01 .5 .2` |
| 双光子光路与装置切换 | `task diagram -- dist/paths/runs/QO-01.json` |
| 生成单摆讲解草案 | `task author -- draft dist/science/run-1.json 单摆半周期与60°反例 dist/my-lesson.json` |
| 预览与采用 | `task author -- preview dist/science/run-1.json dist/my-lesson.json dist/teacher.html`。学生预览把 preview 改为 student，采用用 adopt 和末尾 `--confirm`，分别指定新文件 |
| 课程示例 | `task workshop -- demo dist/my-course`，另可用 create、edit、publish、play、review。HOM 诊断用 `task hom-lesson -- demo dist/my-hom` |
| 本地课堂 | `task classroom -- host dist/my-room.json QO-01`。在两终端分别用 `task classroom -- join PORT A dist/a.json` 与 `task classroom -- join PORT B dist/b.json`，按提示输入对应座位码。默认回环，限可信环境 |
| 只读投屏 | `task cast -- preview dist/paths/runs/QO-01.json`。显式开启后才接收配对，演示接收端用 `task cast -- receive 127.0.0.1 PORT` |
| 静音声化与字幕 | `task sonify -- render dist/paths/runs/QO-01.json dist/my-cues`，默认不播放或写音频 |
| 查看有来源的导入文件 | `task catalog-data -- HEP-05 dist/fork-data/pairs.json --beta 0.6`。随测试生成的双缪子和星表都是合成数据 |
| 主机素材检查 | `task assets -- probe ruler --require scale`、`task theme-lab`。保留量尺，必要刻度缺失时停用相应测量 |

### 独立复演与批注

```powershell
task journal -- init dist/my.sqlite
task journal -- dist/my.sqlite import dist/science/run-6.json
task journal -- dist/my.sqlite list
task journal -- dist/my.sqlite export 6 dist/my-export
```

导入建立独立副本。后续操作用 `task journal -- dist/my.sqlite apply ID REV ACTION.json`，REV 是列表中的当前修订号。例如 `{"op":"sample","tick":5600}` 从现有单摆检查点继续。派生使用 `{"op":"branch","id":601,"at":0,"field":0,"value":0.5,"unit":"m"}`。旧档从导入时刻开始记账，不推测丢失的操作。单摆分支只允许从释放时刻开始。未知主版本用 `task journal -- inspect RUN.json` 只读查看。数据库单轮删除要求明确确认，只移除副本，独立分支保留。

## 设计分镜与目标体验

以下是需求说明。实际可用内容和未测项以[逐题结果](progress/fork/summary.md)为准。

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
