# 逐题独立视觉复审与返工记录

首次全量独审退回 **95/96**。此后有 **288** 题次重新送审并取得有效结论，其中 **281** 题次在上一批退回后复审。退回转通过 **61** 次，通过后再退回 **4** 次。

## 首批两题预审

预审与预审返工单列，均不并入下方全量批次。fc8d054 未封存图片索引，按两份清单摘要核对。99e7e24 按复审原文所引索引核对。

| 实验 | fc8d054 预审 | 99e7e24 复审 |
|---|---|---|
| MEC-01 | [退回](review/pre-fc8d054.md) review | [退回](review/99e7e24-MEC-01.md) review02 |
| MEC-03 | [退回](review/pre-fc8d054.md) review | [退回](review/99e7e24-MEC-03.md) review02 |

## 各全量批次

| 顺序 | 提交 | 有效独审 | 通过 | 退回 | 未审或缺证 | 已核对清单帧数 |
|---|---|---:|---:|---:|---:|---:|
| 1 | `f36e9f7` | 96/96 | 1 | 95 | 0 | 1835 |
| 2 | `23ccf10` | 96/96 | 5 | 91 | 0 | 2116 |
| 3 | `877afb7` | 96/96 | 1 | 95 | 0 | 2326 |
| 4 | `9689866` | 96/96 | 58 | 38 | 0 | 2582 |

按提交顺序逐题统计。重新送审次数为首次有效全量审查之后的有效复审次数，含保持通过的回归检查。退回后复审、转通过和再退回只比较相邻两批，遇到未审或缺证即中断。该表不推断修改次数或完整产品验收结果。

## 逐题记录

链接指向各席位原始审图记录，评审名省略 `/root/`。首次退回取所列全量批次中最早可核实的退回提交。

