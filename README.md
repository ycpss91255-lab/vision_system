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

`e2e/` 是 e2e 檢查程式 `e2e_check`：訂閱命令列用 `--output` 指定的 pipeline 輸出（mask_comparison、object_geometry、object_pose、pose_comparison、mark_offset 其中幾個），呼叫排程器的 `Run` 服務（`pipeline_scheduler_msgs` v0.2.0-rc2）送出一次請求，只收集回應裡那個 `request_id` 的輸出，收齊後再和 `expected.toml` 比對。`e2e/core` 是純 Rust 的比對邏輯，不依賴 ROS（D9）；`e2e/ros` 負責訂閱和呼叫 `Run`。要收哪些輸出、各自的 topic 都從命令列傳入。

`e2e/prompt_publisher` 是通用的範例發布器，依名稱發布 `vision_interfaces/Prompt`，設定格式與用法見 [prompt_publisher README](e2e/prompt_publisher/README.md)。

`expected.toml` 每個輸出一段，每個欄位寫成 `{ value, tol }`，`value` 與 `tol` 都必須是有限數，`value` 為 `-1` 或 `tol` 為負數時會在載入時報錯，通過條件是 `|實際值 - value| <= tol`，陣列裡每個元素都要通過；未知的段落、欄位或鍵都算錯誤：

```toml
[mask_comparison]
centroid_distance = { value = 12.0, tol = 1.0 }

[pose_comparison]
distance = { value = 0.05, tol = 0.005 }
```

段落是 `mask_comparison`、`object_geometry`、`object_pose`、`pose_comparison`，欄位是該輸出摘要的數值欄位（不含 prompt 名稱）。單位：mask_comparison 是 pixel（NaN 或 -1 表示沒算），其他三個是相機座標系的公尺；pose_comparison 是量測值減目標值。

`mark_offset`（`vision_interfaces/MarkOffsetResult`）一則訊息就是一份摘要，寫法不同：

```toml
[mark_offset]
status = 0

[mark_offset.marks.mark_a]
dx = { value = 0.01, tol = 0.002 }
feature_col_px = { value = 320, tol = 4 }
```

- 只要設定 `mark_offset`，就必須填寫 `status`，即使只列出 `marks` 也一樣。`status` 必須是 0–255 的整數，與實際值不符時，錯誤訊息會附上 `reason`。
- `marks.<prompt_name>` 底下的欄位是 `dx`、`dy`、`dz`、`scale_m_per_px`、`feature_row_px`、`feature_col_px`，沿用 `{ value, tol }` 的規則。
- `marks.<prompt_name>` 底下沒有欄位時，只檢查這個 prompt_name 有沒有出現在收到的 `marks` 裡。
- 可以只寫 `status`。`[mark_offset]` 底下除了 `status` 和 `marks` 以外的鍵、超出範圍或不是整數的 `status` 都算解析錯誤。
- 檢查的 prompt_name 不在收到的 `marks` 裡算錯，同一個 prompt_name 只報一次；收到的 `marks` 裡同一個 prompt_name 出現多次、而 `expected.toml` 又檢查它，也算錯（不知道要比哪一筆）。訊息都會寫出 prompt_name 和欄位名稱。

比對規則：

- 請求編號由排程器產生，從 `Run` 回應的 `request_id` 取得，檢查程式不自己產生。編號是空字串直接判錯，因為沒有東西能把輸出綁到同一個請求。
- 某個輸出沒收到、帶的是別的請求編號（不再比對它的值）、或 `expected.toml` 有檢查它但陣列是空的，都算錯。
- 受檢欄位的實際值為 `-1` 或 `NaN` 時，視為未計算，不論容差多大都算錯。
- 比對核心可以指定這次要求哪些輸出：只有要求的輸出才檢查是否收到與請求編號，沒要求的輸出不檢查；`expected.toml` 檢查了某個輸出、這次卻沒要求它，算錯（檢查了沒要求的輸出）。`e2e_check` 把命令列 `--output` 指定的輸出當成這次要求的輸出。

呼叫 `Run` 的流程：

1. 只訂閱 `--output` 指定的 topic，等這些 topic 都有 publisher（`count_publishers` 大於 0）才往下走；逾時就回報錯誤並列出沒配對到的 topic，不送出請求。
2. 等 `--run-service` 指定的服務出現，再送出請求：`pipeline` 填 `--pipeline`，`outputs` 依命令列的順序填 `--output` 的名稱，`deadline_ms` 填 0，`params` 是空陣列。服務不存在或逾時沒回應，回報錯誤並帶出服務名稱。
3. 回應 `accepted == false` 時回報錯誤並帶出 `reason`；`accepted == true` 時，用回應的 `request_id` 收集輸出。

