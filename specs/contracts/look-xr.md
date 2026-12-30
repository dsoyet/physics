# Look 的 Quest 3 基础设施复用清单

[总规范](../../SPEC.md) · [架构](../architecture.md) · [输入](../modules/xr.md) · [验收与无声采集](../acceptance/quest3.md)

## REUSE-01　先锁定同一条设备路径

按 [Look Android 依赖清单](https://github.com/dsoyet/look/blob/a1bacf4e5a7b38c1b0dd936d530a25afcb924b7d/android/Cargo.toml#L11-L19) 和 [XR 包定义](https://github.com/dsoyet/xr/blob/eb0d57b61a2520b2a01fd1f6486e852eb61a1106/Cargo.toml) 复用。审核快照为 Look `a1bacf4e5a7b38c1b0dd936d530a25afcb924b7d`，共享库 `xr-runtime` 为 `eb0d57b61a2520b2a01fd1f6486e852eb61a1106`。记录构建时实际解析到的提交、锁文件和本地增量。外部仓库按此快照只读，不改其主分支、签名、安装包或缓存。

```toml
[target.'cfg(target_os = "android")'.dependencies]
xr-runtime = { git = "https://github.com/dsoyet/xr", rev = "eb0d57b61a2520b2a01fd1f6486e852eb61a1106" }
```

直接依赖共享库，优先使用其重导出的 `wgpu` 和 `openxr`。若需共享桌面绘制代码，统一到锁定的 wgpu 31.0.1，检查依赖树中实际参与传参的类型一致。Android 封装与物理核心隔离，让无头测试无需加载 XR。用干净检出和已声明工具链即可重建，不依赖同级 Look 工作树、绝对路径、临时修改的 Cargo 缓存或未提交文件。

## REUSE-02　明确所有权

| 可复用层 | 已核实入口 | Physics 的职责 |
|---|---|---|
| Android 入口 | [最小 NativeActivity](https://github.com/dsoyet/xr/blob/eb0d57b61a2520b2a01fd1f6486e852eb61a1106/examples/m0/src/lib.rs) · [Look 初始化](https://github.com/dsoyet/look/blob/a1bacf4e5a7b38c1b0dd936d530a25afcb924b7d/android/lib.rs#L51-L75) | 独立 cdylib 与包名，调用 `xr_runtime::run`；只初始化日志、实验状态和必要资源 |
| 帧循环和同步 | [运行时](https://github.com/dsoyet/xr/blob/eb0d57b61a2520b2a01fd1f6486e852eb61a1106/src/runtime.rs#L262-L381) · [GPU 及颜色目标](https://github.com/dsoyet/xr/blob/eb0d57b61a2520b2a01fd1f6486e852eb61a1106/src/gpu.rs#L168-L236) | 共享库持有实例、会话、设备、队列、交换链、帧等待与提交。应用通过回调录制，不重复创建、提交、释放或等待 GPU 空闲 |
| 双目投影 | [Application / Frame](https://github.com/dsoyet/xr/blob/eb0d57b61a2520b2a01fd1f6486e852eb61a1106/src/lib.rs#L35-L157) · [双眼示例](https://github.com/dsoyet/xr/blob/eb0d57b61a2520b2a01fd1f6486e852eb61a1106/examples/m0/src/triangle.rs#L79-L124) · [Look 矩阵](https://github.com/dsoyet/look/blob/a1bacf4e5a7b38c1b0dd936d530a25afcb924b7d/android/projection.rs#L7-L40) | 首帧取双眼中心定锚，后续用两眼独立位姿和非对称 FOV。每帧只推进一次物理，双眼读同一快照，独立 uniform 或动态偏移，避免第二眼覆盖第一眼 |
| 输入与空间布局 | [Look 控制器](https://github.com/dsoyet/look/blob/a1bacf4e5a7b38c1b0dd936d530a25afcb924b7d/android/controls.rs#L22-L80) · [命中](https://github.com/dsoyet/look/blob/a1bacf4e5a7b38c1b0dd936d530a25afcb924b7d/android/spatial.rs#L42-L77) · [移动与缩放](https://github.com/dsoyet/look/blob/a1bacf4e5a7b38c1b0dd936d530a25afcb924b7d/android/spatial.rs#L118-L180) | 复用射线反变换、阈值迟滞、抓取取消与恢复到中性状态。把浏览器像素目标替换成仪器 ID、米制局部坐标和允许的运动轴 |
| 图表和文字 | [Look 的层选择](https://github.com/dsoyet/look/blob/a1bacf4e5a7b38c1b0dd936d530a25afcb924b7d/android/lib.rs#L144-L204) · [保留式面板](https://github.com/dsoyet/xr/blob/eb0d57b61a2520b2a01fd1f6486e852eb61a1106/src/panels.rs#L96-L162) | 先在投影层绘制有深度的装置。可复用 Quad 承载不频繁变化的说明，图表和装置不能互相错位。面板不足时回退投影内绘制，不要求 Cylinder |
| APK 及测试 | [打包路径](https://github.com/dsoyet/xr/blob/eb0d57b61a2520b2a01fd1f6486e852eb61a1106/Taskfile.yml#L33-L53) · [基本清单](https://github.com/dsoyet/xr/blob/eb0d57b61a2520b2a01fd1f6486e852eb61a1106/AndroidManifest.xml) · [Operator 测试包](https://github.com/dsoyet/xr/blob/eb0d57b61a2520b2a01fd1f6486e852eb61a1106/operator-package.ps1) · [自动化生命周期](https://github.com/dsoyet/look/blob/a1bacf4e5a7b38c1b0dd936d530a25afcb924b7d/android/operator_test.py#L24-L106) | 复用 arm64、loader 来源与校验、对齐、签名验证、测试连接和清理模式。替换包名、产物名、目标选择与截图器，禁止整套照跑 |

默认投影客户保持 `QUAD_EXTENT=None`，运行时自动申请双眼目标。若选 Quad 共存，绘制眼目标前调用 `frame.projection()` 并检查结果。图表不能覆盖需要真实遮挡的球体。读取共享队列可写入本帧数据，禁止在应用另建提交路径或长期持有视图。禁止把 `unsafe with_eye_targets` 的原生视频回调当作通用 wgpu 渲染入口。

## REUSE-03　锁定版本缺口与最小改法

**实施顺序**　先跑通锁定版本，盘点公开 API。已有能力直接用，纯应用行为留在 physics。需运行时能力时，在 physics 仓库维护小型、可重放的差异补丁和自动准备步骤，对固定提交的独立构建副本应用并校验，显式切换到该本地依赖。构建和锁文件以这条路径实际验证，不能假设只加 git rev 就拥有新增 API。保留原默认行为、记录补丁范围，禁止发布整份上游副本或修改上游工作树。无法完成的项按缺口报告，不以删需求代替。

| 实际差距 | 最小增量与证据 |
|---|---|
| [输入实现](https://github.com/dsoyet/xr/blob/eb0d57b61a2520b2a01fd1f6486e852eb61a1106/src/input.rs#L3-L107) 只有右 Touch 的 aim、按键及模拟量。`grip` 是 `squeeze/value`，双手关节是另一套输入 | 在动作集挂接前补左右 Touch 的 aim、grip pose 及有效位，左右 A/B 与 X/Y 归一为逻辑主次键。空闲切手、某一侧无效、失踪恢复和松手分别测。不得用裸手、镜像右手或捏力值代替左手位置 |
| [生命周期](https://github.com/dsoyet/xr/blob/eb0d57b61a2520b2a01fd1f6486e852eb61a1106/src/runtime.rs#L282-L364) 存在空层帧，`render` 可能完全不调用，控制器空值原因不唯一 | 暴露焦点变化、渲染中断及重新定中心事件或等效的锁存标记。失焦取消预览并暂停，恢复首帧清空积时，需主动继续。模拟时钟不追上后台时间 |
| [begin_eye](https://github.com/dsoyet/xr/blob/eb0d57b61a2520b2a01fd1f6486e852eb61a1106/src/lib.rs#L139-L157) 默认颜色通道未接深度附件 | 若需要深度遮挡，以兼容的安全扩展传入应用持有的逐眼深度视图，沿用原编码器与提交链。测试前后遮挡、两眼一致、尺寸或生命周期变化后资源重建。禁用眼图像 CPU 拷贝作为正常渲染路径 |
| [提交尾部](https://github.com/dsoyet/xr/blob/eb0d57b61a2520b2a01fd1f6486e852eb61a1106/src/runtime.rs#L428-L481) 的聚合日志不足以判定帧间隔分位数 | 对成功且有非空层的 `stream.end` 之后打单调时间戳，分别记录空层、失败与恢复。可用无分配环形缓冲，采样结束再导出。合成器复用/漏帧须另取，拿不到列未测 |

## REUSE-04　保留最小依赖面

普通包默认 `com.dsoyet.physics`，测试包 `com.dsoyet.physics.test`。不依赖 Look 应用、Gallery、SMB、视频解码、透视、手势、在线模型、麦克风或后台服务。普通包不带 Operator 层、测试指令入口或网络权限。沿用成熟的构建顺序，不复用上游签名私钥、硬编码设备号、脚本中的默认 ADB 目标或有声截图。对已经验证的共享子系统只做本项目必要集成检查。

**验收报告须列出**　直接依赖了哪些接口、哪些逻辑仅作参考、哪些 API 加了最小补丁、补丁如何一键重建、还有哪些能力或真机项未验证。独立运行时若更新版本，重新核实受影响的接口与能力，保留回退到本页锁定版本的方式。
