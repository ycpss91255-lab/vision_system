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
| `just test` | 結構測試：`versions/dev.env` 與 `.multi.toml` 的組成、鍵名、版本只寫在一個地方 |
| `just e2e` | 端對端驗收（#3 的四個關卡）；multi_run#41／#42、vision_interfaces#1 與各模組映像到齊前會維持失敗 |

`versions/dev.env` 的 `0.0.0` 表示該模組尚未發版。`.multi.toml` 目前是草稿，欄位格式待 multi_run#41 決定。

## 架構

```
相機 ─► vision_preprocess ─► vision_segmentation ─► 後端（seggpt…）─► vision_postprocess ─┬─► 2D 輸出
                                                                                       └─► vision_depth ─► 3D 輸出（相機座標系）
                     （由 pipeline_scheduler 依 config.toml 串接）
```

應用層：object_pose、pose_compare（D24）。視覺化：visualizer（D22）。對外介面：vision_interfaces（D23）。

## 狀態

佔位中，尚未實作。
