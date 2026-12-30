# 质量续轮 q04 · 检查点 5

基线 `a35ddd845ff4c8615900cd6c2f2755c7cb4f0836`，本表核验代码 `23ccf109748ca97b6c71e77e359ebafc333b8580`。CS64 首次观测 2026-12-31 05:51:38 +08:00，更新 2026-12-31T07:09:22+08:00。单根四席，未获得服务档位、费用和令牌计量。

已装普通版 23ccf10，2116 帧全题已审。初审的 95 题退回中，4 题修复后通过，MEC-03 保持通过。96 题均有隔离脚本操作，不能替代真人。性能 13 窗应用层合格，缺完整复用帧与 CPU 计数。后续源码 877afb7 另验。

[状态与未通过编号](status.json) · [各次检查点](events.jsonl) · [首版对照](review/baseline.md) · [旧版故障](review/legacy.md) · [首次预审](review/pre-fc8d054.md)

各列按同一提交的有效证据重算。实现仅指正式输入接通。未审、退回、缺证、未授权和待人审全部留在分母。

| 项目 | 通过或覆盖 |
|---|---:|
| 主机路径 | 96/96 |
| 六列交集 | 13/96 |
| 有效独审 | 96/96 |
| 独审通过 | 5/96 |
| 完整实验 | 0/96 |
| 隔离包功能 | 96/96 |
| 全部任务 | 6/147 |
| 扩展 | 6/36 |
| 原编号 | 11/79 |
| 里程碑 | 0/15 |
| 空间表达 | 0/15 |

| 领域 | 主机 | 六列 | 已审 | 审过 | 完整 | 真机 |
|---|---:|---:|---:|---:|---:|---:|
| MEC | 8/8 | 1/8 | 8/8 | 4/8 | 0/8 | 8/8 |
| WAV | 8/8 | 0/8 | 8/8 | 0/8 | 0/8 | 8/8 |
| OPT | 8/8 | 0/8 | 8/8 | 0/8 | 0/8 | 8/8 |
| EM | 8/8 | 1/8 | 8/8 | 0/8 | 0/8 | 8/8 |
| THM | 8/8 | 3/8 | 8/8 | 0/8 | 0/8 | 8/8 |
| FLU | 8/8 | 1/8 | 8/8 | 0/8 | 0/8 | 8/8 |
| QM | 8/8 | 1/8 | 8/8 | 1/8 | 0/8 | 8/8 |
| QO | 8/8 | 2/8 | 8/8 | 0/8 | 0/8 | 8/8 |
| REL | 8/8 | 1/8 | 8/8 | 0/8 | 0/8 | 8/8 |
| MAT | 8/8 | 2/8 | 8/8 | 0/8 | 0/8 | 8/8 |
| HEP | 8/8 | 1/8 | 8/8 | 0/8 | 0/8 | 8/8 |
| AST | 8/8 | 0/8 | 8/8 | 0/8 | 0/8 | 8/8 |

逐题原图均在本机 `dist/quality/q04/23ccf109748ca97b6c71e77e359ebafc333b8580/实验编号/`。index.json 给出每张 PNG 的 SHA-256，manifest.json 记录视角、动作、样本和时刻。图像为主机模拟双眼。