| 实验 | f36e9f7 | 23ccf10 | 877afb7 | 9689866 | 首次退回 | 重新送审 | 退回后复审 | 转通过 | 再退回 |
|---|---|---|---|---|---|---:|---:|---:|---:|
| MEC-01 | [退回](review/f36e9f7-MEC-01.md) review02 | [通过](review/23ccf10-MEC-01.md) review02 | [通过](review/877afb7-MEC-01.md) review02 | [通过](review/9689866-MEC-01.md) review02 | f36e9f7 | 3 | 1 | 1 | 0 |
| MEC-02 | [退回](review/f36e9f7-MEC-02.md) review02 | [退回](review/23ccf10-MEC-02.md) review02 | [退回](review/877afb7-MEC-02.md) review02 | [通过](review/9689866-MEC-02.md) review02 | f36e9f7 | 3 | 3 | 1 | 0 |
| MEC-03 | [通过](review/f36e9f7-MEC-03.md) review02 | [通过](review/23ccf10-MEC-03.md) review02 | [退回](review/877afb7-MEC-03.md) review02 | [通过](review/9689866-MEC-03.md) review02 | 877afb7 | 3 | 1 | 1 | 1 |
| MEC-04 | [退回](review/f36e9f7-MEC-04.md) review02 | [通过](review/23ccf10-MEC-04.md) review02 | [退回](review/877afb7-MEC-04.md) review02 | [通过](review/9689866-MEC-04.md) review02 | f36e9f7 | 3 | 2 | 2 | 1 |
| MEC-05 | [退回](review/f36e9f7-MEC-05.md) review02 | [退回](review/23ccf10-MEC-05.md) review02 | [退回](review/877afb7-MEC-05.md) review02 | [通过](review/9689866-MEC-05.md) review02 | f36e9f7 | 3 | 3 | 1 | 0 |
| MEC-06 | [退回](review/f36e9f7-MEC-06.md) review02 | [通过](review/23ccf10-MEC-06.md) review02 | [退回](review/877afb7-MEC-06.md) review02 | [通过](review/9689866-MEC-06.md) review02 | f36e9f7 | 3 | 2 | 2 | 1 |
| MEC-07 | [退回](review/f36e9f7-MEC-07.md) review02 | [退回](review/23ccf10-MEC-07.md) review02 | [退回](review/877afb7-MEC-07.md) review02 | [通过](review/9689866-MEC-07.md) review02 | f36e9f7 | 3 | 3 | 1 | 0 |
| MEC-08 | [退回](review/f36e9f7-MEC-08.md) review02 | [退回](review/23ccf10-MEC-08.md) review02 | [退回](review/877afb7-MEC-08.md) review02 | [通过](review/9689866-MEC-08.md) review02 | f36e9f7 | 3 | 3 | 1 | 0 |
| WAV-01 | [退回](review/f36e9f7-WAV-01.md) review03 | [退回](review/23ccf10-WAV-01.md) review03 | [退回](review/877afb7-WAV-01.md) review03 | [通过](review/9689866-WAV-01.md) review03 | f36e9f7 | 3 | 3 | 1 | 0 |
| WAV-02 | [退回](review/f36e9f7-WAV-02.md) review03 | [退回](review/23ccf10-WAV-02.md) review03 | [退回](review/877afb7-WAV-02.md) review03 | [通过](review/9689866-WAV-02.md) review03 | f36e9f7 | 3 | 3 | 1 | 0 |
| WAV-03 | [退回](review/f36e9f7-WAV-03.md) review03 | [退回](review/23ccf10-WAV-03.md) review03 | [退回](review/877afb7-WAV-03.md) review03 | [通过](review/9689866-WAV-03.md) review03 | f36e9f7 | 3 | 3 | 1 | 0 |
| WAV-04 | [退回](review/f36e9f7-WAV-04.md) review03 | [退回](review/23ccf10-WAV-04.md) review03 | [退回](review/877afb7-WAV-04.md) review03 | [通过](review/9689866-WAV-04.md) review03 | f36e9f7 | 3 | 3 | 1 | 0 |
| WAV-05 | [退回](review/f36e9f7-WAV-05.md) review03 | [退回](review/23ccf10-WAV-05.md) review03 | [退回](review/877afb7-WAV-05.md) review03 | [通过](review/9689866-WAV-05.md) review03 | f36e9f7 | 3 | 3 | 1 | 0 |
| WAV-06 | [退回](review/f36e9f7-WAV-06.md) review03 | [退回](review/23ccf10-WAV-06.md) review03 | [退回](review/877afb7-WAV-06.md) review03 | [通过](review/9689866-WAV-06.md) review03 | f36e9f7 | 3 | 3 | 1 | 0 |
| WAV-07 | [退回](review/f36e9f7-WAV-07.md) review03 | [退回](review/23ccf10-WAV-07.md) review03 | [退回](review/877afb7-WAV-07.md) review03 | [退回](review/9689866-WAV-07.md) review03 | f36e9f7 | 3 | 3 | 0 | 0 |
| WAV-08 | [退回](review/f36e9f7-WAV-08.md) review03 | [退回](review/23ccf10-WAV-08.md) review03 | [退回](review/877afb7-WAV-08.md) review03 | [退回](review/9689866-WAV-08.md) review03 | f36e9f7 | 3 | 3 | 0 | 0 |
| OPT-01 | [退回](review/f36e9f7-OPT-01.md) review03 | [退回](review/23ccf10-OPT-01.md) review03 | [退回](review/877afb7-OPT-01.md) review03 | [退回](review/9689866-OPT-01.md) review03 | f36e9f7 | 3 | 3 | 0 | 0 |
| OPT-02 | [退回](review/f36e9f7-OPT-02.md) review03 | [退回](review/23ccf10-OPT-02.md) review03 | [退回](review/877afb7-OPT-02.md) review03 | [通过](review/9689866-OPT-02.md) review03 | f36e9f7 | 3 | 3 | 1 | 0 |
| OPT-03 | [退回](review/f36e9f7-OPT-03.md) review03 | [退回](review/23ccf10-OPT-03.md) review03 | [退回](review/877afb7-OPT-03.md) review03 | [退回](review/9689866-OPT-03.md) review03 | f36e9f7 | 3 | 3 | 0 | 0 |
| OPT-04 | [退回](review/f36e9f7-OPT-04.md) review03 | [退回](review/23ccf10-OPT-04.md) review03 | [退回](review/877afb7-OPT-04.md) review03 | [退回](review/9689866-OPT-04.md) review03 | f36e9f7 | 3 | 3 | 0 | 0 |
| OPT-05 | [退回](review/f36e9f7-OPT-05.md) review03 | [退回](review/23ccf10-OPT-05.md) review03 | [退回](review/877afb7-OPT-05.md) review03 | [退回](review/9689866-OPT-05.md) review03 | f36e9f7 | 3 | 3 | 0 | 0 |
| OPT-06 | [退回](review/f36e9f7-OPT-06.md) review03 | [退回](review/23ccf10-OPT-06.md) review03 | [退回](review/877afb7-OPT-06.md) review03 | [通过](review/9689866-OPT-06.md) review03 | f36e9f7 | 3 | 3 | 1 | 0 |
| OPT-07 | [退回](review/f36e9f7-OPT-07.md) review03 | [退回](review/23ccf10-OPT-07.md) review03 | [退回](review/877afb7-OPT-07.md) review03 | [退回](review/9689866-OPT-07.md) review03 | f36e9f7 | 3 | 3 | 0 | 0 |
| OPT-08 | [退回](review/f36e9f7-OPT-08.md) review03 | [退回](review/23ccf10-OPT-08.md) review03 | [退回](review/877afb7-OPT-08.md) review03 | [退回](review/9689866-OPT-08.md) review03 | f36e9f7 | 3 | 3 | 0 | 0 |
| EM-01 | [退回](review/f36e9f7-EM-01.md) review04 | [退回](review/23ccf10-EM-01.md) review04 | [退回](review/877afb7-EM-01.md) review04 | [退回](review/9689866-EM-01.md) review04 | f36e9f7 | 3 | 3 | 0 | 0 |
| EM-02 | [退回](review/f36e9f7-EM-02.md) review04 | [退回](review/23ccf10-EM-02.md) review04 | [退回](review/877afb7-EM-02.md) review04 | [退回](review/9689866-EM-02.md) review04 | f36e9f7 | 3 | 3 | 0 | 0 |
| EM-03 | [退回](review/f36e9f7-EM-03.md) review04 | [退回](review/23ccf10-EM-03.md) review04 | [退回](review/877afb7-EM-03.md) review04 | [退回](review/9689866-EM-03.md) review04 | f36e9f7 | 3 | 3 | 0 | 0 |
| EM-04 | [退回](review/f36e9f7-EM-04.md) review04 | [退回](review/23ccf10-EM-04.md) review04 | [退回](review/877afb7-EM-04.md) review04 | [退回](review/9689866-EM-04.md) review04 | f36e9f7 | 3 | 3 | 0 | 0 |
| EM-05 | [退回](review/f36e9f7-EM-05.md) review04 | [退回](review/23ccf10-EM-05.md) review04 | [退回](review/877afb7-EM-05.md) review04 | [退回](review/9689866-EM-05.md) review04 | f36e9f7 | 3 | 3 | 0 | 0 |
| EM-06 | [退回](review/f36e9f7-EM-06.md) review04 | [退回](review/23ccf10-EM-06.md) review04 | [退回](review/877afb7-EM-06.md) review04 | [退回](review/9689866-EM-06.md) review04 | f36e9f7 | 3 | 3 | 0 | 0 |
| EM-07 | [退回](review/f36e9f7-EM-07.md) review04 | [退回](review/23ccf10-EM-07.md) review04 | [退回](review/877afb7-EM-07.md) review04 | [退回](review/9689866-EM-07.md) review04 | f36e9f7 | 3 | 3 | 0 | 0 |
| EM-08 | [退回](review/f36e9f7-EM-08.md) review04 | [退回](review/23ccf10-EM-08.md) review04 | [退回](review/877afb7-EM-08.md) review04 | [通过](review/9689866-EM-08.md) review04 | f36e9f7 | 3 | 3 | 1 | 0 |
| THM-01 | [退回](review/f36e9f7-THM-01.md) review03 | [退回](review/23ccf10-THM-01.md) review03 | [退回](review/877afb7-THM-01.md) review03 | [退回](review/9689866-THM-01.md) review03 | f36e9f7 | 3 | 3 | 0 | 0 |
| THM-02 | [退回](review/f36e9f7-THM-02.md) review03 | [退回](review/23ccf10-THM-02.md) review03 | [退回](review/877afb7-THM-02.md) review03 | [通过](review/9689866-THM-02.md) review03 | f36e9f7 | 3 | 3 | 1 | 0 |
| THM-03 | [退回](review/f36e9f7-THM-03.md) review03 | [退回](review/23ccf10-THM-03.md) review03 | [退回](review/877afb7-THM-03.md) review03 | [退回](review/9689866-THM-03.md) review03 | f36e9f7 | 3 | 3 | 0 | 0 |
| THM-04 | [退回](review/f36e9f7-THM-04.md) review03 | [退回](review/23ccf10-THM-04.md) review03 | [退回](review/877afb7-THM-04.md) review03 | [通过](review/9689866-THM-04.md) review03 | f36e9f7 | 3 | 3 | 1 | 0 |
| THM-05 | [退回](review/f36e9f7-THM-05.md) review03 | [退回](review/23ccf10-THM-05.md) review03 | [退回](review/877afb7-THM-05.md) review03 | [通过](review/9689866-THM-05.md) review03 | f36e9f7 | 3 | 3 | 1 | 0 |
| THM-06 | [退回](review/f36e9f7-THM-06.md) review03 | [退回](review/23ccf10-THM-06.md) review03 | [退回](review/877afb7-THM-06.md) review03 | [通过](review/9689866-THM-06.md) review03 | f36e9f7 | 3 | 3 | 1 | 0 |
| THM-07 | [退回](review/f36e9f7-THM-07.md) review03 | [退回](review/23ccf10-THM-07.md) review03 | [退回](review/877afb7-THM-07.md) review03 | [通过](review/9689866-THM-07.md) review03 | f36e9f7 | 3 | 3 | 1 | 0 |
| THM-08 | [退回](review/f36e9f7-THM-08.md) review03 | [退回](review/23ccf10-THM-08.md) review03 | [退回](review/877afb7-THM-08.md) review03 | [通过](review/9689866-THM-08.md) review03 | f36e9f7 | 3 | 3 | 1 | 0 |
| FLU-01 | [退回](review/f36e9f7-FLU-01.md) review03 | [退回](review/23ccf10-FLU-01.md) review03 | [退回](review/877afb7-FLU-01.md) review03 | [通过](review/9689866-FLU-01.md) review03 | f36e9f7 | 3 | 3 | 1 | 0 |
| FLU-02 | [退回](review/f36e9f7-FLU-02.md) review03 | [退回](review/23ccf10-FLU-02.md) review03 | [退回](review/877afb7-FLU-02.md) review03 | [通过](review/9689866-FLU-02.md) review03 | f36e9f7 | 3 | 3 | 1 | 0 |
| FLU-03 | [退回](review/f36e9f7-FLU-03.md) review03 | [退回](review/23ccf10-FLU-03.md) review03 | [退回](review/877afb7-FLU-03.md) review03 | [退回](review/9689866-FLU-03.md) review03 | f36e9f7 | 3 | 3 | 0 | 0 |
| FLU-04 | [退回](review/f36e9f7-FLU-04.md) review03 | [退回](review/23ccf10-FLU-04.md) review03 | [退回](review/877afb7-FLU-04.md) review03 | [退回](review/9689866-FLU-04.md) review03 | f36e9f7 | 3 | 3 | 0 | 0 |
| FLU-05 | [退回](review/f36e9f7-FLU-05.md) review03 | [退回](review/23ccf10-FLU-05.md) review03 | [退回](review/877afb7-FLU-05.md) review03 | [通过](review/9689866-FLU-05.md) review03 | f36e9f7 | 3 | 3 | 1 | 0 |
| FLU-06 | [退回](review/f36e9f7-FLU-06.md) review03 | [退回](review/23ccf10-FLU-06.md) review03 | [退回](review/877afb7-FLU-06.md) review03 | [通过](review/9689866-FLU-06.md) review03 | f36e9f7 | 3 | 3 | 1 | 0 |
| FLU-07 | [退回](review/f36e9f7-FLU-07.md) review03 | [退回](review/23ccf10-FLU-07.md) review03 | [退回](review/877afb7-FLU-07.md) review03 | [通过](review/9689866-FLU-07.md) review03 | f36e9f7 | 3 | 3 | 1 | 0 |
| FLU-08 | [退回](review/f36e9f7-FLU-08.md) review03 | [退回](review/23ccf10-FLU-08.md) review03 | [退回](review/877afb7-FLU-08.md) review03 | [退回](review/9689866-FLU-08.md) review03 | f36e9f7 | 3 | 3 | 0 | 0 |
| QM-01 | [退回](review/f36e9f7-QM-01.md) review03 | [退回](review/23ccf10-QM-01.md) review03 | [退回](review/877afb7-QM-01.md) review02 | [通过](review/9689866-QM-01.md) review02 | f36e9f7 | 3 | 3 | 1 | 0 |
| QM-02 | [退回](review/f36e9f7-QM-02.md) review03 | [退回](review/23ccf10-QM-02.md) review03 | [退回](review/877afb7-QM-02.md) review02 | [通过](review/9689866-QM-02.md) review02 | f36e9f7 | 3 | 3 | 1 | 0 |
| QM-03 | [退回](review/f36e9f7-QM-03.md) review03 | [退回](review/23ccf10-QM-03.md) review03 | [退回](review/877afb7-QM-03.md) review02 | [通过](review/9689866-QM-03.md) review02 | f36e9f7 | 3 | 3 | 1 | 0 |
| QM-04 | [退回](review/f36e9f7-QM-04.md) review03 | [退回](review/23ccf10-QM-04.md) review03 | [退回](review/877afb7-QM-04.md) review02 | [通过](review/9689866-QM-04.md) review02 | f36e9f7 | 3 | 3 | 1 | 0 |
| QM-05 | [退回](review/f36e9f7-QM-05.md) review03 | [退回](review/23ccf10-QM-05.md) review03 | [退回](review/877afb7-QM-05.md) review02 | [通过](review/9689866-QM-05.md) review02 | f36e9f7 | 3 | 3 | 1 | 0 |
| QM-06 | [退回](review/f36e9f7-QM-06.md) review03 | [退回](review/23ccf10-QM-06.md) review03 | [退回](review/877afb7-QM-06.md) review02 | [通过](review/9689866-QM-06.md) review02 | f36e9f7 | 3 | 3 | 1 | 0 |
| QM-07 | [退回](review/f36e9f7-QM-07.md) review03 | [退回](review/23ccf10-QM-07.md) review03 | [退回](review/877afb7-QM-07.md) review02 | [通过](review/9689866-QM-07.md) review02 | f36e9f7 | 3 | 3 | 1 | 0 |
| QM-08 | [退回](review/f36e9f7-QM-08.md) review03 | [通过](review/23ccf10-QM-08.md) review03 | [退回](review/877afb7-QM-08.md) review02 | [通过](review/9689866-QM-08.md) review02 | f36e9f7 | 3 | 2 | 2 | 1 |
| QO-01 | [退回](review/f36e9f7-QO-01.md) review04 | [退回](review/23ccf10-QO-01.md) review04 | [退回](review/877afb7-QO-01.md) review04 | [退回](review/9689866-QO-01.md) review04 | f36e9f7 | 3 | 3 | 0 | 0 |
| QO-02 | [退回](review/f36e9f7-QO-02.md) review04 | [退回](review/23ccf10-QO-02.md) review04 | [退回](review/877afb7-QO-02.md) review04 | [通过](review/9689866-QO-02.md) review04 | f36e9f7 | 3 | 3 | 1 | 0 |
| QO-03 | [退回](review/f36e9f7-QO-03.md) review04 | [退回](review/23ccf10-QO-03.md) review04 | [退回](review/877afb7-QO-03.md) review04 | [退回](review/9689866-QO-03.md) review04 | f36e9f7 | 3 | 3 | 0 | 0 |
| QO-04 | [退回](review/f36e9f7-QO-04.md) review04 | [退回](review/23ccf10-QO-04.md) review04 | [退回](review/877afb7-QO-04.md) review04 | [退回](review/9689866-QO-04.md) review04 | f36e9f7 | 3 | 3 | 0 | 0 |
| QO-05 | [退回](review/f36e9f7-QO-05.md) review04 | [退回](review/23ccf10-QO-05.md) review04 | [退回](review/877afb7-QO-05.md) review04 | [退回](review/9689866-QO-05.md) review04 | f36e9f7 | 3 | 3 | 0 | 0 |
| QO-06 | [退回](review/f36e9f7-QO-06.md) review04 | [退回](review/23ccf10-QO-06.md) review04 | [退回](review/877afb7-QO-06.md) review04 | [通过](review/9689866-QO-06.md) review04 | f36e9f7 | 3 | 3 | 1 | 0 |
| QO-07 | [退回](review/f36e9f7-QO-07.md) review04 | [退回](review/23ccf10-QO-07.md) review04 | [退回](review/877afb7-QO-07.md) review04 | [通过](review/9689866-QO-07.md) review04 | f36e9f7 | 3 | 3 | 1 | 0 |
| QO-08 | [退回](review/f36e9f7-QO-08.md) review04 | [退回](review/23ccf10-QO-08.md) review04 | [退回](review/877afb7-QO-08.md) review04 | [通过](review/9689866-QO-08.md) review04 | f36e9f7 | 3 | 3 | 1 | 0 |
| REL-01 | [退回](review/f36e9f7-REL-01.md) review04 | [退回](review/23ccf10-REL-01.md) review04 | [退回](review/877afb7-REL-01.md) review04 | [退回](review/9689866-REL-01.md) review04 | f36e9f7 | 3 | 3 | 0 | 0 |
| REL-02 | [退回](review/f36e9f7-REL-02.md) review04 | [退回](review/23ccf10-REL-02.md) review04 | [退回](review/877afb7-REL-02.md) review04 | [通过](review/9689866-REL-02.md) review04 | f36e9f7 | 3 | 3 | 1 | 0 |
| REL-03 | [退回](review/f36e9f7-REL-03.md) review04 | [退回](review/23ccf10-REL-03.md) review04 | [退回](review/877afb7-REL-03.md) review04 | [通过](review/9689866-REL-03.md) review04 | f36e9f7 | 3 | 3 | 1 | 0 |
| REL-04 | [退回](review/f36e9f7-REL-04.md) review04 | [退回](review/23ccf10-REL-04.md) review04 | [退回](review/877afb7-REL-04.md) review04 | [通过](review/9689866-REL-04.md) review04 | f36e9f7 | 3 | 3 | 1 | 0 |
| REL-05 | [退回](review/f36e9f7-REL-05.md) review04 | [退回](review/23ccf10-REL-05.md) review04 | [退回](review/877afb7-REL-05.md) review04 | [通过](review/9689866-REL-05.md) review04 | f36e9f7 | 3 | 3 | 1 | 0 |
| REL-06 | [退回](review/f36e9f7-REL-06.md) review04 | [退回](review/23ccf10-REL-06.md) review04 | [退回](review/877afb7-REL-06.md) review04 | [退回](review/9689866-REL-06.md) review04 | f36e9f7 | 3 | 3 | 0 | 0 |
| REL-07 | [退回](review/f36e9f7-REL-07.md) review04 | [退回](review/23ccf10-REL-07.md) review04 | [退回](review/877afb7-REL-07.md) review04 | [通过](review/9689866-REL-07.md) review04 | f36e9f7 | 3 | 3 | 1 | 0 |
| REL-08 | [退回](review/f36e9f7-REL-08.md) review04 | [退回](review/23ccf10-REL-08.md) review04 | [退回](review/877afb7-REL-08.md) review04 | [通过](review/9689866-REL-08.md) review04 | f36e9f7 | 3 | 3 | 1 | 0 |
| MAT-01 | [退回](review/f36e9f7-MAT-01.md) review04 | [退回](review/23ccf10-MAT-01.md) review04 | [退回](review/877afb7-MAT-01.md) review04 | [退回](review/9689866-MAT-01.md) review04 | f36e9f7 | 3 | 3 | 0 | 0 |
| MAT-02 | [退回](review/f36e9f7-MAT-02.md) review04 | [退回](review/23ccf10-MAT-02.md) review04 | [退回](review/877afb7-MAT-02.md) review04 | [通过](review/9689866-MAT-02.md) review04 | f36e9f7 | 3 | 3 | 1 | 0 |
| MAT-03 | [退回](review/f36e9f7-MAT-03.md) review04 | [退回](review/23ccf10-MAT-03.md) review04 | [退回](review/877afb7-MAT-03.md) review04 | [退回](review/9689866-MAT-03.md) review04 | f36e9f7 | 3 | 3 | 0 | 0 |
| MAT-04 | [退回](review/f36e9f7-MAT-04.md) review04 | [退回](review/23ccf10-MAT-04.md) review04 | [退回](review/877afb7-MAT-04.md) review04 | [通过](review/9689866-MAT-04.md) review04 | f36e9f7 | 3 | 3 | 1 | 0 |
| MAT-05 | [退回](review/f36e9f7-MAT-05.md) review04 | [退回](review/23ccf10-MAT-05.md) review04 | [退回](review/877afb7-MAT-05.md) review04 | [退回](review/9689866-MAT-05.md) review04 | f36e9f7 | 3 | 3 | 0 | 0 |
| MAT-06 | [退回](review/f36e9f7-MAT-06.md) review04 | [退回](review/23ccf10-MAT-06.md) review04 | [退回](review/877afb7-MAT-06.md) review04 | [退回](review/9689866-MAT-06.md) review04 | f36e9f7 | 3 | 3 | 0 | 0 |
| MAT-07 | [退回](review/f36e9f7-MAT-07.md) review04 | [退回](review/23ccf10-MAT-07.md) review04 | [退回](review/877afb7-MAT-07.md) review04 | [退回](review/9689866-MAT-07.md) review04 | f36e9f7 | 3 | 3 | 0 | 0 |
| MAT-08 | [退回](review/f36e9f7-MAT-08.md) review04 | [退回](review/23ccf10-MAT-08.md) review04 | [退回](review/877afb7-MAT-08.md) review04 | [退回](review/9689866-MAT-08.md) review04 | f36e9f7 | 3 | 3 | 0 | 0 |
| HEP-01 | [退回](review/f36e9f7-HEP-01.md) review02 | [退回](review/23ccf10-HEP-01.md) review02 | [退回](review/877afb7-HEP-01.md) review02 | [通过](review/9689866-HEP-01.md) review02 | f36e9f7 | 3 | 3 | 1 | 0 |
| HEP-02 | [退回](review/f36e9f7-HEP-02.md) review02 | [退回](review/23ccf10-HEP-02.md) review02 | [退回](review/877afb7-HEP-02.md) review02 | [通过](review/9689866-HEP-02.md) review02 | f36e9f7 | 3 | 3 | 1 | 0 |
| HEP-03 | [退回](review/f36e9f7-HEP-03.md) review02 | [退回](review/23ccf10-HEP-03.md) review02 | [退回](review/877afb7-HEP-03.md) review02 | [通过](review/9689866-HEP-03.md) review02 | f36e9f7 | 3 | 3 | 1 | 0 |
| HEP-04 | [退回](review/f36e9f7-HEP-04.md) review02 | [退回](review/23ccf10-HEP-04.md) review02 | [退回](review/877afb7-HEP-04.md) review02 | [退回](review/9689866-HEP-04.md) review02 | f36e9f7 | 3 | 3 | 0 | 0 |
| HEP-05 | [退回](review/f36e9f7-HEP-05.md) review02 | [退回](review/23ccf10-HEP-05.md) review02 | [退回](review/877afb7-HEP-05.md) review02 | [退回](review/9689866-HEP-05.md) review02 | f36e9f7 | 3 | 3 | 0 | 0 |
| HEP-06 | [退回](review/f36e9f7-HEP-06.md) review02 | [退回](review/23ccf10-HEP-06.md) review02 | [退回](review/877afb7-HEP-06.md) review02 | [通过](review/9689866-HEP-06.md) review02 | f36e9f7 | 3 | 3 | 1 | 0 |
| HEP-07 | [退回](review/f36e9f7-HEP-07.md) review02 | [退回](review/23ccf10-HEP-07.md) review02 | [退回](review/877afb7-HEP-07.md) review02 | [退回](review/9689866-HEP-07.md) review02 | f36e9f7 | 3 | 3 | 0 | 0 |
| HEP-08 | [退回](review/f36e9f7-HEP-08.md) review02 | [退回](review/23ccf10-HEP-08.md) review02 | [退回](review/877afb7-HEP-08.md) review02 | [通过](review/9689866-HEP-08.md) review02 | f36e9f7 | 3 | 3 | 1 | 0 |
| AST-01 | [退回](review/f36e9f7-AST-01.md) review02 | [退回](review/23ccf10-AST-01.md) review02 | [退回](review/877afb7-AST-01.md) review02 | [退回](review/9689866-AST-01.md) review02 | f36e9f7 | 3 | 3 | 0 | 0 |
| AST-02 | [退回](review/f36e9f7-AST-02.md) review02 | [退回](review/23ccf10-AST-02.md) review02 | [退回](review/877afb7-AST-02.md) review02 | [通过](review/9689866-AST-02.md) review02 | f36e9f7 | 3 | 3 | 1 | 0 |
| AST-03 | [退回](review/f36e9f7-AST-03.md) review02 | [退回](review/23ccf10-AST-03.md) review02 | [退回](review/877afb7-AST-03.md) review02 | [通过](review/9689866-AST-03.md) review02 | f36e9f7 | 3 | 3 | 1 | 0 |
| AST-04 | [退回](review/f36e9f7-AST-04.md) review02 | [退回](review/23ccf10-AST-04.md) review02 | [退回](review/877afb7-AST-04.md) review02 | [退回](review/9689866-AST-04.md) review02 | f36e9f7 | 3 | 3 | 0 | 0 |
| AST-05 | [退回](review/f36e9f7-AST-05.md) review02 | [退回](review/23ccf10-AST-05.md) review02 | [退回](review/877afb7-AST-05.md) review02 | [通过](review/9689866-AST-05.md) review02 | f36e9f7 | 3 | 3 | 1 | 0 |
| AST-06 | [退回](review/f36e9f7-AST-06.md) review02 | [退回](review/23ccf10-AST-06.md) review02 | [退回](review/877afb7-AST-06.md) review02 | [通过](review/9689866-AST-06.md) review02 | f36e9f7 | 3 | 3 | 1 | 0 |
| AST-07 | [退回](review/f36e9f7-AST-07.md) review02 | [退回](review/23ccf10-AST-07.md) review02 | [退回](review/877afb7-AST-07.md) review02 | [退回](review/9689866-AST-07.md) review02 | f36e9f7 | 3 | 3 | 0 | 0 |
| AST-08 | [退回](review/f36e9f7-AST-08.md) review02 | [退回](review/23ccf10-AST-08.md) review02 | [退回](review/877afb7-AST-08.md) review02 | [通过](review/9689866-AST-08.md) review02 | f36e9f7 | 3 | 3 | 1 | 0 |

