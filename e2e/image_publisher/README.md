# e2e_image_publisher

把本機的 PNG 影像以固定頻率循環發布成 `sensor_msgs/Image`（rgb8），可選擇同步發布 `sensor_msgs/CameraInfo`。給迴歸測試當影像來源，不需要相機。

## 用法

```bash
ros2 run e2e_image_publisher e2e_image_publisher \
  --input frames/ \
  --topic /camera/image \
  --rate-hz 10 \
  --frame-id camera \
  --camera-info camera_info.yaml \
  --camera-info-topic /camera/camera_info
```

| 選項 | 必填 | 說明 |
|---|---|---|
| `--input` | 是 | 一個 PNG 檔或一個資料夾。資料夾時依檔名排序，資料夾裡每個項目都必須是 PNG 檔；子資料夾、FIFO 這類不是一般檔案的項目會報錯並點名。 |
| `--topic` | 是 | `sensor_msgs/Image` 的 topic。 |
| `--rate-hz` | 是 | 發布頻率，正的有限數。播完最後一張後從頭循環。 |
| `--frame-id` | 是 | 影像與 CameraInfo 的 `header.frame_id`。 |
| `--camera-info` | 否 | ROS 標準標定檔格式的 camera_info YAML。 |
| `--camera-info-topic` | 給了 `--camera-info` 時必填 | `sensor_msgs/CameraInfo` 的 topic，stamp 和影像相同。 |

- `header.stamp` 取 node 的時鐘。
- 發布落後超過一個週期時，不連發補進度：漏掉的發布時機直接丟掉，從當下重新排下一期；下一次仍發布序列中的下一張影像。
- QoS：best effort、volatile、keep last 5。
- 8 位元 PNG：RGBA 丟掉 alpha，灰階複製成三通道；16 位元 PNG 會報錯並點名檔案。
- 檔案不存在、不是 PNG、資料夾是空的，都會報錯並點名路徑。
- 權限不足這類讀檔 I/O 錯誤另外回報，點名路徑並帶出系統給的原因，不會說成找不到或不是 PNG。

## 資料

真實影像只放本機，不要加進 repo；測試與範例一律用合成資料。
