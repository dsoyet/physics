# 质量续轮 q04 · 检查点 4

基线 `a35ddd845ff4c8615900cd6c2f2755c7cb4f0836`，本表核验代码 `f36e9f7b91df9bd23bf1ab50a840265e5c817b99`。CS64 首次观测 2026-12-31 05:51:38 +08:00，更新 2026-12-31T06:47:18+08:00。单根四席，未获得服务档位、费用和令牌计量。

f36e9f7 初版 1835 张图全部独审，MEC-03 通过，其余 95 题退回。23ccf10 已返工并出 2116 张新图，须单独复审。在 6dd416e 仅改变隔离手柄驱动后，已通过指定头显 96 题往返，普通包覆盖安装并确认目录。性能窗口采集中。表内保留 f36e9f7 的独立成绩。

[状态与未通过编号](status.json) · [各次检查点](events.jsonl) · [首版对照](review/baseline.md) · [旧版故障](review/legacy.md) · [首次预审](review/pre-fc8d054.md)

各列按同一提交的有效证据重算。实现仅指正式输入接通。未审、退回、缺证、未授权和待人审全部留在分母。

| 项目 | 通过或覆盖 |
|---|---:|
| 主机路径 | 96/96 |
| 六列交集 | 3/96 |
| 有效独审 | 96/96 |
| 独审通过 | 1/96 |
| 完整实验 | 0/96 |
| 隔离包功能 | 0/96 |
| 全部任务 | 0/147 |
| 扩展 | 0/36 |
| 原编号 | 0/79 |
| 里程碑 | 0/15 |
| 空间表达 | 0/15 |

| 领域 | 主机 | 六列 | 已审 | 审过 | 完整 | 真机 |
|---|---:|---:|---:|---:|---:|---:|
| MEC | 8/8 | 0/8 | 8/8 | 1/8 | 0/8 | 0/8 |
| WAV | 8/8 | 0/8 | 8/8 | 0/8 | 0/8 | 0/8 |
| OPT | 8/8 | 0/8 | 8/8 | 0/8 | 0/8 | 0/8 |
| EM | 8/8 | 0/8 | 8/8 | 0/8 | 0/8 | 0/8 |
| THM | 8/8 | 2/8 | 8/8 | 0/8 | 0/8 | 0/8 |
| FLU | 8/8 | 0/8 | 8/8 | 0/8 | 0/8 | 0/8 |
| QM | 8/8 | 1/8 | 8/8 | 0/8 | 0/8 | 0/8 |
| QO | 8/8 | 0/8 | 8/8 | 0/8 | 0/8 | 0/8 |
| REL | 8/8 | 0/8 | 8/8 | 0/8 | 0/8 | 0/8 |
| MAT | 8/8 | 0/8 | 8/8 | 0/8 | 0/8 | 0/8 |
| HEP | 8/8 | 0/8 | 8/8 | 0/8 | 0/8 | 0/8 |
| AST | 8/8 | 0/8 | 8/8 | 0/8 | 0/8 | 0/8 |

逐题原图均在本机 `dist/quality/q04/f36e9f7b91df9bd23bf1ab50a840265e5c817b99/实验编号/`。index.json 给出每张 PNG 的 SHA-256，manifest.json 记录视角、动作、样本和时刻。图像为主机模拟双眼。