| ID | 原图数 | 索引摘要前 12 位 | 独审席位 | 结论与原文 | 低于首版的维度 |
|---|---:|---|---|---|---|
| MEC-01 | 22 | 2613f11fc53c | /root/review02 | [通过](review/23ccf10-MEC-01.md) | 见原文 |
| MEC-02 | 22 | 0add5bc2c04c | /root/review02 | [退回](review/23ccf10-MEC-02.md) | 对照与复演、清晰度与可达性 |
| MEC-03 | 28 | 2cbba28c4f3d | /root/review02 | [通过](review/23ccf10-MEC-03.md) | 见原文 |
| MEC-04 | 23 | caa86a869df3 | /root/review02 | [通过](review/23ccf10-MEC-04.md) | 见原文 |
| MEC-05 | 22 | a6b673796b24 | /root/review02 | [退回](review/23ccf10-MEC-05.md) | 直接操作 |
| MEC-06 | 23 | d99d3701af17 | /root/review02 | [通过](review/23ccf10-MEC-06.md) | 见原文 |
| MEC-07 | 22 | a875dca384b1 | /root/review02 | [退回](review/23ccf10-MEC-07.md) | 对照与复演 |
| MEC-08 | 22 | 8ada14ec43d6 | /root/review02 | [退回](review/23ccf10-MEC-08.md) | 直接操作、物理过程、对照与复演、清晰度与可达性 |
| WAV-01 | 27 | 2f8f547fdc7c | /root/review03 | [退回](review/23ccf10-WAV-01.md) | 直接操作、物理过程、测量与反例、清晰度与可达性 |
| WAV-02 | 24 | 57918a697c02 | /root/review03 | [退回](review/23ccf10-WAV-02.md) | 物理过程、清晰度与可达性 |
| WAV-03 | 22 | 31f4181ac2ed | /root/review03 | [退回](review/23ccf10-WAV-03.md) | 直接操作、物理过程、测量与反例、清晰度与可达性 |
| WAV-04 | 22 | 5661ec62d44f | /root/review03 | [退回](review/23ccf10-WAV-04.md) | 测量与反例、清晰度与可达性 |
| WAV-05 | 21 | d1d15dd12776 | /root/review03 | [退回](review/23ccf10-WAV-05.md) | 直接操作、物理过程、清晰度与可达性 |
| WAV-06 | 21 | c7e10165d6ed | /root/review03 | [退回](review/23ccf10-WAV-06.md) | 装置与空间、物理过程、测量与反例、清晰度与可达性 |
| WAV-07 | 21 | 260e966f6af7 | /root/review03 | [退回](review/23ccf10-WAV-07.md) | 装置与空间、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| WAV-08 | 23 | 2a10c4567e96 | /root/review03 | [退回](review/23ccf10-WAV-08.md) | 测量与反例、对照与复演、清晰度与可达性 |
| OPT-01 | 22 | 2382f4e2327c | /root/review03 | [退回](review/23ccf10-OPT-01.md) | 装置与空间、物理过程、对照与复演、清晰度与可达性 |
| OPT-02 | 21 | bf6b98ef987d | /root/review03 | [退回](review/23ccf10-OPT-02.md) | 直接操作、对照与复演 |
| OPT-03 | 22 | 79d9cd5a3f74 | /root/review03 | [退回](review/23ccf10-OPT-03.md) | 物理过程、对照与复演 |
| OPT-04 | 22 | 7d8fc8256d2f | /root/review03 | [退回](review/23ccf10-OPT-04.md) | 直接操作、测量与反例、对照与复演、清晰度与可达性 |
| OPT-05 | 22 | e61b403c6e07 | /root/review03 | [退回](review/23ccf10-OPT-05.md) | 直接操作、物理过程、测量与反例、对照与复演 |
| OPT-06 | 22 | f84f0dc3c5d2 | /root/review03 | [退回](review/23ccf10-OPT-06.md) | 装置与空间、对照与复演、清晰度与可达性 |
| OPT-07 | 22 | 2e5f1022ad61 | /root/review03 | [退回](review/23ccf10-OPT-07.md) | 装置与空间、直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| OPT-08 | 21 | a669ff93763d | /root/review03 | [退回](review/23ccf10-OPT-08.md) | 装置与空间、直接操作、物理过程、对照与复演 |
| EM-01 | 28 | 3f3c9967fe2c | /root/review04 | [退回](review/23ccf10-EM-01.md) | 测量与反例、对照与复演、清晰度与可达性 |
| EM-02 | 23 | fda8927653ad | /root/review04 | [退回](review/23ccf10-EM-02.md) | 直接操作、清晰度与可达性 |
| EM-03 | 21 | 9c7b89816af3 | /root/review04 | [退回](review/23ccf10-EM-03.md) | 装置与空间、直接操作、物理过程、对照与复演、清晰度与可达性 |
| EM-04 | 21 | 53b8f7f2fcc7 | /root/review04 | [退回](review/23ccf10-EM-04.md) | 装置与空间、直接操作、测量与反例、对照与复演、清晰度与可达性 |
| EM-05 | 21 | 1767734973e0 | /root/review04 | [退回](review/23ccf10-EM-05.md) | 装置与空间、直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| EM-06 | 21 | 83f3d666c003 | /root/review04 | [退回](review/23ccf10-EM-06.md) | 装置与空间、直接操作、物理过程、对照与复演、清晰度与可达性 |
| EM-07 | 21 | f7cc65bb67a3 | /root/review04 | [退回](review/23ccf10-EM-07.md) | 装置与空间、直接操作、对照与复演、清晰度与可达性 |
| EM-08 | 24 | bd6a188b940c | /root/review04 | [退回](review/23ccf10-EM-08.md) | 装置与空间、测量与反例、对照与复演、清晰度与可达性 |
| THM-01 | 21 | 955ae2ba5ec2 | /root/review03 | [退回](review/23ccf10-THM-01.md) | 直接操作、测量与反例、对照与复演 |
| THM-02 | 21 | ff5925035444 | /root/review03 | [退回](review/23ccf10-THM-02.md) | 直接操作、物理过程、对照与复演、清晰度与可达性 |
| THM-03 | 25 | bb1e7ecd18f0 | /root/review03 | [退回](review/23ccf10-THM-03.md) | 装置与空间、直接操作、测量与反例、对照与复演、清晰度与可达性 |
| THM-04 | 21 | 876e20b51546 | /root/review03 | [退回](review/23ccf10-THM-04.md) | 直接操作、对照与复演 |
| THM-05 | 21 | fabb5527f420 | /root/review03 | [退回](review/23ccf10-THM-05.md) | 装置与空间、直接操作、测量与反例、清晰度与可达性 |
| THM-06 | 21 | 2b670eaecba8 | /root/review03 | [退回](review/23ccf10-THM-06.md) | 直接操作、物理过程 |
| THM-07 | 21 | 53e1480d467a | /root/review03 | [退回](review/23ccf10-THM-07.md) | 直接操作、清晰度与可达性 |
| THM-08 | 21 | 15d8fcfe443a | /root/review03 | [退回](review/23ccf10-THM-08.md) | 直接操作、对照与复演 |
| FLU-01 | 22 | b5994f816f14 | /root/review03 | [退回](review/23ccf10-FLU-01.md) | 直接操作、物理过程、对照与复演、清晰度与可达性 |
| FLU-02 | 22 | 120f60e209c9 | /root/review03 | [退回](review/23ccf10-FLU-02.md) | 直接操作、对照与复演 |
| FLU-03 | 21 | 6f401c5cd556 | /root/review03 | [退回](review/23ccf10-FLU-03.md) | 装置与空间、直接操作、物理过程、清晰度与可达性 |
| FLU-04 | 21 | d40673fb46ac | /root/review03 | [退回](review/23ccf10-FLU-04.md) | 直接操作、对照与复演、清晰度与可达性 |
| FLU-05 | 21 | d3a3562f133a | /root/review03 | [退回](review/23ccf10-FLU-05.md) | 直接操作、清晰度与可达性 |
| FLU-06 | 21 | 8f0c35f2f57c | /root/review03 | [退回](review/23ccf10-FLU-06.md) | 直接操作、物理过程、对照与复演、清晰度与可达性 |
| FLU-07 | 21 | 8544cc431264 | /root/review03 | [退回](review/23ccf10-FLU-07.md) | 直接操作、对照与复演、清晰度与可达性 |
| FLU-08 | 23 | 95847794edee | /root/review03 | [退回](review/23ccf10-FLU-08.md) | 直接操作、对照与复演、清晰度与可达性 |
| QM-01 | 23 | ad479daece9a | /root/review03 | [退回](review/23ccf10-QM-01.md) | 物理过程、测量与反例 |
| QM-02 | 21 | 81dde5e8b57b | /root/review03 | [退回](review/23ccf10-QM-02.md) | 测量与反例、对照与复演 |
| QM-03 | 22 | 402e702d9202 | /root/review03 | [退回](review/23ccf10-QM-03.md) | 直接操作、物理过程、测量与反例 |
| QM-04 | 21 | 63c105e26ea0 | /root/review03 | [退回](review/23ccf10-QM-04.md) | 直接操作、清晰度与可达性 |
| QM-05 | 21 | 2487f37b2e47 | /root/review03 | [退回](review/23ccf10-QM-05.md) | 测量与反例 |
| QM-06 | 23 | 3f66344350bf | /root/review03 | [退回](review/23ccf10-QM-06.md) | 装置与空间、直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| QM-07 | 22 | 405f0c74ceaa | /root/review03 | [退回](review/23ccf10-QM-07.md) | 装置与空间、物理过程、清晰度与可达性 |
| QM-08 | 22 | 71da3582c373 | /root/review03 | [通过](review/23ccf10-QM-08.md) | 见原文 |
| QO-01 | 23 | f3d71439f340 | /root/review04 | [退回](review/23ccf10-QO-01.md) | 直接操作、测量与反例、对照与复演、清晰度与可达性 |
| QO-02 | 24 | b1bd14038a9c | /root/review04 | [退回](review/23ccf10-QO-02.md) | 直接操作、测量与反例、对照与复演、清晰度与可达性 |
| QO-03 | 22 | 964969bc96ea | /root/review04 | [退回](review/23ccf10-QO-03.md) | 直接操作、对照与复演、清晰度与可达性 |
| QO-04 | 22 | 1317eeb73f89 | /root/review04 | [退回](review/23ccf10-QO-04.md) | 装置与空间、直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| QO-05 | 24 | 5b4dd228e2cb | /root/review04 | [退回](review/23ccf10-QO-05.md) | 装置与空间、直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| QO-06 | 22 | 5bc407049a45 | /root/review04 | [退回](review/23ccf10-QO-06.md) | 装置与空间、测量与反例、对照与复演 |
| QO-07 | 22 | 549009fd7b2d | /root/review04 | [退回](review/23ccf10-QO-07.md) | 直接操作、对照与复演、清晰度与可达性 |
| QO-08 | 26 | be1b58506907 | /root/review04 | [退回](review/23ccf10-QO-08.md) | 直接操作、清晰度与可达性 |
| REL-01 | 22 | eab7099d6d82 | /root/review04 | [退回](review/23ccf10-REL-01.md) | 装置与空间、直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| REL-02 | 21 | 8fea8ba87fe6 | /root/review04 | [退回](review/23ccf10-REL-02.md) | 装置与空间、直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| REL-03 | 20 | d7f022b1e8bc | /root/review04 | [退回](review/23ccf10-REL-03.md) | 直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| REL-04 | 22 | ad592d835521 | /root/review04 | [退回](review/23ccf10-REL-04.md) | 直接操作、对照与复演、清晰度与可达性 |
| REL-05 | 21 | 54ae064570ee | /root/review04 | [退回](review/23ccf10-REL-05.md) | 直接操作、对照与复演、清晰度与可达性 |
| REL-06 | 21 | 826d8749f699 | /root/review04 | [退回](review/23ccf10-REL-06.md) | 直接操作、物理过程、测量与反例、清晰度与可达性 |
| REL-07 | 21 | 765b1bdb86a4 | /root/review04 | [退回](review/23ccf10-REL-07.md) | 装置与空间、直接操作、物理过程、对照与复演、清晰度与可达性 |
| REL-08 | 23 | f9e66b40bd68 | /root/review04 | [退回](review/23ccf10-REL-08.md) | 直接操作、对照与复演、清晰度与可达性 |
| MAT-01 | 21 | 790c8140b99d | /root/review04 | [退回](review/23ccf10-MAT-01.md) | 装置与空间、直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| MAT-02 | 22 | cedec07669e3 | /root/review04 | [退回](review/23ccf10-MAT-02.md) | 装置与空间、直接操作、对照与复演、清晰度与可达性 |
| MAT-03 | 21 | 2bdd032564d4 | /root/review04 | [退回](review/23ccf10-MAT-03.md) | 直接操作、对照与复演、清晰度与可达性 |
| MAT-04 | 22 | 3ac56c8bd8d1 | /root/review04 | [退回](review/23ccf10-MAT-04.md) | 直接操作、对照与复演、清晰度与可达性 |
| MAT-05 | 22 | 150d725f090c | /root/review04 | [退回](review/23ccf10-MAT-05.md) | 直接操作、物理过程、对照与复演、清晰度与可达性 |
| MAT-06 | 22 | b8d336c4a684 | /root/review04 | [退回](review/23ccf10-MAT-06.md) | 装置与空间、直接操作、物理过程、对照与复演、清晰度与可达性 |
| MAT-07 | 22 | 67394cf464dd | /root/review04 | [退回](review/23ccf10-MAT-07.md) | 直接操作、对照与复演、清晰度与可达性 |
| MAT-08 | 22 | c221dd4f6fa3 | /root/review04 | [退回](review/23ccf10-MAT-08.md) | 装置与空间、直接操作、物理过程、对照与复演、清晰度与可达性 |
| HEP-01 | 22 | 0d83537c6bee | /root/review02 | [退回](review/23ccf10-HEP-01.md) | 装置与空间、直接操作、物理过程、清晰度与可达性 |
| HEP-02 | 22 | f2cd712f9ea5 | /root/review02 | [退回](review/23ccf10-HEP-02.md) | 对照与复演 |
| HEP-03 | 21 | 352c7484aa7a | /root/review02 | [退回](review/23ccf10-HEP-03.md) | 直接操作、清晰度与可达性 |
| HEP-04 | 23 | e9394f26b74c | /root/review02 | [退回](review/23ccf10-HEP-04.md) | 物理过程、清晰度与可达性 |
| HEP-05 | 23 | b160d46855d2 | /root/review02 | [退回](review/23ccf10-HEP-05.md) | 装置与空间、直接操作、清晰度与可达性 |
| HEP-06 | 22 | 5b0341273f21 | /root/review02 | [退回](review/23ccf10-HEP-06.md) | 直接操作、清晰度与可达性 |
| HEP-07 | 21 | 34eef3172aaa | /root/review02 | [退回](review/23ccf10-HEP-07.md) | 物理过程、测量与反例、清晰度与可达性 |
| HEP-08 | 21 | b7e5d339399d | /root/review02 | [退回](review/23ccf10-HEP-08.md) | 装置与空间、直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| AST-01 | 23 | ddc9d163f302 | /root/review02 | [退回](review/23ccf10-AST-01.md) | 装置与空间、直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| AST-02 | 23 | c844fb553287 | /root/review02 | [退回](review/23ccf10-AST-02.md) | 直接操作、物理过程、对照与复演、清晰度与可达性 |
| AST-03 | 21 | 9b27d36d0ee6 | /root/review02 | [退回](review/23ccf10-AST-03.md) | 直接操作 |
| AST-04 | 21 | bd4836dd4e3b | /root/review02 | [退回](review/23ccf10-AST-04.md) | 直接操作、测量与反例、清晰度与可达性 |
| AST-05 | 22 | 5592a14388d9 | /root/review02 | [退回](review/23ccf10-AST-05.md) | 直接操作 |
| AST-06 | 21 | dfd33f78737f | /root/review02 | [退回](review/23ccf10-AST-06.md) | 装置与空间、直接操作、测量与反例、清晰度与可达性 |
| AST-07 | 21 | 381809ff3e19 | /root/review02 | [退回](review/23ccf10-AST-07.md) | 装置与空间、直接操作、测量与反例、清晰度与可达性 |
| AST-08 | 21 | 464b9db80dce | /root/review02 | [退回](review/23ccf10-AST-08.md) | 装置与空间、直接操作、对照与复演、清晰度与可达性 |

## 保留的对照和未测项

最初预审两题均退回。99e7e24 的[单摆](review/99e7e24-MEC-01.md)与[斜坡](review/99e7e24-MEC-03.md)复审均退回。各提交的独立原文保留在 review/，不可跨版累计。真实后端、多设备、控制器手感、舒适度、双眼融合和教师评价须独立留证。
