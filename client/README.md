# Unity 客户端（DeepMir）

## 建议版本

- Unity **2022.3 LTS** 或 **6000.x LTS**
- 渲染：URP（可选）

## 创建步骤

1. 用 Unity Hub 新建 3D（URP）项目，名字：`DeepMirClient`
2. 把工程放在：`client/DeepMirClient/`
3. 后续会在此目录加入：
   - `Assets/Scripts/Net/` 协议与 UDP
   - `Assets/Scripts/Prediction/` 预测与和解
   - `Assets/Scenes/Arena.unity` 最小对战场

## 第一阶段客户端要做的事

1. UDP 连接 `127.0.0.1:7777`
2. 发送 Hello / Input / Ping
3. 接收 Snapshot，驱动两个胶囊体（自己 / 对手）
4. 本地预测移动与普攻，再按 Snapshot 纠正

> 注意：不要把 `Library/`、`Temp/` 提交进 Git（已在根目录 `.gitignore` 忽略）。
