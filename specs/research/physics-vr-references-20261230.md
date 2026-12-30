# Physics ｜ VR 物理实验室参考项目

调研日期 2026-12-30　·　对照 [dsoyet/physics · SPEC 0.1](https://github.com/dsoyet/physics/blob/f8e0be165dabb5b81129082b48b9e71b930f1898/SPEC.md)

本笔记包含 16 个同类项目或研究实例，另附 3 个工程参考。证据来自项目源码、原作者论文和产品文档。未在本地构建或在头显安装。厂商的支持声明、论文原型、公开代码和实际可玩的版本分别标明。公开仓库不自动意味着所有素材都能再分发。以下建议不改变现有里程碑。

## 先看哪里

| 评审问题 | 最短入口 | 要亲眼确认的细节 |
|---|---|---|
| 平台怎样承载不同实验 | [Maroon](https://maroon.tugraz.at/) | 同一实验如何拆分变量、装置、视图和教学任务 |
| Quest 3 上先试什么 | [Spatial Projectiles Lab](https://thinking-experiment-sims.github.io/projectile-motion-webxr/) | 在最高点慢放时，能否只看速度箭头就意识到水平分量仍在 |
| 单摆曲线摆在哪里 | [Physualize](https://www.physualize.app/) | 视线在摆球、轨迹与图表间切换时是否丢失标记 |
| “这里”怎么传给模型 | [OpenPhysicsAI XR](https://github.com/molanocortes/OpenPhysicsAI/blob/main/docs/xr.md) | 阅读指向点、时间、单位和反向标记的协议 |
| 怎样调光路 | [femtoPro](https://www.uni-wuerzburg.de/en/femtopro/features/) | 比较直接拖动、螺钉微调和仪器扫描分别适合什么动作 |
| 量子态怎样展示 | [Bloch Stereo](https://todo-group.github.io/bloch-stereo/) | 旋转模型时，电路、纯度和关联面板如何保持可读 |

## 一、整套实验室和单摆 · M01

### 01　Maroon ｜ 格拉茨工业大学

[项目官网](https://maroon.tugraz.at/) · [Unity 仓库](https://github.com/GameLabGraz/Maroon) · [Steam 发布页](https://store.steampowered.com/app/1608360/Maroon/)

覆盖单摆、点波、惠更斯原理、线圈、电磁感应、光学等。Steam 页面标注 6 个 VR 实验、SteamVR 和 2×2 m 空间。核查 develop 分支的 c425fa7，单摆目录只有 PC 场景，惠更斯、法拉第和下落线圈有独立 VR 场景。不要由完整实验目录推断每项都有 VR 版本。校方称开源，但该快照根目录未见统一 LICENSE，复用前需逐项确认许可。

| 已读源码 | 可借鉴的设计 | 对 physics 的调整建议 |
|---|---|---|
| [Pendulum.cs 第 105–134 行](https://github.com/GameLabGraz/Maroon/blob/c425fa7814bb3d8784df6b447cabf9f9ec0cf9ca/unity/Assets/Maroon/scenes/experiments/Pendulum/Scripts/Pendulum.cs#L105-L134) | 在固定更新中识别停止及过零事件 | 用求解器有符号摆角，记录方向并插值求时间，避免用显示姿态当测量源 |
| [InterferencePlate.cs](https://github.com/GameLabGraz/Maroon/blob/c425fa7814bb3d8784df6b447cabf9f9ec0cf9ca/unity/Assets/Maroon/scenes/experiments/HuygensPrinciple/scripts/InterferencePlate.cs) | 缝宽、缝数、波长和位置驱动材质 | 同一参数快照同时驱动 WGSL 和独立数值验收 |
| [IntensityDistributionCheck.cs](https://github.com/GameLabGraz/Maroon/blob/c425fa7814bb3d8784df6b447cabf9f9ec0cf9ca/unity/Assets/Resources/Quests/QuestChecks/HuygensPrinciple/IntensityDistributionCheck.cs) | 把装置调整任务与容差提取为单独检查 | 区分“调到了规定设置”和“从读数验证了物理规律”，后者要独立复算 |
| [VR_MagnetMovement.cs](https://github.com/GameLabGraz/Maroon/blob/c425fa7814bb3d8784df6b447cabf9f9ec0cf9ca/unity/Assets/Maroon/scenes/experiments/FaradaysLaw/Scripts/VR/VR_MagnetMovement.cs) | 触觉反馈随外力改变 | M04a 的开路模型忽略负载反作用，不把振动伪装成实际阻力；可以用来提示操作到位 |

### 02　Physualize ｜ 真实测量与混合现实

[产品页、演示与支持表](https://www.physualize.app/)。厂商列出 Quest 3 实测。跟踪真实的手、手柄或带追踪器的物体，原位叠加轨迹、矢量、图表。基础功能有一张实时图，多图和数据导出需授权。它展示了真实运动采集的价值。可在后续将外部测量作为新的数据来源，与虚拟仪器读数叠加，分别保留时间基准、采样率与不确定度。M01 不需要增加真实追踪依赖。

### 03　Spatial Projectiles Lab ｜ 快速体验 WebXR

[浏览器演示](https://thinking-experiment-sims.github.io/projectile-motion-webxr/) · [源码](https://github.com/Thinking-Experiment-Sims/projectile-motion-webxr/blob/main/sim.js)。页面列出 Quest 3 浏览器的沉浸和透视入口。代码区分 VR 与 AR 会话，绑定手柄。试一次慢放，记录学生能不能指出最高点哪个速度分量归零。这个例子适合检验空间面板的可读性和控制器命中，不用先搭建整间虚拟教室。

### 04　希腊开放大学的虚拟单摆课

[2023 年原始论文，见方法部分](https://www.mdpi.com/2227-7102/13/11/1083)。Unity 场景有十只不同长度的摆和秒表，随后进行统计分析。可借鉴人工秒表与自动计时门的对照，展示人为触发误差。该论文不足以证明已有 Quest 3 独立应用可下载。

### 05　PhET ｜ 物理模型与课堂交互

[单摆模型文档](https://github.com/phetsims/pendulum-lab/blob/main/doc/model.md) · [波干涉模型文档](https://github.com/phetsims/wave-interference/blob/main/doc/model.md)。适合对照变量、仪表与重置行为。单摆可对选中的摆单独计时；波干涉在双点源模式下让两源同相。Physics 可以进一步开放相位环，要求看完整时间窗后才能判定节点。这里引用公开模型说明，未把模型说明当成完整 VR 源码。

### 06　Sci-Sim ｜ 有教学价值的反例

[项目](https://github.com/NemesisWaVe/Sci-Sim) · [运动与周期代码](https://github.com/NemesisWaVe/Sci-Sim/blob/0968d645106d81e8785d2b50f1e68797eebba9a7/components/lab/pendulum-3d.tsx#L46-L82) · [助教上下文](https://github.com/NemesisWaVe/Sci-Sim/blob/0968d645106d81e8785d2b50f1e68797eebba9a7/components/lab/physics-lab.tsx#L77-L91)。WebGL 实现，项目将 WebXR 列在后续计划。代码用含正弦和阻尼的运动方程推进角度，却把小角公式的周期送入仪表与对话上下文。这个字段在大角度下不能代表从动画中测出的周期。

按 [MEC-01 基准](https://github.com/dsoyet/physics/blob/f8e0be165dabb5b81129082b48b9e71b930f1898/specs/experiments/pendulum.md) 取 L=1 m、g=9.81 m/s²、无阻尼，小角公式给出 2.0061 s，60° 非线性参考为 2.1529 s。两者差约 0.147 s。这里是理论对照，未运行 Sci-Sim。首版应保留 11 个同向过零时间戳，另列小角预测；AI 需要引用样本时不能用预测补位。

## 二、AI 与实验数据 · M03

### 07　OpenPhysicsAI ｜ 最值得直接阅读的接口

[仓库](https://github.com/molanocortes/OpenPhysicsAI) · [XR 设计](https://github.com/molanocortes/OpenPhysicsAI/blob/06dc624570e6296c9b44b374345b3a4133141e01/docs/xr.md#L122-L142) · [验证范围](https://github.com/molanocortes/OpenPhysicsAI/blob/06dc624570e6296c9b44b374345b3a4133141e01/docs/xr.md#L384-L398)。原生 Mac 应用提供 WebXR 展示链路，配套命令行和 MCP。作者记录了浏览器与替代 WebXR 运行时测试，明确未完成 Quest 内部或端到端语音实测。

- [probe.js](https://github.com/molanocortes/OpenPhysicsAI/blob/06dc624570e6296c9b44b374345b3a4133141e01/tools/xr/web/probe.js) 在网格、粒子或体数据上取数，命中点转换回原始坐标。读数来自样本而非渲染颜色。
- 最近四秒内的指向可随提问送出，携带对象、位置、值、单位、帧与固定点。允许 AI 标出答案对应的位置。对 physics 建议把“最近指向”当作候选，显式选中优先，并冻结运行号、样本号和选择版本。
- [xrlink.c](https://github.com/molanocortes/OpenPhysicsAI/blob/06dc624570e6296c9b44b374345b3a4133141e01/src/core/xrlink.c#L61-L80) 约束可用命令。建议沿用现有 ACT 协议，视图批注与修改物理配置分开，后者仍需预览并创建新分支。默认不传截图和原始头手轨迹。

### 08　普渡大学 ｜ VR 电磁学助教研究

[Xinyang Li，2026 年学位论文](https://doi.org/10.25394/PGS.32065890)。LLM 获得讲授内容、近期带电粒子操作和当前仿真状态。60 人分为讲授、讲授加仿真、讲授加仿真加 AI 解释三组。作者报告 AI 组的知识迁移增益高于另外两组，概念学习增益显著高于纯讲授组。结论限于这项研究。M03 可让学生先在同长摆中识别过门方向，再换一套重力与初角，撤去提示，检查能否独立测出周期。

### 09　iXRLabs + 7thi ｜ 商业产品

[理科实验室](https://www.ixrlabs.com/sciences.html) · [助教产品页](https://www.ixrlabs.com/7thi.html)。厂商描述了基于模块、器材和场景的课程问答。可以观察提示介入时机和教师如何控制讲解深度。公开材料未证明它能把结论定位到单次读数、重放那段操作并执行带版本校验的实验分支。

## 三、光学、量子、相对论与内容创作 · M02、M04、M05

### 10　femtoPro ｜ 现成 Quest 3 光学台

[维尔茨堡大学功能表](https://www.uni-wuerzburg.de/en/femtopro/features/) · [许可和下载](https://www.uni-wuerzburg.de/en/femtopro/download/)。官方列出 Quest 3 深度测试，填写表单申请一份免费使用许可。需要 Windows 和 USB 安装，随后可独立运行。可调反射镜、分束器、微调螺钉、延迟台和探测器，可导出数据。作者明确列出标量场、无偏振和无衍射等限制。最适合借鉴光路安装和仪器读数，双缝波动和 HOM 联合概率应按各自模型验证。

### 11　Quantum Flytrap ｜ 虚拟量子光桌

[项目说明](https://quantumflytrap.com/) · [在线光桌](https://lab.quantumflytrap.com/) · [态可视化组件](https://github.com/Quantum-Flytrap/bra-ket-vue)。浏览器里拖放光源、分束器和探测器，可处理最多四个纠缠光子。建议先在二维光桌观察输出端概率，再设计沿光路展开相量、切换测量基、固定端口计数的 VR 操作。组件有独立仓库，不据此推断整个网站可自由移植。

### 12　AriadneVR ｜ 把计算发现的量子实验变成可操作的图

[MIT 许可仓库](https://github.com/artificial-scientist-lab/AriadneVR) · [WebVR 入口](https://artificial-scientist-lab.github.io/AriadneVR/)。用 A-Frame 分析 PyTheus 的量子光学图，能查看不同完美匹配。文档明确针对 Quest 2。它给了 AI 的另一种角色，先让算法生成候选实验，再由用户检查哪些组合产生目标态。作为高级候选，需额外定义从图到器材的映射及其局限。

### 13　Bloch Stereo ｜ 把抽象态空间讲清楚

[MIT 许可仓库](https://github.com/todo-group/bloch-stereo) · [浏览器入口](https://todo-group.github.io/bloch-stereo/)。项目报告用 Quest 3S 测过，Quest 3 列为预期兼容。支持一至三个 Bloch 球、纯度、关联矩阵、电路单步和动画。信息面板与球的旋转分离。建议对照 Bell 态和两个独立完全混合的量子比特，局部球心相同而关联不同。由此引出为什么仅凭局部态无法重建整个系统。该对照为课程建议，不假定原应用有现成的两组预设。

### 14　九章量子 ｜ 国内高校量子光学内容

[厂商实验目录](https://www.jiuzhangqt.com/en/products/quantum-education/simulation)。列出光路搭建、纠缠态制备、贝尔不等式、单光子干涉、双光子干涉、量子隐形传态和量子门等八项。可作为课程先后次序的参考。公开页面不足以确认 Quest 3 独立运行、源码可得性，或双光子实验与本项目 HOM 扫描模型完全一致。

### 15　矩道物理 VR/3D 实验室 ｜ 中文器材与教学编排

[产品和操作录像](https://www.judaoedu.com/wlvr/)。器材拆解、原理动画、电路实物与电路图互转是最值得看的部分。可迁移为同一实验的装置视图与原理视图，共享元件 ID、参数与测量状态。不能从 VR/3D 名称推定支持 Quest 3。

### 16　Virtual Relativity ｜ 相对论的呈现边界

[Unity 项目](https://github.com/albertoboffi/virtual-relativity)。项目列出尺缩、钟慢和多普勒效应，同时性仍在计划中。M04c 建议把发射事件、接收事件和参考系中定义的同时面独立显示，让用户分别移动相机与改变参考系。不要把光传播造成的先后误当作洛伦兹变换的结果。

## 四、Rust 与 OpenXR 工程补充

| 仓库 | 值得查阅的内容 | 限制 |
|---|---|---|
| [Hotham](https://github.com/leetvr/hotham) | Rust、OpenXR、Vulkan、独立式头显项目结构及模拟器 | 不能据此证明 wgpu 与当前 Quest 3 版本的互操作已经解决 |
| [indite](https://github.com/celphase/indite) | OpenXR 与 wgpu 的图形接口封装 | 作者警告仍处很早期且存在潜在内存安全问题，适合做实现对照 |
| [wgpu-openxr-example](https://github.com/philpax/wgpu-openxr-example) | Vulkan 路径、不同目标颜色格式与原生资源接入 | 作者明确自 2022 年 11 月未更新，勿按旧 API 直接开工 |

若已有自用 Quest 3 原生程序，先验证既有会话管理、手柄、交换链和设备验收脚本可否复用。优先把开发精力放在可测量的实验对象和对照记录。上述项目没有提供已经验证且满足本项目全部要求的整套底座。

## 五、建议保留的四个最小验收问题

1. **测量是否独立。** 隐藏预测层后，是否仍能从 11 个同向过门时戳复算十周期平均？60° 的结果能否与小角预测拉开差距？
2. **显示与证据是否一致。** 调整颜色曝光、缩放、相机或慢放倍率后，同一时刻、同一探针能否读到同一个物理值？
3. **AI 能否指回现场。** 指着某个过门点提问后立刻切换实验，迟到的回答能否准确标记原样本，且不会修改新实验？
4. **学生是否真正会做。** 撤去 AI 和答案提示，在另一组条件下能否独立复验并指出所用近似？

建议依次落在 [M01](https://github.com/dsoyet/physics/blob/main/specs/milestones/M01.md)、[M02](https://github.com/dsoyet/physics/blob/main/specs/milestones/M02.md)、[M03](https://github.com/dsoyet/physics/blob/main/specs/milestones/M03.md) 与 [M05](https://github.com/dsoyet/physics/blob/main/specs/milestones/M05.md) 的评审中。所有提案均可单独采用，无需为调研结果增加新的前置开发阶段。
