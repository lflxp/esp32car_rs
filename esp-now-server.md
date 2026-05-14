让我详细解释 ESP-NOW 广播开灯命令的工作原理：

---

## ESP-NOW 广播命令工作流程

### 架构图

```
┌─────────────────────────────────────────────────────────────────┐
│                    ESP-NOW 广播控制架构                          │
├─────────────────────────────────────────────────────────────────┤
│                                                                 │
│  ┌─────────────────┐                                          │
│  │   小智AI设备     │                                          │
│  │  (控制端/发送方) │                                          │
│  │                 │                                          │
│  │  MAC: E8:F6:0A  │                                          │
│  │  说"广播开灯"    │                                          │
│  └────────┬────────┘                                          │
│           │                                                     │
│           │ ESP-NOW 广播                                        │
│           │ 目标: FF:FF:FF:FF:FF:FF                             │
│           │ 数据: {type:0x01, device:0x01, action:0x01}        │
│           │                                                     │
│     ┌─────┴─────┐                                               │
│     │           │                                               │
│     ▼           ▼                                               │
│  ┌─────────────────┐    ┌─────────────────┐                    │
│  │   ESP32 设备A   │    │   ESP32 设备B   │                    │
│  │  (被控端/接收方) │    │  (被控端/接收方) │                    │
│  │                 │    │                 │                    │
│  │  收到广播消息    │    │  收到广播消息    │                    │
│  │  → 控制GPIO 18  │    │  → 控制GPIO 18  │                    │
│  │  → LED亮        │    │  → LED亮        │                    │
│  └─────────────────┘    └─────────────────┘                    │
│                                                                 │
└─────────────────────────────────────────────────────────────────┘
```

---

## 传输内容

### 消息结构（4字节）

```cpp
struct EspNowMessage {
    uint8_t type;      // 消息类型: 0x01 = LED控制
    uint8_t device;    // 设备类型: 0x01 = LED
    uint8_t action;    // 动作: 0x00 = OFF, 0x01 = ON
    uint8_t reserved;  // 保留字段
};
```

### 广播开灯消息

| 字段 | 值 | 说明 |
|------|-----|------|
| type | `0x01` | LED控制消息 |
| device | `0x01` | LED设备 |
| action | `0x01` | 开灯 |
| reserved | `0x00` | 保留 |

### 广播关灯消息

| 字段 | 值 | 说明 |
|------|-----|------|
| type | `0x01` | LED控制消息 |
| device | `0x01` | LED设备 |
| action | `0x00` | 关灯 |
| reserved | `0x00` | 保留 |

---

## 被控设备如何控制 GPIO

### 接收处理流程

```cpp
// esp_now_controller.cc 中的接收处理
void EspNowController::HandleReceivedData(const uint8_t* mac_addr, const uint8_t* data, int len) {
    EspNowMessage* msg = (EspNowMessage*)data;

    if (msg->type == 0x01 && msg->device == 0x01) {  // LED控制消息
        bool on = (msg->action == 0x01);  // 0x01 = ON, 0x00 = OFF
        
        // 控制 GPIO
        if (led_gpio_ != GPIO_NUM_NC) {
            gpio_set_level(led_gpio_, on ? 1 : 0);  // 设置GPIO电平
        }
    }
}
```

### GPIO 配置

在初始化时设置 LED GPIO：

```cpp
// 在 Application::HandleNetworkConnectedEvent() 中
esp_now.SetLedGpio(LAMP_GPIO);  // LAMP_GPIO = GPIO_NUM_18
```

---

## 如何让另一个 ESP32 作为被控设备

### Arduino 示例代码（被控端）

