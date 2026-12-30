# 质量续轮 q04 · 检查点 6

基线 `a35ddd845ff4c8615900cd6c2f2755c7cb4f0836`，本表核验代码 `877afb75b3732f95952b6252f75a6f8c976cc1ce`。CS64 首次观测 2026-12-31 05:51:38 +08:00，更新 2026-12-31T07:28:55+08:00。单根四席，未获得服务档位、费用和令牌计量。

877afb7 使用头显记录的视场参数，在主机逐题复审 2326 张原图。MEC-01 通过，其余 95 题均发现课程键挡住回看轴末标，保留原图和逐项退回，未部署。23ccf10 的真机和性能成绩不转入本批。

[状态与未通过编号](status.json) · [各次检查点](events.jsonl) · [首版对照](review/baseline.md) · [旧版故障](review/legacy.md) · [首次预审](review/pre-fc8d054.md)

各列按同一提交的有效证据重算。实现仅指正式输入接通。未审、退回、缺证、未授权和待人审全部留在分母。

| 项目 | 通过或覆盖 |
|---|---:|
| 主机路径 | 96/96 |
| 六列交集 | 21/96 |
| 有效独审 | 96/96 |
| 独审通过 | 1/96 |
| 完整实验 | 0/96 |
| 隔离包功能 | 0/96 |
| 全部任务 | 6/147 |
| 扩展 | 6/36 |
| 原编号 | 11/79 |
| 里程碑 | 0/15 |
| 空间表达 | 0/15 |

| 领域 | 主机 | 六列 | 已审 | 审过 | 完整 | 真机 |
|---|---:|---:|---:|---:|---:|---:|
| MEC | 8/8 | 0/8 | 8/8 | 1/8 | 0/8 | 0/8 |
| WAV | 8/8 | 2/8 | 8/8 | 0/8 | 0/8 | 0/8 |
| OPT | 8/8 | 0/8 | 8/8 | 0/8 | 0/8 | 0/8 |
| EM | 8/8 | 6/8 | 8/8 | 0/8 | 0/8 | 0/8 |
| THM | 8/8 | 4/8 | 8/8 | 0/8 | 0/8 | 0/8 |
| FLU | 8/8 | 2/8 | 8/8 | 0/8 | 0/8 | 0/8 |
| QM | 8/8 | 1/8 | 8/8 | 0/8 | 0/8 | 0/8 |
| QO | 8/8 | 2/8 | 8/8 | 0/8 | 0/8 | 0/8 |
| REL | 8/8 | 2/8 | 8/8 | 0/8 | 0/8 | 0/8 |
| MAT | 8/8 | 2/8 | 8/8 | 0/8 | 0/8 | 0/8 |
| HEP | 8/8 | 0/8 | 8/8 | 0/8 | 0/8 | 0/8 |
| AST | 8/8 | 0/8 | 8/8 | 0/8 | 0/8 | 0/8 |

逐题原图均在本机 `dist/quality/q04/877afb75b3732f95952b6252f75a6f8c976cc1ce/实验编号/`。index.json 给出每张 PNG 的 SHA-256，manifest.json 记录视角、动作、样本和时刻。图像为主机模拟双眼。