| ID | 原图数 | 索引摘要前 12 位 | 独审席位 | 结论与原文 | 低于首版的维度 |
|---|---:|---|---|---|---|
| MEC-01 | 22 | 8a9ce0b8a969 | /root/review02 | [退回](review/f36e9f7-MEC-01.md) | 清晰度与可达性 |
| MEC-02 | 19 | 70c816f79275 | /root/review02 | [退回](review/f36e9f7-MEC-02.md) | 直接操作、物理过程、对照与复演、清晰度与可达性 |
| MEC-03 | 27 | cbe05927e13d | /root/review02 | [通过](review/f36e9f7-MEC-03.md) | 见原文 |
| MEC-04 | 19 | eadd09d147c3 | /root/review02 | [退回](review/f36e9f7-MEC-04.md) | 直接操作、物理过程、清晰度与可达性 |
| MEC-05 | 19 | d7d338a2c91a | /root/review02 | [退回](review/f36e9f7-MEC-05.md) | 直接操作、物理过程、清晰度与可达性 |
| MEC-06 | 19 | ef7db255ba1b | /root/review02 | [退回](review/f36e9f7-MEC-06.md) | 直接操作、测量与反例 |
| MEC-07 | 19 | 9070ba8e038f | /root/review02 | [退回](review/f36e9f7-MEC-07.md) | 物理过程、对照与复演、清晰度与可达性 |
| MEC-08 | 19 | 03c3999d0fab | /root/review02 | [退回](review/f36e9f7-MEC-08.md) | 直接操作、物理过程、测量与反例、清晰度与可达性 |
| WAV-01 | 19 | 196ee90fee7d | /root/review03 | [退回](review/f36e9f7-WAV-01.md) | 直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| WAV-02 | 19 | 8ccf59a668f6 | /root/review03 | [退回](review/f36e9f7-WAV-02.md) | 装置与空间、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| WAV-03 | 19 | 190fc749a75d | /root/review03 | [退回](review/f36e9f7-WAV-03.md) | 直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| WAV-04 | 19 | 19f73a20008b | /root/review03 | [退回](review/f36e9f7-WAV-04.md) | 测量与反例、对照与复演、清晰度与可达性 |
| WAV-05 | 19 | b935d7ca8ace | /root/review03 | [退回](review/f36e9f7-WAV-05.md) | 物理过程、测量与反例、对照与复演、清晰度与可达性 |
| WAV-06 | 19 | f382d4fcc1db | /root/review03 | [退回](review/f36e9f7-WAV-06.md) | 装置与空间、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| WAV-07 | 19 | b44532f6c2d1 | /root/review03 | [退回](review/f36e9f7-WAV-07.md) | 装置与空间、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| WAV-08 | 19 | b982cf6251aa | /root/review03 | [退回](review/f36e9f7-WAV-08.md) | 物理过程、测量与反例、对照与复演、清晰度与可达性 |
| OPT-01 | 19 | a020540c502d | /root/review03 | [退回](review/f36e9f7-OPT-01.md) | 装置与空间、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| OPT-02 | 19 | d51beac3ab4b | /root/review03 | [退回](review/f36e9f7-OPT-02.md) | 直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| OPT-03 | 19 | 4c6875c333ba | /root/review03 | [退回](review/f36e9f7-OPT-03.md) | 物理过程、测量与反例、对照与复演、清晰度与可达性 |
| OPT-04 | 19 | 1a335429d20e | /root/review03 | [退回](review/f36e9f7-OPT-04.md) | 直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| OPT-05 | 19 | 851b999c8edf | /root/review03 | [退回](review/f36e9f7-OPT-05.md) | 直接操作、物理过程、测量与反例、对照与复演 |
| OPT-06 | 19 | dc503b5b9e54 | /root/review03 | [退回](review/f36e9f7-OPT-06.md) | 装置与空间、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| OPT-07 | 19 | 630ffa71f1eb | /root/review03 | [退回](review/f36e9f7-OPT-07.md) | 装置与空间、直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| OPT-08 | 19 | 68aac1c5ae57 | /root/review03 | [退回](review/f36e9f7-OPT-08.md) | 装置与空间、直接操作、物理过程、对照与复演 |
| EM-01 | 19 | 3087e4b0463a | /root/review04 | [退回](review/f36e9f7-EM-01.md) | 装置与空间、直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| EM-02 | 19 | d793f08a8430 | /root/review04 | [退回](review/f36e9f7-EM-02.md) | 物理过程、测量与反例、对照与复演、清晰度与可达性 |
| EM-03 | 19 | 06a7b3447481 | /root/review04 | [退回](review/f36e9f7-EM-03.md) | 装置与空间、直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| EM-04 | 19 | 8f169e44377a | /root/review04 | [退回](review/f36e9f7-EM-04.md) | 装置与空间、直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| EM-05 | 19 | 02d6f5dba8a8 | /root/review04 | [退回](review/f36e9f7-EM-05.md) | 装置与空间、直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| EM-06 | 19 | 9bb1ef257daf | /root/review04 | [退回](review/f36e9f7-EM-06.md) | 装置与空间、直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| EM-07 | 19 | ed6fec3bc41f | /root/review04 | [退回](review/f36e9f7-EM-07.md) | 装置与空间、直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| EM-08 | 19 | 4c5d2376c772 | /root/review04 | [退回](review/f36e9f7-EM-08.md) | 装置与空间、直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| THM-01 | 19 | c855dd9ba4d4 | /root/review03 | [退回](review/f36e9f7-THM-01.md) | 直接操作、测量与反例、对照与复演、清晰度与可达性 |
| THM-02 | 19 | 1b798b6a8344 | /root/review03 | [退回](review/f36e9f7-THM-02.md) | 直接操作、物理过程、对照与复演、清晰度与可达性 |
| THM-03 | 19 | 62a4f85bcd7a | /root/review03 | [退回](review/f36e9f7-THM-03.md) | 装置与空间、直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| THM-04 | 19 | 91b163503ab6 | /root/review03 | [退回](review/f36e9f7-THM-04.md) | 直接操作、对照与复演 |
| THM-05 | 19 | 481535d0324e | /root/review03 | [退回](review/f36e9f7-THM-05.md) | 装置与空间、直接操作、测量与反例、对照与复演、清晰度与可达性 |
| THM-06 | 19 | d3d9196a1f15 | /root/review03 | [退回](review/f36e9f7-THM-06.md) | 直接操作、物理过程、测量与反例、对照与复演 |
| THM-07 | 19 | 47e1febefdbc | /root/review03 | [退回](review/f36e9f7-THM-07.md) | 直接操作、对照与复演、清晰度与可达性 |
| THM-08 | 19 | a8fbf2239be2 | /root/review03 | [退回](review/f36e9f7-THM-08.md) | 直接操作、对照与复演 |
| FLU-01 | 19 | 137239d48df7 | /root/review03 | [退回](review/f36e9f7-FLU-01.md) | 直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| FLU-02 | 19 | c80f06f518fd | /root/review03 | [退回](review/f36e9f7-FLU-02.md) | 物理过程、测量与反例、对照与复演 |
| FLU-03 | 19 | cb5696fa7301 | /root/review03 | [退回](review/f36e9f7-FLU-03.md) | 装置与空间、直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| FLU-04 | 19 | ed22f8422fa7 | /root/review03 | [退回](review/f36e9f7-FLU-04.md) | 直接操作、对照与复演、清晰度与可达性 |
| FLU-05 | 19 | 308a4471fd47 | /root/review03 | [退回](review/f36e9f7-FLU-05.md) | 直接操作、对照与复演、清晰度与可达性 |
| FLU-06 | 19 | d9b81d9b7116 | /root/review03 | [退回](review/f36e9f7-FLU-06.md) | 直接操作、物理过程、对照与复演、清晰度与可达性 |
| FLU-07 | 19 | c9cdbb5f41e3 | /root/review03 | [退回](review/f36e9f7-FLU-07.md) | 直接操作、物理过程、对照与复演、清晰度与可达性 |
| FLU-08 | 19 | 3f0e6838ced7 | /root/review03 | [退回](review/f36e9f7-FLU-08.md) | 装置与空间、直接操作、对照与复演、清晰度与可达性 |
| QM-01 | 19 | 0be3e5681180 | /root/review03 | [退回](review/f36e9f7-QM-01.md) | 物理过程、测量与反例、对照与复演 |
| QM-02 | 19 | acb02b5f788a | /root/review03 | [退回](review/f36e9f7-QM-02.md) | 测量与反例、对照与复演 |
| QM-03 | 19 | 936c60f91b2b | /root/review03 | [退回](review/f36e9f7-QM-03.md) | 直接操作、物理过程、测量与反例、对照与复演 |
| QM-04 | 19 | e300b84b9cdd | /root/review03 | [退回](review/f36e9f7-QM-04.md) | 直接操作、对照与复演、清晰度与可达性 |
| QM-05 | 19 | 0dd4a1824ce7 | /root/review03 | [退回](review/f36e9f7-QM-05.md) | 物理过程、测量与反例、对照与复演 |
| QM-06 | 19 | acc385a5b46a | /root/review03 | [退回](review/f36e9f7-QM-06.md) | 装置与空间、直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| QM-07 | 19 | 9992927b440c | /root/review03 | [退回](review/f36e9f7-QM-07.md) | 装置与空间、物理过程、对照与复演、清晰度与可达性 |
| QM-08 | 19 | c0ebc861285a | /root/review03 | [退回](review/f36e9f7-QM-08.md) | 物理过程、测量与反例、对照与复演 |
| QO-01 | 19 | 638d671c14f6 | /root/review04 | [退回](review/f36e9f7-QO-01.md) | 直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| QO-02 | 19 | 44d601958628 | /root/review04 | [退回](review/f36e9f7-QO-02.md) | 直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| QO-03 | 19 | 1a4b9d13a44c | /root/review04 | [退回](review/f36e9f7-QO-03.md) | 直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| QO-04 | 19 | cef46c3831df | /root/review04 | [退回](review/f36e9f7-QO-04.md) | 装置与空间、直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| QO-05 | 19 | 4329d68c18a2 | /root/review04 | [退回](review/f36e9f7-QO-05.md) | 装置与空间、直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| QO-06 | 19 | f1c7e22815f9 | /root/review04 | [退回](review/f36e9f7-QO-06.md) | 装置与空间、物理过程、测量与反例、对照与复演 |
| QO-07 | 19 | 106fa53b08bb | /root/review04 | [退回](review/f36e9f7-QO-07.md) | 直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| QO-08 | 19 | bdb638399c57 | /root/review04 | [退回](review/f36e9f7-QO-08.md) | 直接操作、物理过程、对照与复演、清晰度与可达性 |
| REL-01 | 19 | 768998363979 | /root/review04 | [退回](review/f36e9f7-REL-01.md) | 直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| REL-02 | 19 | 811487aae551 | /root/review04 | [退回](review/f36e9f7-REL-02.md) | 装置与空间、直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| REL-03 | 19 | 1781d67154fe | /root/review04 | [退回](review/f36e9f7-REL-03.md) | 直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| REL-04 | 19 | e9a9bacc5a5a | /root/review04 | [退回](review/f36e9f7-REL-04.md) | 直接操作、物理过程、对照与复演、清晰度与可达性 |
| REL-05 | 19 | 3963e38a8d1e | /root/review04 | [退回](review/f36e9f7-REL-05.md) | 直接操作、测量与反例、对照与复演、清晰度与可达性 |
| REL-06 | 19 | 93ccfefb0fbe | /root/review04 | [退回](review/f36e9f7-REL-06.md) | 直接操作、物理过程、测量与反例、清晰度与可达性 |
| REL-07 | 19 | 1fec6ad6173d | /root/review04 | [退回](review/f36e9f7-REL-07.md) | 装置与空间、直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| REL-08 | 19 | 26041f2bef49 | /root/review04 | [退回](review/f36e9f7-REL-08.md) | 直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| MAT-01 | 19 | d9c8ec3a385d | /root/review04 | [退回](review/f36e9f7-MAT-01.md) | 装置与空间、直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| MAT-02 | 19 | e6861f43db38 | /root/review04 | [退回](review/f36e9f7-MAT-02.md) | 装置与空间、直接操作、物理过程、对照与复演、清晰度与可达性 |
| MAT-03 | 19 | 55aab1ef0be0 | /root/review04 | [退回](review/f36e9f7-MAT-03.md) | 直接操作、测量与反例、对照与复演、清晰度与可达性 |
| MAT-04 | 19 | 57d2ea8e341d | /root/review04 | [退回](review/f36e9f7-MAT-04.md) | 直接操作、测量与反例、对照与复演、清晰度与可达性 |
| MAT-05 | 19 | fd2598f4ee43 | /root/review04 | [退回](review/f36e9f7-MAT-05.md) | 直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| MAT-06 | 19 | ca55f337314f | /root/review04 | [退回](review/f36e9f7-MAT-06.md) | 装置与空间、直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| MAT-07 | 19 | fa9519e065a4 | /root/review04 | [退回](review/f36e9f7-MAT-07.md) | 直接操作、对照与复演、清晰度与可达性 |
| MAT-08 | 19 | ab782562d8ab | /root/review04 | [退回](review/f36e9f7-MAT-08.md) | 装置与空间、直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| HEP-01 | 19 | 1fd768ead2ad | /root/review02 | [退回](review/f36e9f7-HEP-01.md) | 装置与空间、直接操作、物理过程、测量与反例、清晰度与可达性 |
| HEP-02 | 19 | 67aa5e556b71 | /root/review02 | [退回](review/f36e9f7-HEP-02.md) | 装置与空间、直接操作、物理过程、测量与反例、清晰度与可达性 |
| HEP-03 | 19 | fa087e4a75f2 | /root/review02 | [退回](review/f36e9f7-HEP-03.md) | 直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| HEP-04 | 19 | b99d80e50485 | /root/review02 | [退回](review/f36e9f7-HEP-04.md) | 直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| HEP-05 | 19 | cea6904268d2 | /root/review02 | [退回](review/f36e9f7-HEP-05.md) | 装置与空间、直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| HEP-06 | 19 | 4a66f0f66fb8 | /root/review02 | [退回](review/f36e9f7-HEP-06.md) | 直接操作、测量与反例、清晰度与可达性 |
| HEP-07 | 19 | b750db3dc4ad | /root/review02 | [退回](review/f36e9f7-HEP-07.md) | 直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| HEP-08 | 19 | 826404e7aaa8 | /root/review02 | [退回](review/f36e9f7-HEP-08.md) | 装置与空间、直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| AST-01 | 19 | f46a29369677 | /root/review02 | [退回](review/f36e9f7-AST-01.md) | 装置与空间、直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| AST-02 | 19 | 4cf7d01aefd8 | /root/review02 | [退回](review/f36e9f7-AST-02.md) | 直接操作、物理过程、测量与反例、对照与复演、清晰度与可达性 |
| AST-03 | 19 | 74f972fbec81 | /root/review02 | [退回](review/f36e9f7-AST-03.md) | 直接操作、测量与反例、清晰度与可达性 |
| AST-04 | 19 | cc25d8f30321 | /root/review02 | [退回](review/f36e9f7-AST-04.md) | 装置与空间、直接操作、测量与反例、清晰度与可达性 |
| AST-05 | 19 | 85126496bc0c | /root/review02 | [退回](review/f36e9f7-AST-05.md) | 直接操作、物理过程、测量与反例、清晰度与可达性 |
| AST-06 | 19 | 1e664ca1c2af | /root/review02 | [退回](review/f36e9f7-AST-06.md) | 装置与空间、直接操作、测量与反例、清晰度与可达性 |
| AST-07 | 19 | 585bbcafe38b | /root/review02 | [退回](review/f36e9f7-AST-07.md) | 装置与空间、直接操作、测量与反例、对照与复演、清晰度与可达性 |
| AST-08 | 19 | bc36ffb222cf | /root/review02 | [退回](review/f36e9f7-AST-08.md) | 装置与空间、直接操作、对照与复演、清晰度与可达性 |

## 保留的对照和未测项

最初预审两题均退回。99e7e24 的[单摆](review/99e7e24-MEC-01.md)与[斜坡](review/99e7e24-MEC-03.md)复审均退回。各提交的独立原文保留在 review/，不可跨版累计。真实后端、多设备、控制器手感、舒适度、双眼融合和教师评价须独立留证。
