> **已暂停。** 当前安装的是 `73cb91f`。[阶段交付与逐题未结项](pause.md)记录最新状态。下文保留上次完整重算的 `9689866` 结果。

# 质量续轮 q04 · 检查点 8

基线 `a35ddd845ff4c8615900cd6c2f2755c7cb4f0836`，本表核验代码 `968986684bf56be7720b0d00eea78e5634c92e52`。CS64 首次观测 2026-12-31 05:51:38 +08:00，更新 2026-12-31T08:07:37+08:00。单根四席，未获得服务档位、费用和令牌计量。

已装 9689866 的 96 题 2582 张原图已审，58 题通过、38 退回。隔离驱动 5ef3ac7 的 96 项真机功能通过。13 窗应用层合格，系统帧复用与完整 CPU 计数缺测。补验桌面窗后扩展能力 15 项。第五轮单列。

[状态与未通过编号](status.json) · [各次检查点](events.jsonl) · [首版对照](review/baseline.md) · [旧版故障](review/legacy.md) · [首次预审](review/pre-fc8d054.md)

各列按同一提交的有效证据重算。实现仅指正式输入接通。未审、退回、缺证、未授权和待人审全部留在分母。

| 项目 | 通过或覆盖 |
|---|---:|
| 主机路径 | 96/96 |
| 六列交集 | 55/96 |
| 有效独审 | 96/96 |
| 独审通过 | 58/96 |
| 完整实验 | 0/96 |
| 隔离包功能 | 96/96 |
| 全部任务 | 15/147 |
| 扩展 | 15/36 |
| 原编号 | 11/79 |
| 里程碑 | 0/15 |
| 空间表达 | 0/15 |

| 领域 | 主机 | 六列 | 已审 | 审过 | 完整 | 真机 |
|---|---:|---:|---:|---:|---:|---:|
| MEC | 8/8 | 8/8 | 8/8 | 8/8 | 0/8 | 8/8 |
| WAV | 8/8 | 3/8 | 8/8 | 6/8 | 0/8 | 8/8 |
| OPT | 8/8 | 2/8 | 8/8 | 2/8 | 0/8 | 8/8 |
| EM | 8/8 | 7/8 | 8/8 | 1/8 | 0/8 | 8/8 |
| THM | 8/8 | 6/8 | 8/8 | 6/8 | 0/8 | 8/8 |
| FLU | 8/8 | 3/8 | 8/8 | 5/8 | 0/8 | 8/8 |
| QM | 8/8 | 6/8 | 8/8 | 8/8 | 0/8 | 8/8 |
| QO | 8/8 | 4/8 | 8/8 | 4/8 | 0/8 | 8/8 |
| REL | 8/8 | 3/8 | 8/8 | 6/8 | 0/8 | 8/8 |
| MAT | 8/8 | 3/8 | 8/8 | 2/8 | 0/8 | 8/8 |
| HEP | 8/8 | 6/8 | 8/8 | 5/8 | 0/8 | 8/8 |
| AST | 8/8 | 4/8 | 8/8 | 5/8 | 0/8 | 8/8 |

逐题原图均在本机 `dist/quality/q04/968986684bf56be7720b0d00eea78e5634c92e52/实验编号/`。index.json 给出每张 PNG 的 SHA-256，manifest.json 记录视角、动作、样本和时刻。图像为主机模拟双眼。