| ID | 原图数 | 索引摘要前 12 位 | 独审席位 | 结论与原文 | 低于首版的维度 |
|---|---:|---|---|---|---|
| MEC-01 | 22 | b393fe121a91 | /root/review02 | [通过](review/877afb7-MEC-01.md) | 见原文 |
| MEC-02 | 24 | d78e0cf9c82d | /root/review02 | [退回](review/877afb7-MEC-02.md) | 清晰度与可达性 |
| MEC-03 | 29 | 4b7297c04b35 | /root/review02 | [退回](review/877afb7-MEC-03.md) | 清晰度与可达性 |
| MEC-04 | 24 | 603d9dfb12a3 | /root/review02 | [退回](review/877afb7-MEC-04.md) | 清晰度与可达性 |
| MEC-05 | 23 | b674f5455731 | /root/review02 | [退回](review/877afb7-MEC-05.md) | 清晰度与可达性 |
| MEC-06 | 24 | d96130417505 | /root/review02 | [退回](review/877afb7-MEC-06.md) | 清晰度与可达性 |
| MEC-07 | 25 | 604a258ec7ce | /root/review02 | [退回](review/877afb7-MEC-07.md) | 清晰度与可达性 |
| MEC-08 | 26 | 7f46fd596090 | /root/review02 | [退回](review/877afb7-MEC-08.md) | 物理过程、对照与复演、清晰度与可达性 |
| WAV-01 | 31 | a9cfa2b4fddd | /root/review03 | [退回](review/877afb7-WAV-01.md) | 物理过程、清晰度与可达性 |
| WAV-02 | 27 | d494bd2e86cf | /root/review03 | [退回](review/877afb7-WAV-02.md) | 清晰度与可达性 |
| WAV-03 | 29 | 1ae6d596ea40 | /root/review03 | [退回](review/877afb7-WAV-03.md) | 清晰度与可达性 |
| WAV-04 | 23 | 78c3b3fad7e4 | /root/review03 | [退回](review/877afb7-WAV-04.md) | 清晰度与可达性 |
| WAV-05 | 23 | fc7eb9477075 | /root/review03 | [退回](review/877afb7-WAV-05.md) | 直接操作、物理过程、清晰度与可达性 |
| WAV-06 | 25 | 8b50d7989487 | /root/review03 | [退回](review/877afb7-WAV-06.md) | 清晰度与可达性 |
| WAV-07 | 23 | 211a62f7b451 | /root/review03 | [退回](review/877afb7-WAV-07.md) | 直接操作、对照与复演、清晰度与可达性 |
| WAV-08 | 25 | d5b4ec8d24b4 | /root/review03 | [退回](review/877afb7-WAV-08.md) | 测量与反例、清晰度与可达性 |
| OPT-01 | 26 | 601f543a09b2 | /root/review03 | [退回](review/877afb7-OPT-01.md) | 物理过程、清晰度与可达性 |
| OPT-02 | 23 | 2c76d7bb2bfe | /root/review03 | [退回](review/877afb7-OPT-02.md) | 清晰度与可达性 |
| OPT-03 | 26 | 08b7c3f8e69c | /root/review03 | [退回](review/877afb7-OPT-03.md) | 物理过程、清晰度与可达性 |
| OPT-04 | 24 | 7eaac08c41a4 | /root/review03 | [退回](review/877afb7-OPT-04.md) | 测量与反例、清晰度与可达性 |
| OPT-05 | 24 | f47cbfb1158e | /root/review03 | [退回](review/877afb7-OPT-05.md) | 物理过程、测量与反例、对照与复演、清晰度与可达性 |
| OPT-06 | 24 | 1b6815d986ef | /root/review03 | [退回](review/877afb7-OPT-06.md) | 清晰度与可达性 |
| OPT-07 | 24 | dc90fdd31221 | /root/review03 | [退回](review/877afb7-OPT-07.md) | 直接操作、清晰度与可达性 |
| OPT-08 | 23 | 2dce4eb180b1 | /root/review03 | [退回](review/877afb7-OPT-08.md) | 直接操作、物理过程、清晰度与可达性 |
| EM-01 | 30 | 0fb0fc85a124 | /root/review04 | [退回](review/877afb7-EM-01.md) | 对照与复演、清晰度与可达性 |
| EM-02 | 25 | 353b4fc1bb79 | /root/review04 | [退回](review/877afb7-EM-02.md) | 直接操作、清晰度与可达性 |
| EM-03 | 23 | 588ce48800ca | /root/review04 | [退回](review/877afb7-EM-03.md) | 直接操作、对照与复演、清晰度与可达性 |
| EM-04 | 23 | 4f1b81dbefbb | /root/review04 | [退回](review/877afb7-EM-04.md) | 直接操作、清晰度与可达性 |
| EM-05 | 23 | 43c76003d5a8 | /root/review04 | [退回](review/877afb7-EM-05.md) | 直接操作、清晰度与可达性 |
| EM-06 | 23 | 2be89a9c99e2 | /root/review04 | [退回](review/877afb7-EM-06.md) | 直接操作、物理过程、清晰度与可达性 |
| EM-07 | 22 | 605a95160076 | /root/review04 | [退回](review/877afb7-EM-07.md) | 直接操作、对照与复演、清晰度与可达性 |
| EM-08 | 26 | 62b224fed00f | /root/review04 | [退回](review/877afb7-EM-08.md) | 对照与复演、清晰度与可达性 |
| THM-01 | 23 | 3928d21df9d7 | /root/review03 | [退回](review/877afb7-THM-01.md) | 直接操作、清晰度与可达性 |
| THM-02 | 22 | c4a5b17aba6e | /root/review03 | [退回](review/877afb7-THM-02.md) | 直接操作、清晰度与可达性 |
| THM-03 | 26 | 9c5ea5264642 | /root/review03 | [退回](review/877afb7-THM-03.md) | 直接操作、清晰度与可达性 |
| THM-04 | 24 | 1b2380514435 | /root/review03 | [退回](review/877afb7-THM-04.md) | 直接操作、对照与复演、清晰度与可达性 |
| THM-05 | 23 | cb609356d6f8 | /root/review03 | [退回](review/877afb7-THM-05.md) | 直接操作、清晰度与可达性 |
| THM-06 | 23 | edeb94f31458 | /root/review03 | [退回](review/877afb7-THM-06.md) | 直接操作、清晰度与可达性 |
| THM-07 | 23 | 84e255a9ac71 | /root/review03 | [退回](review/877afb7-THM-07.md) | 直接操作、清晰度与可达性 |
| THM-08 | 23 | 9d7fc5b624dd | /root/review03 | [退回](review/877afb7-THM-08.md) | 直接操作、对照与复演、清晰度与可达性 |
| FLU-01 | 24 | f88f4bd846a1 | /root/review03 | [退回](review/877afb7-FLU-01.md) | 物理过程、清晰度与可达性 |
| FLU-02 | 24 | e9b2e89f9b02 | /root/review03 | [退回](review/877afb7-FLU-02.md) | 清晰度与可达性 |
| FLU-03 | 24 | b90e01282fd5 | /root/review03 | [退回](review/877afb7-FLU-03.md) | 直接操作、物理过程、清晰度与可达性 |
| FLU-04 | 23 | ab2e4d39f145 | /root/review03 | [退回](review/877afb7-FLU-04.md) | 对照与复演、清晰度与可达性 |
| FLU-05 | 24 | 99cf84230e74 | /root/review03 | [退回](review/877afb7-FLU-05.md) | 清晰度与可达性 |
| FLU-06 | 27 | 0ae91fdd7ab7 | /root/review03 | [退回](review/877afb7-FLU-06.md) | 对照与复演、清晰度与可达性 |
| FLU-07 | 23 | 6d3dbaa19c68 | /root/review03 | [退回](review/877afb7-FLU-07.md) | 直接操作、清晰度与可达性 |
| FLU-08 | 27 | 61f782b927e8 | /root/review03 | [退回](review/877afb7-FLU-08.md) | 直接操作、清晰度与可达性 |
| QM-01 | 26 | c882f8996134 | /root/review02 | [退回](review/877afb7-QM-01.md) | 测量与反例、清晰度与可达性 |
| QM-02 | 22 | d9440d4195b1 | /root/review02 | [退回](review/877afb7-QM-02.md) | 清晰度与可达性 |
| QM-03 | 25 | 12103ff59cf7 | /root/review02 | [退回](review/877afb7-QM-03.md) | 直接操作、清晰度与可达性 |
| QM-04 | 23 | 24298826ae86 | /root/review02 | [退回](review/877afb7-QM-04.md) | 直接操作、清晰度与可达性 |
| QM-05 | 26 | 9500a57d9eb0 | /root/review02 | [退回](review/877afb7-QM-05.md) | 清晰度与可达性 |
| QM-06 | 26 | e2a7fc615b5d | /root/review02 | [退回](review/877afb7-QM-06.md) | 直接操作、物理过程、清晰度与可达性 |
| QM-07 | 23 | 6326417956d0 | /root/review02 | [退回](review/877afb7-QM-07.md) | 物理过程、清晰度与可达性 |
| QM-08 | 23 | a415030dadfe | /root/review02 | [退回](review/877afb7-QM-08.md) | 清晰度与可达性 |
| QO-01 | 25 | 91f4b0caaf55 | /root/review04 | [退回](review/877afb7-QO-01.md) | 直接操作、测量与反例、对照与复演、清晰度与可达性 |
| QO-02 | 25 | e32ca7da597e | /root/review04 | [退回](review/877afb7-QO-02.md) | 直接操作、测量与反例、清晰度与可达性 |
| QO-03 | 24 | 12762f440443 | /root/review04 | [退回](review/877afb7-QO-03.md) | 直接操作、对照与复演、清晰度与可达性 |
| QO-04 | 25 | 9cdbace6645e | /root/review04 | [退回](review/877afb7-QO-04.md) | 测量与反例、清晰度与可达性 |
| QO-05 | 26 | edb2a9b4d718 | /root/review04 | [退回](review/877afb7-QO-05.md) | 直接操作、测量与反例、清晰度与可达性 |
| QO-06 | 24 | abeacfae91e2 | /root/review04 | [退回](review/877afb7-QO-06.md) | 清晰度与可达性 |
| QO-07 | 23 | aad8db71c827 | /root/review04 | [退回](review/877afb7-QO-07.md) | 直接操作、清晰度与可达性 |
| QO-08 | 28 | be172b4c3e3d | /root/review04 | [退回](review/877afb7-QO-08.md) | 直接操作、清晰度与可达性 |
| REL-01 | 23 | fc6c988c4784 | /root/review04 | [退回](review/877afb7-REL-01.md) | 直接操作、测量与反例、对照与复演、清晰度与可达性 |
| REL-02 | 23 | 921352bdad7a | /root/review04 | [退回](review/877afb7-REL-02.md) | 清晰度与可达性 |
| REL-03 | 24 | 45df5c62c91e | /root/review04 | [退回](review/877afb7-REL-03.md) | 测量与反例、对照与复演、清晰度与可达性 |
| REL-04 | 23 | 7034c935afa1 | /root/review04 | [退回](review/877afb7-REL-04.md) | 直接操作、清晰度与可达性 |
| REL-05 | 22 | 106c8f5bdda1 | /root/review04 | [退回](review/877afb7-REL-05.md) | 直接操作、对照与复演、清晰度与可达性 |
| REL-06 | 22 | e2c40d7fdb8a | /root/review04 | [退回](review/877afb7-REL-06.md) | 直接操作、测量与反例、清晰度与可达性 |
| REL-07 | 24 | 0e1436633c39 | /root/review04 | [退回](review/877afb7-REL-07.md) | 直接操作、物理过程、对照与复演、清晰度与可达性 |
| REL-08 | 25 | 8562368e8216 | /root/review04 | [退回](review/877afb7-REL-08.md) | 清晰度与可达性 |
| MAT-01 | 23 | 2a9fdbc0fd8e | /root/review04 | [退回](review/877afb7-MAT-01.md) | 直接操作、物理过程、清晰度与可达性 |
| MAT-02 | 24 | cec6b22f8c8c | /root/review04 | [退回](review/877afb7-MAT-02.md) | 直接操作、清晰度与可达性 |
| MAT-03 | 23 | 96449ab5778f | /root/review04 | [退回](review/877afb7-MAT-03.md) | 直接操作、清晰度与可达性 |
| MAT-04 | 24 | b25a82c39d1f | /root/review04 | [退回](review/877afb7-MAT-04.md) | 直接操作、物理过程、对照与复演、清晰度与可达性 |
| MAT-05 | 23 | 5ec181739ecb | /root/review04 | [退回](review/877afb7-MAT-05.md) | 直接操作、物理过程、清晰度与可达性 |
| MAT-06 | 24 | 7941d34461b6 | /root/review04 | [退回](review/877afb7-MAT-06.md) | 直接操作、物理过程、清晰度与可达性 |
| MAT-07 | 25 | 0c727d82c92f | /root/review04 | [退回](review/877afb7-MAT-07.md) | 直接操作、清晰度与可达性 |
| MAT-08 | 25 | da5dfa0b2180 | /root/review04 | [退回](review/877afb7-MAT-08.md) | 直接操作、清晰度与可达性 |
| HEP-01 | 23 | d053ceb41460 | /root/review02 | [退回](review/877afb7-HEP-01.md) | 装置与空间、直接操作、物理过程、清晰度与可达性 |
| HEP-02 | 23 | 66f91e5fc1a0 | /root/review02 | [退回](review/877afb7-HEP-02.md) | 对照与复演、清晰度与可达性 |
| HEP-03 | 23 | 7f42fdb62a43 | /root/review02 | [退回](review/877afb7-HEP-03.md) | 清晰度与可达性 |
| HEP-04 | 24 | 02ae4434f7fb | /root/review02 | [退回](review/877afb7-HEP-04.md) | 物理过程、清晰度与可达性 |
| HEP-05 | 25 | 219b252146f3 | /root/review02 | [退回](review/877afb7-HEP-05.md) | 装置与空间、直接操作、清晰度与可达性 |
| HEP-06 | 23 | a0718b746da9 | /root/review02 | [退回](review/877afb7-HEP-06.md) | 直接操作、清晰度与可达性 |
| HEP-07 | 22 | be834aee084a | /root/review02 | [退回](review/877afb7-HEP-07.md) | 物理过程、测量与反例、清晰度与可达性 |
| HEP-08 | 22 | 51b58a8701b6 | /root/review02 | [退回](review/877afb7-HEP-08.md) | 装置与空间、直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| AST-01 | 26 | aebfe2cb22a5 | /root/review02 | [退回](review/877afb7-AST-01.md) | 装置与空间、直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| AST-02 | 25 | d2824dfb7050 | /root/review02 | [退回](review/877afb7-AST-02.md) | 清晰度与可达性 |
| AST-03 | 24 | 569aa81ad027 | /root/review02 | [退回](review/877afb7-AST-03.md) | 直接操作、清晰度与可达性 |
| AST-04 | 25 | 4628fe7a634d | /root/review02 | [退回](review/877afb7-AST-04.md) | 直接操作、清晰度与可达性 |
| AST-05 | 28 | 2aecb707d90a | /root/review02 | [退回](review/877afb7-AST-05.md) | 清晰度与可达性 |
| AST-06 | 22 | 0fae807c261a | /root/review02 | [退回](review/877afb7-AST-06.md) | 装置与空间、直接操作、清晰度与可达性 |
| AST-07 | 22 | 08d468314e57 | /root/review02 | [退回](review/877afb7-AST-07.md) | 装置与空间、直接操作、清晰度与可达性 |
| AST-08 | 23 | 3f4dc76e06d3 | /root/review02 | [退回](review/877afb7-AST-08.md) | 装置与空间、直接操作、清晰度与可达性 |

## 保留的对照和未测项

最初预审两题均退回。99e7e24 的[单摆](review/99e7e24-MEC-01.md)与[斜坡](review/99e7e24-MEC-03.md)复审均退回。各提交的独立原文保留在 review/，不可跨版累计。真实后端、多设备、控制器手感、舒适度、双眼融合和教师评价须独立留证。
