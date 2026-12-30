# 从参考项目找到对应需求

[总规范](../../SPEC.md) · [调研原文](physics-vr-references-20261230.md) · [首版任务](../milestones/M01.md) · [Look / XR 代码入口](../contracts/look-xr.md)

原始报告按 0.1 保存。以下保留 0.2 的来源映射，0.3 的采用范围见[全部能力](../planning/capabilities.md)。表内链接跳到实际要求，代码链接放在使用它的段落。可查到源码的项目优先固定到所读提交。只有课程、厂商演示或论文的地方按这种证据标注，不推测源码地址、授权范围或硬件兼容性。

## 实验和研究

| 报告条目 | 借鉴与限制 | 需求位置 |
|---|---|---|
| 01 Maroon | 过零事件、参数驱动干涉图、按目标设置检查，区分物理读数和触觉提示 | [MEC-01](../experiments/pendulum.md#计时门与读数的设计依据) · [干涉](../experiments/interference.md#两类容易混淆的验证) · [EM-01](../experiments/induction.md#手部反馈的边界) |
| 02 Physualize | 在运动发生处显示轨迹和图表。实物追踪对应 EXT-04 | [VIS-01](../modules/visualization.md) · [MEC-01](../experiments/pendulum.md) |
| 03 Spatial Projectiles Lab | 慢放、顶点分量和射线交互；用水平抛射检查读数 | [MEC-02](../domains/mechanics.md#mec-02-水平抛出的球何时落地) |
| 04 希腊开放大学 | 多摆长独立计时，人工秒表对应 EXT-29 | [单摆复验](../experiments/pendulum.md#计时门与读数的设计依据) |
| 05 PhET | 单摆独立计时与双源激励。参照旧版公开代码和模型说明，见[维护状态](https://github.com/phetsims/pendulum-lab/blob/6736a0649688c4f76a49a3daf38c409c9e7f0ab3/README.md) | [计时门](../experiments/pendulum.md) · [波面](../experiments/interference.md) |
| 06 Sci-Sim | 将小角预测与时戳测量分开，防止助教把公式当观测 | [MEC-01](../experiments/pendulum.md) · [ACT-01](../contracts/ai-actions.md) · [AIT-01](../acceptance/ai.md) |
| 07 OpenPhysicsAI | 原数据探针、指向时刻、空间回标和动作白名单；不以模拟 WebXR 代替头显实测 | [AI-01](../modules/ai.md) · [ACT-02](../contracts/ai-actions.md) · [AST-01](../experiments/binary.md#从光谱选点回到轨道) |
| 08 普渡大学 | 先提示，换条件撤提示，再评估迁移；教学成效需人审 | [TEACH-01](../modules/teaching.md) |
| 09 iXRLabs / 7thi | 随选中器材与课堂目标切换提示深度，禁止提前泄题 | [AI-04](../modules/ai.md) · [AIT-06](../acceptance/ai.md) |
| 10 femtoPro | 光学台粗调、微调和仪器导出；衍射和偏振另建模型 | [OPT-05](../domains/optics.md#opt-05-迈克耳孙干涉仪的位移尺) |
| 11 Quantum Flytrap | 光桌端口和复数图例，切换表达不改历史事件；源码为公开组件 | [QO-03](../domains/quantum-optics.md#qo-03-单光子的两条干涉臂) · [HOM](../experiments/hom.md#端口与模式的空间表达) |
| 12 AriadneVR | 联动显示替代组合，标明模型分解，不声称测到了路径 | [HOM](../experiments/hom.md#端口与模式的空间表达) |
| 13 Bloch Stereo | 独立旋转球体、固定量子线路和关联读数 | [VIS-01](../modules/visualization.md) · [QM-07](../domains/quantum.md#qm-07-串联自旋分析器) · [QO-04](../domains/quantum-optics.md#qo-04-从四组关联重建-chsh-量) |
| 14 九章量子 | 光路搭建、单光子再到联合计数的课程安排 | [QO-01](../domains/quantum-optics.md#qo-01-hongoumandel-双光子干涉) |
| 15 矩道 | 实物视图与原理图互转时保留元件 ID 和学习进度 | [TEACH-02](../modules/teaching.md) |
| 16 Virtual Relativity | 区分动画倍速、车速和接收时刻，双闪灯独立验收 | [REL-01](../experiments/relativity.md#两种改变速度的区别) |

## 底层工程

[架构中的 Rust / OpenXR 对照](../architecture.md)依次列出 Hotham 的左右手绑定、indite 的交换链包装、wgpu-openxr-example 的帧提交源码。首版以 [Look 已锁定的 xr-runtime](../contracts/look-xr.md) 为主路径。这三份源码只供对照，实机和静音策略统一见 [DEV-05 与 DEV-06](../acceptance/quest3.md)。

## 读法

P02 只读单摆和测量相关项。P03 主要读共享运行时及 XR 接口缺口。P04 主要读 VIS-01、双目绘制与图表定位。P05 按调度和设备验收文档操作。P01–P05 属于历史版本。当前按[全量覆盖表](../planning/coverage.md)查每个实验，保留原报告与源码出处。

## 四个评审问题

| 何时复核 | 要做的反例 | 落点 |
|---|---|---|
| [M01](../milestones/M01.md) | 隐藏小角预测，用 60° 的过门原始记录复算 | [SCI-01](../acceptance/science.md) |
| [M02](../milestones/M02.md) | 只改显示和播放速度，探针不能变读数 | [干涉分镜](../experiments/interference.md) |
| [M03](../milestones/M03.md) | 选中过门点，发问后立刻切换运行 | [AIT-04](../acceptance/ai.md) |
| [M05](../milestones/M05.md) | 撤去提示，改一组参数让学生独立复验 | [教学与创作](../modules/teaching.md) |