| ID | 原图数 | 索引摘要前 12 位 | 独审席位 | 结论与原文 | 低于首版的维度 |
|---|---:|---|---|---|---|
| MEC-01 | 22 | eacac636d992 | /root/review02 | [通过](review/9689866-MEC-01.md) | 见原文 |
| MEC-02 | 26 | 061e380f4684 | /root/review02 | [通过](review/9689866-MEC-02.md) | 见原文 |
| MEC-03 | 32 | 4535ce3f89ae | /root/review02 | [通过](review/9689866-MEC-03.md) | 见原文 |
| MEC-04 | 26 | 415b521dd123 | /root/review02 | [通过](review/9689866-MEC-04.md) | 见原文 |
| MEC-05 | 25 | f754b84ffd48 | /root/review02 | [通过](review/9689866-MEC-05.md) | 见原文 |
| MEC-06 | 26 | 31873bc6327f | /root/review02 | [通过](review/9689866-MEC-06.md) | 见原文 |
| MEC-07 | 27 | 5f04c7c9ad0f | /root/review02 | [通过](review/9689866-MEC-07.md) | 见原文 |
| MEC-08 | 30 | 170e1e280d6c | /root/review02 | [通过](review/9689866-MEC-08.md) | 见原文 |
| WAV-01 | 34 | 24566def398d | /root/review03 | [通过](review/9689866-WAV-01.md) | 见原文 |
| WAV-02 | 29 | 4b2cdbb0b30a | /root/review03 | [通过](review/9689866-WAV-02.md) | 见原文 |
| WAV-03 | 31 | f553446bbd4b | /root/review03 | [通过](review/9689866-WAV-03.md) | 见原文 |
| WAV-04 | 25 | 677bad58dace | /root/review03 | [通过](review/9689866-WAV-04.md) | 见原文 |
| WAV-05 | 32 | 73229ef61463 | /root/review03 | [通过](review/9689866-WAV-05.md) | 见原文 |
| WAV-06 | 27 | b20ad5064bbd | /root/review03 | [通过](review/9689866-WAV-06.md) | 见原文 |
| WAV-07 | 29 | 5b0a3f08f6b5 | /root/review03 | [退回](review/9689866-WAV-07.md) | 直接操作 |
| WAV-08 | 29 | 340016d21142 | /root/review03 | [退回](review/9689866-WAV-08.md) | 直接操作 |
| OPT-01 | 31 | 2617468c4b31 | /root/review03 | [退回](review/9689866-OPT-01.md) | 测量与反例 |
| OPT-02 | 23 | f930c8e890a9 | /root/review03 | [通过](review/9689866-OPT-02.md) | 见原文 |
| OPT-03 | 30 | 4deb4d19562a | /root/review03 | [退回](review/9689866-OPT-03.md) | 直接操作 |
| OPT-04 | 28 | c0f8bdc14e92 | /root/review03 | [退回](review/9689866-OPT-04.md) | 测量与反例 |
| OPT-05 | 32 | 45c4f8b8a40f | /root/review03 | [退回](review/9689866-OPT-05.md) | 对照与复演 |
| OPT-06 | 26 | 450d47798dd4 | /root/review03 | [通过](review/9689866-OPT-06.md) | 见原文 |
| OPT-07 | 24 | 662780f7944a | /root/review03 | [退回](review/9689866-OPT-07.md) | 直接操作 |
| OPT-08 | 23 | 2dc3be28f6a6 | /root/review03 | [退回](review/9689866-OPT-08.md) | 直接操作、物理过程、清晰度与可达性 |
| EM-01 | 33 | 0401f15aeaa2 | /root/review04 | [退回](review/9689866-EM-01.md) | 清晰度与可达性 |
| EM-02 | 25 | c0d449ddd885 | /root/review04 | [退回](review/9689866-EM-02.md) | 直接操作 |
| EM-03 | 24 | 9df9a8ea7437 | /root/review04 | [退回](review/9689866-EM-03.md) | 直接操作、清晰度与可达性 |
| EM-04 | 24 | 5c03904e55e0 | /root/review04 | [退回](review/9689866-EM-04.md) | 清晰度与可达性 |
| EM-05 | 23 | 6207e139b33f | /root/review04 | [退回](review/9689866-EM-05.md) | 直接操作 |
| EM-06 | 29 | 6cd0f8d8d727 | /root/review04 | [退回](review/9689866-EM-06.md) | 直接操作 |
| EM-07 | 24 | a1a479b1bfc3 | /root/review04 | [退回](review/9689866-EM-07.md) | 直接操作 |
| EM-08 | 27 | 8621f03b291e | /root/review04 | [通过](review/9689866-EM-08.md) | 见原文 |
| THM-01 | 25 | 1dd5ec43b606 | /root/review03 | [退回](review/9689866-THM-01.md) | 清晰度与可达性 |
| THM-02 | 28 | bb832be8c464 | /root/review03 | [通过](review/9689866-THM-02.md) | 见原文 |
| THM-03 | 35 | f70377e2ecd3 | /root/review03 | [退回](review/9689866-THM-03.md) | 直接操作 |
| THM-04 | 31 | 1e3f9e332a26 | /root/review03 | [通过](review/9689866-THM-04.md) | 见原文 |
| THM-05 | 25 | 5c1bc3a47a2d | /root/review03 | [通过](review/9689866-THM-05.md) | 见原文 |
| THM-06 | 25 | c108b77f544a | /root/review03 | [通过](review/9689866-THM-06.md) | 见原文 |
| THM-07 | 26 | e04b05b7caea | /root/review03 | [通过](review/9689866-THM-07.md) | 见原文 |
| THM-08 | 29 | 7a0ee764c02f | /root/review03 | [通过](review/9689866-THM-08.md) | 见原文 |
| FLU-01 | 26 | 37360c56526f | /root/review03 | [通过](review/9689866-FLU-01.md) | 见原文 |
| FLU-02 | 24 | 9c8a52a65b4f | /root/review03 | [通过](review/9689866-FLU-02.md) | 见原文 |
| FLU-03 | 28 | 3c6594808698 | /root/review03 | [退回](review/9689866-FLU-03.md) | 直接操作 |
| FLU-04 | 23 | d7b3629cfcbb | /root/review03 | [退回](review/9689866-FLU-04.md) | 清晰度与可达性 |
| FLU-05 | 24 | 0de8a1757442 | /root/review03 | [通过](review/9689866-FLU-05.md) | 见原文 |
| FLU-06 | 29 | cd0250998ac2 | /root/review03 | [通过](review/9689866-FLU-06.md) | 见原文 |
| FLU-07 | 27 | 8195e091ea7d | /root/review03 | [通过](review/9689866-FLU-07.md) | 见原文 |
| FLU-08 | 32 | 18ff0b106ea0 | /root/review03 | [退回](review/9689866-FLU-08.md) | 对照与复演 |
| QM-01 | 29 | 0f4eea806be0 | /root/review02 | [通过](review/9689866-QM-01.md) | 见原文 |
| QM-02 | 22 | f45d66afa82f | /root/review02 | [通过](review/9689866-QM-02.md) | 见原文 |
| QM-03 | 29 | c8d57b1d2c46 | /root/review02 | [通过](review/9689866-QM-03.md) | 见原文 |
| QM-04 | 27 | 14a1b4437315 | /root/review02 | [通过](review/9689866-QM-04.md) | 见原文 |
| QM-05 | 26 | 4fd0851cdc91 | /root/review02 | [通过](review/9689866-QM-05.md) | 见原文 |
| QM-06 | 30 | 365e0fb85863 | /root/review02 | [通过](review/9689866-QM-06.md) | 见原文 |
| QM-07 | 24 | 5e22e9ff4457 | /root/review02 | [通过](review/9689866-QM-07.md) | 见原文 |
| QM-08 | 23 | 5dfc125954b6 | /root/review02 | [通过](review/9689866-QM-08.md) | 见原文 |
| QO-01 | 25 | 1a862cceba0b | /root/review04 | [退回](review/9689866-QO-01.md) | 直接操作、测量与反例、对照与复演、清晰度与可达性 |
| QO-02 | 27 | 02a33fd1ac2d | /root/review04 | [通过](review/9689866-QO-02.md) | 见原文 |
| QO-03 | 26 | 166935605001 | /root/review04 | [退回](review/9689866-QO-03.md) | 直接操作 |
| QO-04 | 25 | b025d98b8622 | /root/review04 | [退回](review/9689866-QO-04.md) | 直接操作 |
| QO-05 | 32 | 0de67223c937 | /root/review04 | [退回](review/9689866-QO-05.md) | 清晰度与可达性 |
| QO-06 | 24 | d1cdfe41b335 | /root/review04 | [通过](review/9689866-QO-06.md) | 见原文 |
| QO-07 | 24 | 3a83b3c092b6 | /root/review04 | [通过](review/9689866-QO-07.md) | 见原文 |
| QO-08 | 28 | 0e1813e30012 | /root/review04 | [通过](review/9689866-QO-08.md) | 见原文 |
| REL-01 | 32 | f51d8714880e | /root/review04 | [退回](review/9689866-REL-01.md) | 直接操作、物理过程、清晰度与可达性 |
| REL-02 | 23 | 6e32d5d2c2bb | /root/review04 | [通过](review/9689866-REL-02.md) | 见原文 |
| REL-03 | 24 | b9fc329e3f9b | /root/review04 | [通过](review/9689866-REL-03.md) | 见原文 |
| REL-04 | 26 | 58eaf090ec4e | /root/review04 | [通过](review/9689866-REL-04.md) | 见原文 |
| REL-05 | 25 | a27385725855 | /root/review04 | [通过](review/9689866-REL-05.md) | 见原文 |
| REL-06 | 24 | 946be833a9e3 | /root/review04 | [退回](review/9689866-REL-06.md) | 装置与空间、清晰度与可达性 |
| REL-07 | 28 | 180c4058d15d | /root/review04 | [通过](review/9689866-REL-07.md) | 见原文 |
| REL-08 | 25 | af581af724d6 | /root/review04 | [通过](review/9689866-REL-08.md) | 见原文 |
| MAT-01 | 27 | c08e29c39fbf | /root/review04 | [退回](review/9689866-MAT-01.md) | 清晰度与可达性 |
| MAT-02 | 28 | 3a07a6916f29 | /root/review04 | [通过](review/9689866-MAT-02.md) | 见原文 |
| MAT-03 | 25 | bc8b9b44b9d3 | /root/review04 | [退回](review/9689866-MAT-03.md) | 直接操作、清晰度与可达性 |
| MAT-04 | 30 | 3fbc836e885f | /root/review04 | [通过](review/9689866-MAT-04.md) | 见原文 |
| MAT-05 | 29 | 48f22c02264d | /root/review04 | [退回](review/9689866-MAT-05.md) | 清晰度与可达性 |
| MAT-06 | 31 | 98334131b967 | /root/review04 | [退回](review/9689866-MAT-06.md) | 清晰度与可达性 |
| MAT-07 | 27 | 347a012a2981 | /root/review04 | [退回](review/9689866-MAT-07.md) | 直接操作、清晰度与可达性 |
| MAT-08 | 28 | ab0645de1b45 | /root/review04 | [退回](review/9689866-MAT-08.md) | 清晰度与可达性 |
| HEP-01 | 27 | a8a38be02aab | /root/review02 | [通过](review/9689866-HEP-01.md) | 见原文 |
| HEP-02 | 25 | 93290386cba9 | /root/review02 | [通过](review/9689866-HEP-02.md) | 见原文 |
| HEP-03 | 24 | ee8971a8d463 | /root/review02 | [通过](review/9689866-HEP-03.md) | 见原文 |
| HEP-04 | 27 | 3dae9b4873b7 | /root/review02 | [退回](review/9689866-HEP-04.md) | 清晰度与可达性 |
| HEP-05 | 27 | fb5202bdb356 | /root/review02 | [退回](review/9689866-HEP-05.md) | 清晰度与可达性 |
| HEP-06 | 27 | b92d06fbf8cf | /root/review02 | [通过](review/9689866-HEP-06.md) | 见原文 |
| HEP-07 | 24 | e45823be70b5 | /root/review02 | [退回](review/9689866-HEP-07.md) | 清晰度与可达性 |
| HEP-08 | 26 | 630704d7ba49 | /root/review02 | [通过](review/9689866-HEP-08.md) | 见原文 |
| AST-01 | 29 | 5705257feb69 | /root/review02 | [退回](review/9689866-AST-01.md) | 直接操作、物理过程、对照与复演、清晰度与可达性 |
| AST-02 | 26 | 48fb8d513c02 | /root/review02 | [通过](review/9689866-AST-02.md) | 见原文 |
| AST-03 | 25 | 36bea6899428 | /root/review02 | [通过](review/9689866-AST-03.md) | 见原文 |
| AST-04 | 27 | 9f59b8dc13f4 | /root/review02 | [退回](review/9689866-AST-04.md) | 清晰度与可达性 |
| AST-05 | 28 | 87aad3bcddfb | /root/review02 | [通过](review/9689866-AST-05.md) | 见原文 |
| AST-06 | 24 | eb0342ced824 | /root/review02 | [通过](review/9689866-AST-06.md) | 见原文 |
| AST-07 | 24 | 2bec915806ff | /root/review02 | [退回](review/9689866-AST-07.md) | 直接操作 |
| AST-08 | 26 | bef8663e2444 | /root/review02 | [通过](review/9689866-AST-08.md) | 见原文 |

## 保留的对照和未测项

最初预审两题均退回。99e7e24 的[单摆](review/99e7e24-MEC-01.md)与[斜坡](review/99e7e24-MEC-03.md)复审均退回。各提交的独立原文保留在 review/，不可跨版累计。真实后端、多设备、控制器手感、舒适度、双眼融合和教师评价须独立留证。
