# Physics ｜ VR 物理实验室

**戴上头显，亲手改变一个条件，再用自己测出的数据检验猜想。**

[六组动画分镜](specs/experiments/README.md)　·　[96 个实验](specs/catalog.md)　·　[产品需求](SPEC.md)　·　[首版范围](specs/milestones/M01.md)　·　[开发路线](specs/roadmap.md)

> 当前为需求 0.2，已选定 M01 离线单摆。现有动画为二维示意，尚无可安装应用或真机结果。

[参考项目与需求对应表](specs/research/README.md)　·　[调研原文](specs/research/physics-vr-references-20261230.md)　·　[Look / XR 复用清单](specs/contracts/look-xr.md)　·　[首版 ACP 执行稿](specs/planning/M01-ACP.md)

![单粒子双缝实验。标记态相同与正交时，落点积累出不同的分布](specs/figures/double-slit.svg)

### 如果只看一个实验

从[水波、光与单粒子](specs/experiments/interference.md)开始。用双手分开两列水波，再把它们合起来，让探针安静下来。换上光具座，只动缝宽，让第三级亮纹消失。最后把光源切到逐次发射，每次只出现一个落点。保持双缝开放，改变路径标记，观察干涉条纹怎样消失。

AI 可以把“这里为什么暗”定位到你指着的探针、屏幕位置和当前时刻。只看一张水面截图时，它应当请你再看一段时间。只有一个落点时，它应当说明缺哪些证据。一个问题可以留下预测、操作、原始读数和能重做的对照。

### 按兴趣看分镜

| 想试什么 | 关键动作 | 能学到什么 |
|---|---|---|
| [单摆重力计](specs/experiments/pendulum.md) | 拉长摆绳，选取两次过门 | 测量怎么定义，小角近似何时失效 |
| [三种干涉](specs/experiments/interference.md) | 消掉节点、亮纹或条纹对比度 | 位移、强度与概率的区别 |
| [磁体穿线圈](specs/experiments/induction.md) | 用手推磁体，触摸磁通曲线的切线 | 变化率如何决定电动势 |
| [双光子干涉](specs/experiments/hom.md) | 对齐波包，转动偏振环，诊断未知失配 | 不可区分性如何影响联合探测 |
| [光钟与同时性](specs/experiments/relativity.md) | 把时间轴提起来，移动接收相机 | 发生顺序和接收顺序有什么差别 |
| [双星反演](specs/experiments/binary.md) | 从谱线拉出两套不同轨道 | 为什么观测相同，质量却可相差八倍 |

### 首版与后续范围

1. **第一版的大小。** 先做 [M01 单摆](specs/milestones/M01.md)，先验证 Quest 3 上单手可操作、测量可信、回放可查。用干涉三站承担后续展示。
2. **空间表现。** [15 类可视化](specs/modules/visualization.md)覆盖从场切片、相位叠加到时空图。每一层都对应一个可测的问题。
3. **AI 介入程度。** [AI 实验伙伴](specs/modules/ai.md)默认按需唤起，能引用、标记、建议、设计对照。应用改动需预览并确认，离线也能完成实验。

继续查阅 [技术架构](specs/architecture.md)、[协作规则](AGENTS.md)、[任务依赖](specs/planning/tasks.toml) 或 [物理验收](specs/acceptance/science.md)。动图为原创教学示意，若客户端只显示静态帧，可在[分镜页](specs/experiments/README.md)查看读图说明。