```cpp
#include <esp_now.h>
#include <WiFi.h>
#include <driver/gpio.h>

#define LED_GPIO 18  // LED连接的GPIO

// 消息结构（必须与发送方一致）
typedef struct {
    uint8_t type;
    uint8_t device;
    uint8_t action;
    uint8_t reserved;
} EspNowMessage;

// 接收回调
void OnDataRecv(const esp_now_recv_info_t* recv_info, const uint8_t* data, int len) {
    if (len < sizeof(EspNowMessage)) return;
    
    EspNowMessage* msg = (EspNowMessage*)data;
    
    if (msg->type == 0x01 && msg->device == 0x01) {
        bool on = (msg->action == 0x01);
        gpio_set_level(LED_GPIO, on ? 1 : 0);
        Serial.printf("LED %s\n", on ? "ON" : "OFF");
    }
}

void setup() {
    Serial.begin(115200);
    
    // 配置LED GPIO
    gpio_config_t config = {
        .pin_bit_mask = (1ULL << LED_GPIO),
        .mode = GPIO_MODE_OUTPUT,
    };
    gpio_config(&config);
    gpio_set_level(LED_GPIO, 0);
    
    // 初始化WiFi和ESP-NOW
    WiFi.mode(WIFI_STA);
    esp_now_init();
    esp_now_register_recv_cb(OnDataRecv);
    
    Serial.println("ESP-NOW LED Receiver Ready");
    Serial.printf("MAC: %s\n", WiFi.macAddress().c_str());
}

void loop() {
    // 不需要做任何事情，等待接收消息
}
```

---

## 关键点总结

| 问题 | 答案 |
|------|------|
| **广播目标** | `FF:FF:FF:FF:FF:FF`（所有设备） |
| **传输内容** | 4字节：`{type, device, action, reserved}` |
| **被控设备接收** | 通过 `esp_now_register_recv_cb` 注册接收回调 |
| **GPIO 控制** | 接收消息后调用 `gpio_set_level(led_gpio, on ? 1 : 0)` |
| **LED GPIO** | 由 `SetLedGpio()` 设置，小智设备默认是 GPIO_18 |

---

## 自定义被控设备的 GPIO

如果想让被控设备使用不同的 GPIO：

```cpp
// 被控设备代码
#define MY_LED_GPIO 5  // 使用GPIO 5

void setup() {
    // 配置GPIO
    gpio_config_t config = {
        .pin_bit_mask = (1ULL << MY_LED_GPIO),
        .mode = GPIO_MODE_OUTPUT,
    };
    gpio_config(&config);
    
    // ... ESP-NOW初始化
}

void OnDataRecv(...) {
    // ...
    gpio_set_level(MY_LED_GPIO, on ? 1 : 0);  // 控制你的GPIO
}
```

---

## 扩展：点对点控制（指定设备）

如果想控制特定设备而不是广播：

```cpp
// 发送到指定MAC地址
uint8_t target_mac[] = {0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF};
esp_now.SendLedCommand(target_mac, true);  // 只控制这个设备
```
          
已完成呼吸灯、多机（舵机）、RGB LED 的 ESP-NOW 控制功能扩展！编译成功。

## 完成的功能

### 1. 呼吸灯控制（GPIO9）
- 使用 LEDC 硬件 PWM 实现
- 支持亮度渐变效果（0-100%）
- 消息类型：`MSG_TYPE_BREATH_CONTROL (0x04)`

### 2. 舵机控制（GPIO17）
- 使用 LEDC 硬件 PWM（50Hz）
- 支持 0-180 度角度控制
- 消息类型：`MSG_TYPE_SERVO_CONTROL (0x02)`

### 3. RGB LED 控制（GPIO48）
- 使用 RMT 外设驱动 WS2812
- 支持预设颜色（红、绿、蓝、黄、品红、青、白等）
- 消息类型：`MSG_TYPE_RGB_CONTROL (0x03)`

## ESP-NOW 消息格式

```rust
struct EspNowMessage {
    msg_type: u8,    // 消息类型
    device: u8,      // 设备类型
    action: u8,      // 动作/参数
    reserved: u8,    // 保留
}
```

### 控制示例

| 功能 | msg_type | action 值 |
|------|----------|-----------|
| LED 开 | 0x01 | 0x01 |
| LED 关 | 0x01 | 0x00 |
| 舵机角度 | 0x02 | 0-180 |
| RGB 颜色 | 0x03 | 颜色代码 |
| 呼吸灯亮度 | 0x04 | 0-100 |

### RGB 颜色代码

| 代码 | 颜色 |
|------|------|
| 0x00 | 关闭 |
| 0x01 | 红色 |
| 0x02 | 绿色 |
| 0x03 | 蓝色 |
| 0x04 | 黄色 |
| 0x05 | 品红 |
| 0x06 | 青色 |
| 0x07 | 白色 |

