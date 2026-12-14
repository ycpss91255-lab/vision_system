# prompt_publisher

通用的範例發布器：讀一份 TOML 設定，依名稱發布 `vision_interfaces/Prompt`。模組只認名稱，範例檔由這份設定指定（vision_system#26）。

## 用法

```text
prompt_publisher --config <prompts.toml> [--ros-args ...]
```

`--config` 必填；`--ros-args` 之後交給 ROS。啟動後每個範例發布一則 `Prompt`，之後保持運作，收到 SIGINT 或 SIGTERM 時以 0 結束。命令列、設定或檔案有錯時一則都不發布，印出錯誤並以 2 結束；ROS 初始化或發布失敗時以 1 結束。

## 設定格式

```toml
[[prompt]]
name = "mark_a"
image = "mark_a.png"
mask = "mark_a_mask.png"
topic = "/prompts/mark_a"
```

- 每個 `[[prompt]]` 都要有 `name`、`image`、`mask`、`topic`；至少要有一個 `[[prompt]]`，`name` 不可重複，兩個範例也不可共用同一個 `topic`（報錯時點名兩個範例）。共用 topic 照字面比對，`a` 和 `/a` 不會被當成同一個，因此設定檔建議一律寫絕對 topic 名稱。未知的鍵（不論在 `[[prompt]]` 裡或頂層）都算錯誤；設定檔本身的錯誤會點名設定檔路徑。
- `topic` 在載入時就檢查：可以是絕對（`/a/b`）、相對（`a/b`）或 `~/a` 形式；每一段只能用英文字母、數字和底線，且不能以數字開頭；不可有空白、連續或結尾的斜線，也不支援 `{}` 替換。任何一則的 topic 不合法，就一則都不發布，錯誤訊息點名範例和 topic。
- `image`、`mask` 是 PNG 路徑；相對路徑以設定檔所在的資料夾為基準。
- `image` 轉成 `rgb8`：RGBA 丟掉 alpha，灰階複製成三通道。
- `mask` 轉成 `mono8`：取第一個通道，≥ 128 算 255，其他算 0；一位元的 mask 一樣轉成 0／255。
- 影像或 mask 是 16 位元、檔案不存在、或兩者尺寸不一致時報錯，並點名檔案或範例名稱。
- `stamp` 用發布當下的系統時鐘，不支援 sim time（`use_sim_time` 不影響 stamp）。系統時間換算不成 ROS stamp（秒數超出 i32 或為負）時報錯並點名範例，以 1 結束，不會發布 stamp 為 0 的訊息；`image` 與 `mask` 的 `frame_id` 是空字串。

QoS 是 reliable、transient local、keep last 1，發布器先啟動、晚加入的訂閱者也收得到。

## 範例只放本機

真實範例只放本機，連同設定檔都不要 commit；測試只用合成影像。