## 缺证与未审

所选批次均有可核对的独审结论。

## 报告来源

对照本轮 events.jsonl 中已登记的报告摘要，逐项核对评审原文、索引、清单、实验编号、席位、六维结论与帧名。逐张检查本机原图存在及索引摘要格式，未重新计算 PNG 摘要。

- `dist/quality/q04/f36e9f7b91df9bd23bf1ab50a840265e5c817b99/first-full-review-final.json` 的 SHA-256 为 `24a7aedc5e1a7ed551d0d267859227d6d66bb7f0e9d1699edffa45a49c6f723d`，已与检查点核对。
- `dist/quality/q04/23ccf109748ca97b6c71e77e359ebafc333b8580/verified.json` 的 SHA-256 为 `7acbe629583bf2dccd313056a19ed592c385bdef649f5d86ae18d87f613e9ec1`，已与检查点核对。
- `dist/quality/q04/877afb75b3732f95952b6252f75a6f8c976cc1ce/verified.json` 的 SHA-256 为 `ef39b2925a5b76a9aad28a3148a49ad1fbc1d064428e297d0a3f7c9b8dd551b9`，已与检查点核对。
- `dist/quality/q04/968986684bf56be7720b0d00eea78e5634c92e52/verified.json` 的 SHA-256 为 `bec29a7323ed3e5c11e1b65eb22eb514eda1a47edd9860b94b2e50a793a04fd1`，已与检查点核对。