修改的文件：
- [esp_now.rs](file:///Users/lixueping/gopath/src/gitee.com/lflxp/embedhal-study/src/esp_now.rs) - 添加了呼吸灯、RGB LED、舵机控制任务
- [main.rs](file:///Users/lixueping/gopath/src/gitee.com/lflxp/embedhal-study/src/bin/main.rs) - 启动新的 ESP-NOW 控制任务

我来帮你在小智设备端新增三种语音控制命令，通过ESP-NOW广播发送控制消息。
        
          
已完成所有修改！

---

## 修改总结

### 新增语音命令

| 拼音 | 中文 | 动作 | 消息类型 |
|------|------|------|---------|
| `duo ji zhong wei` | 舵机中位 | ESP-NOW 广播舵机90度 | `0x02` |
| `hong deng` | 红灯 | ESP-NOW 广播RGB红色 | `0x03` |
| `lv deng` | 绿灯 | ESP-NOW 广播RGB绿色 | `0x03` |
| `lan deng` | 蓝灯 | ESP-NOW 广播RGB蓝色 | `0x03` |
| `guan bi cai deng` | 关闭彩灯 | ESP-NOW 广播RGB关闭 | `0x03` |
| `da kai hu xi deng` | 打开呼吸灯 | ESP-NOW 广播呼吸灯开 | `0x04` |
| `guan bi hu xi deng` | 关闭呼吸灯 | ESP-NOW 广播呼吸灯关 | `0x04` |

---

### 消息格式（4字节）

```
┌─────────────────────────────────────────────────────────────────┐
│                    ESP-NOW 消息格式                              │
├─────────────────────────────────────────────────────────────────┤
│                                                                 │
│  字节0: type (消息类型)                                          │
│    0x01 = LED控制                                               │
│    0x02 = 舵机控制                                              │
│    0x03 = RGB LED控制                                           │
│    0x04 = 呼吸灯控制                                            │
│                                                                 │
│  字节1: device (设备类型)                                        │
│    0x01 = LED                                                   │
│    0x02 = 舵机                                                  │
│    0x03 = RGB LED                                               │
│    0x04 = 呼吸灯                                                │
│                                                                 │
│  字节2: action (动作/参数)                                       │
│    LED: 0x00=OFF, 0x01=ON                                       │
│    舵机: 0-180 (角度)                                           │
│    RGB: 0x00=OFF, 0x01=红, 0x02=绿, 0x03=蓝...                  │
│    呼吸灯: 0-100 (亮度百分比)                                    │
│                                                                 │
│  字节3: reserved (保留)                                          │
│                                                                 │
└─────────────────────────────────────────────────────────────────┘
```

---

### 修改文件列表

| 文件 | 修改内容 |
|------|---------|
| [esp_now_controller.h](file:///Users/lixueping/gopath/src/github.com/78/xiaozhi-esp32/main/boards/common/esp_now_controller.h) | 添加新消息类型和发送方法 |
| [esp_now_controller.cc](file:///Users/lixueping/gopath/src/github.com/78/xiaozhi-esp32/main/boards/common/esp_now_controller.cc) | 实现舵机/RGB/呼吸灯广播方法 |
| [Kconfig.projbuild](file:///Users/lixueping/gopath/src/github.com/78/xiaozhi-esp32/main/Kconfig.projbuild) | 添加新语音命令配置选项 |
| [build_default_assets.py](file:///Users/lixueping/gopath/src/github.com/78/xiaozhi-esp32/scripts/build_default_assets.py) | 解析并生成新命令 |
| [application.cc](file:///Users/lixueping/gopath/src/github.com/78/xiaozhi-esp32/main/application.cc) | 添加新命令处理逻辑 |
| [sdkconfig](file:///Users/lixueping/gopath/src/github.com/78/xiaozhi-esp32/sdkconfig) | 添加新命令配置 |

---

## 编译测试

```bash
idf.py build flash monitor
```

---

## 预期日志

启动后应该看到 12 个语音命令：

```
12 active speech commands:
Command 1: xiao tu dou
Command 2: da kai deng
Command 3: guan bi deng
Command 4: guang bo kai deng
Command 5: guang bo guan deng
Command 6: duo ji zhong wei
Command 7: hong deng
Command 8: lv deng
Command 9: lan deng
Command 10: guan bi cai deng
Command 11: da kai hu xi deng
Command 12: guan bi hu xi deng
```