`outputs` 的名稱是 pipeline `config.toml` 裡 `[[output]].name` 的值，不是 topic 名稱，系統的 `config.toml` 必須用這些名稱定義 `[[output]]`（見 [vision_system#13](https://github.com/ycpss91255-lab/vision_system/issues/13) 的決定）。`--timeout-secs` 是整個流程共用的時限，包含配對、等服務、等回應和收集。

收集方式：指定的 topic 都用 reliable、volatile、keep last 10 的 QoS（處理階段之間的 node-spec QoS）；只收指定請求編號的訊息，其他編號的訊息一律忽略，即使它們已經收齊也不會回傳；同一個輸出只留第一則。逾時時回報指定的編號，列出它還缺的輸出和 topic；只收到其他編號時，指定的輸出都列為缺少。只等指定的輸出，沒指定的輸出不訂閱、不等待。

```text
e2e_check --expected <expected.toml> --timeout-secs <n>
  --pipeline <name> --run-service <service>
  --output <name>=<topic> [--output <name>=<topic> ...]
  [--ros-args ...]
```

每個選項都必填；`--output` 可以重複、至少給一個，`<name>` 是 `mask_comparison`、`object_geometry`、`object_pose`、`pose_comparison`、`mark_offset` 其中之一，例如 `--output mark_offset=/node_b/mark_offset`。名稱重複、不認得、缺少 `=<topic>`、topic 是空字串，或兩個 `--output` 指到同一個 topic，都算參數錯誤，訊息會點名 `--output` 和出錯的名稱或 topic。`--ros-args` 之後交給 ROS。結束碼：0 通過，1 有違規、逾時、請求被拒、服務不存在或 ROS 錯誤，2 參數或 `expected.toml` 錯誤。

測試一律在 Docker 內執行：結構測試用 `python:3.12-slim`（只用標準函式庫），e2e 檢查程式用 `e2e/Dockerfile` 建的映像。

| 指令 | 內容 |
|---|---|
| `just test` | CI gate：`test-structure` 加上 `test-e2e-check`，也就是包含 e2e 檢查程式的測試 |
| `just test-structure` | 結構測試：`versions/dev.env` 與 `.multi.toml` 的組成、鍵名、版本只寫在一個地方 |
| `just test-e2e-check` | e2e 檢查程式（`e2e/`，Rust＋rclrs）的單元與 ROS 整合測試，在 `e2e/Dockerfile` 的映像裡跑 |
| `just e2e` | 用 `example/` 合成資料驗證影像重播、範例發布及實際排程器的單步驟請求 |
| `just acceptance` | 端對端驗收（#3 的四個關卡）；multi_run#41／#42、vision_interfaces#1 與各模組映像到齊前會維持失敗 |

`just e2e` 依 `versions/dev.env` 的 `PIPELINE_SCHEDULER_TAG` 啟動排程器，並在另一個容器建置、執行本專案的工具。每次執行都有獨立的 Docker 網路，兩個容器共用 `ROS_DOMAIN_ID=42`，結束時清除容器、網路和臨時映像標籤。

1. 訂閱 `e2e_image_publisher` 重播的 `example/images/`，從首張影像到它再次出現算一輪，依寬度排序後核對張數、尺寸和編碼。
2. 訂閱 `prompt_publisher` 依 `example/prompts.toml` 發布的範例，核對名稱、影像與遮罩的尺寸和編碼，以及遮罩中 0 和 255 的像素數。兩個發布器的預期值都在 `example/expected.json`。
3. `e2e_check` 呼叫排程器的 `Run`。排程器依 `example/pipeline.toml` 指揮唯一的步驟 `e2e_stand_in`，替身依 `example/stand_in.toml` 發布結果。檢查程式依請求編號收取結果，與 `example/expected.toml` 比對。

檢查程式對每張重播影像、prompt 影像和遮罩收到的 ROS 訊息 `data` 計算 SHA-256，逐項印出「項目：實際雜湊／預期雜湊／0」。

`example/expected.json` 的 `sha256` 由合成 PNG 獨立計算。用 zlib 解壓 PNG 的 `IDAT`，確認每列的濾波類型都是 0，去掉每列開頭的濾波位元組。由上到下、由左到右讀取 8 位元灰階值 `v`。重播影像和 prompt 影像（`images/a.png`）依 `rgb8` 將每個像素展開為 `[v, v, v]`，遮罩（`mask.png`）依 `mono8` 保留單一位元組 `v`。將所有像素連續串接，以 `hashlib.sha256(data).hexdigest()` 取得小寫十六進位預期值。

每項列出「項目：實際值／預期值／容差」，精確比對的容差為 0。最後一行是 `E2E PASS` 或 `E2E FAIL`，失敗時結束碼非 0。

`versions/dev.env` 的值只有兩種：`0.0.0` 表示該模組尚未發版；否則填模組 repo 的 git tag 原文 `vX.Y.Z` 或 `vX.Y.Z-rcN`（與映像 tag 相同，帶 `v`）。`.multi.toml` 目前是草稿（vision_system#3），欄位格式待 multi_run#41 決定：

- `version` 填 `versions/*.env` 的鍵名，版本值只寫在 `versions/*.env`。
- 執行設定（GPU、/dev、privileged）待 multi_run#42 決定，目前不寫。
- 組成依 multi_run#40 的表格。seggpt-rs 目前一份實例，範例 A/B 要不要兩份待 pipeline_scheduler#2 決定；vision_preprocess 是否在第一版待確認（vision_system#1 與 #3 不一致）。
- uid 由 multi_run 產生，不手寫。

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
