# vision_system

vision 系統的**組裝 repo**：只描述系統由哪些模組組成，以及每個模組用哪個映像版本，不放程式碼。架構決策見 [vision_system#1](https://github.com/ycpss91255-lab/vision_system/issues/1)。

## 組成

| 檔案 | 內容 |
|---|---|
| `.multi.toml` | 系統由哪些模組組成，由 [multi_run](https://github.com/ycpss91255-lab/multi_run) 啟動（D7、D33） |
| `versions/*.env` | 各模組的映像版本，沿用 system_repo_template 的做法 |

部署機器只需要 just、docker 和 git，不需要各模組的原始碼。這部分需要 multi_run 支援，見 multi_run#40、#41、#42。

## 系統層級的驗證

整個系統的端對端驗證放在這裡；各模組只驗證自己的輸入與輸出（D18）。

測試一律在 Docker 內執行（`python:3.12-slim`，只用標準函式庫）：

| 指令 | 內容 |
|---|---|
| `just test` | CI gate：`test-structure` 加上 `test-e2e-check` |
| `just test-structure` | 結構測試：`versions/dev.env` 與 `.multi.toml` 的組成、鍵名、版本只寫在一個地方 |
| `just test-e2e-check` | e2e 檢查程式（`e2e/`，Rust＋rclrs）的單元與 ROS 整合測試，在 `e2e/Dockerfile` 的映像裡跑 |
| `just e2e` | 端對端驗收（#3 的四個關卡）；multi_run#41／#42、vision_interfaces#1 與各模組映像到齊前會維持失敗 |

`versions/dev.env` 的 `0.0.0` 表示該模組尚未發版。`.multi.toml` 目前是草稿，欄位格式待 multi_run#41 決定。

## 架構

第一版資料流（[vision_system#1](https://github.com/ycpss91255-lab/vision_system/issues/1) D34、D36～D44）：

```
realsense_ros2 ─► 彩色影像、對齊後的深度、相機內參（同一幀）
                       │
請求（兩組範例圖＋範例 mask）── 持續運行時沿用最近一次的範例
                       │
pipeline_scheduler ─┬─► seggpt-rs（範例 A）─► vision_segmentation（confidence gate）─┐
                    └─► seggpt-rs（範例 B）─► vision_segmentation（confidence gate）─┤
                                                                                   ├─► mask_compare ─► 2D 輸出（相差幾 pixel）
                                                                                   └─► vision_depth ─► object_pose ─► pose_compare ─► 3D 輸出
```

- `pipeline_scheduler` 依 `config.toml` 設定接線並指揮各步驟；資料直接在模組之間傳，不經過排程器（D44）。
- 所有輸出帶同一個請求編號（D14）。
- 分割後端是 [seggpt-rs](https://github.com/ycpss91255-lab/seggpt-rs)（D42）；`vision_segmentation` 第一版只有 confidence gate（D36）。
- 應用層：mask_compare、object_pose、pose_compare（D24、D41）。視覺化：visualizer 訂閱輸出來畫，不是 pipeline 的步驟（D22、D43、D51）。對外介面：vision_interfaces（D23）。

## 狀態

佔位中，尚未實作。
