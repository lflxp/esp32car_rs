# BLE 电机控制功能实施计划

## 目标
为 ESP32-C3 小车添加 BLE 功能，允许手机通过蓝牙连接直接控制电机的7个动作。

## 当前项目状态
- 目标芯片: ESP32-C3
- 已有功能: DRV8833 电机驱动、SSD1306 显示、ESP-NOW 远程控制
- 内存: 72KB heap
- 依赖: esp-radio (已启用 wifi, esp-now)

## 实施步骤

### 步骤 1: 添加 BLE 依赖
修改 `Cargo.toml`，添加以下依赖：
```toml
bleps = { git = "https://github.com/bjoernQ/bleps", package = "bleps", branch = "main", features = [
    "macros",
    "async",
] }
```

启用 esp-radio 的 BLE 功能：
```toml
esp-radio = { version = "0.17.0", default-features = false, features = [
  "esp-alloc",
  "esp-now",
  "ble",           # 新增 BLE 功能
  "esp32c3",
  "unstable",
  "wifi",
] }
```

### 步骤 2: 创建 BLE 模块
创建 `src/ble.rs` 文件，实现：
- BLE 广播配置（设备名称: "ESP32-C3-Car"）
- GATT 服务定义（UUID: 自定义）
- 电机控制特征值（可读写）
- 7个动作命令处理

### 步骤 3: 定义 GATT 服务结构
```
服务 UUID: 0x180F (自定义服务)
├── 特征值: 电机控制 (UUID: 0x2A00)
│   ├── 属性: Read | Write
│   ├── 数据: 1字节 (0x00-0x06)
│   └── 描述: 控制电机动作
└── 特征值: 状态反馈 (UUID: 0x2A01)
    ├── 属性: Read | Notify
    ├── 数据: 1字节 (当前状态)
    └── 描述: 电机当前状态
```

### 步骤 4: 电机控制命令映射
| BLE 写入值 | 动作 | 说明 |
|-----------|------|------|
| 0x00 | 停止 | 立即停止 |
| 0x01 | 前进 | 前进1秒 |
| 0x02 | 后退 | 后退1秒 |
| 0x03 | 左转 | 左转1秒 |
| 0x04 | 右转 | 右转1秒 |
| 0x05 | 慢进 | 慢速前进1秒 |
| 0x06 | 慢退 | 慢速后退1秒 |

### 步骤 5: 修改 main.rs
- 初始化 BLE 控制器
- 启动 BLE 广播任务
- 处理 BLE 写入事件并调用电机控制

### 步骤 6: 处理 WiFi/BLE 共存
ESP32-C3 支持 WiFi + BLE 共存，需要：
- 使用 `esp_radio::init()` 初始化无线电
- 配置共存模式

### 步骤 7: 内存优化
BLE 需要额外内存，可能需要：
- 增加 heap 大小到 80KB+
- 优化其他模块内存使用

## 文件修改清单

| 文件 | 操作 | 说明 |
|------|------|------|
| Cargo.toml | 修改 | 添加 bleps 依赖，启用 BLE 功能 |
| src/lib.rs | 修改 | 添加 ble 模块 |
| src/ble.rs | 新建 | BLE 服务实现 |
| src/bin/main.rs | 修改 | 初始化 BLE，启动 BLE 任务 |

## 手机端使用方式
1. 下载 BLE 扫描 App（如 nRF Connect、LightBlue）
2. 扫描并连接 "ESP32-C3-Car" 设备
3. 找到电机控制服务
4. 写入 0x00-0x06 控制电机

## 预期效果
- 手机可扫描到 "ESP32-C3-Car" 设备
- 连接后可通过写入命令控制电机
- OLED 显示当前控制状态
- 与 ESP-NOW 控制共存

## 风险与注意事项
1. **内存限制**: BLE + WiFi + ESP-NOW 可能需要更多内存
2. **共存问题**: WiFi 和 BLE 共享无线电，需要正确配置
3. **连接稳定性**: 确保广播参数正确配置
