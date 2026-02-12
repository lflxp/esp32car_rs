# ESP32-S3 远程控制小车项目开发计划

## 项目概述

基于现有 ESP32-S3 嵌入式 Rust 项目,扩展开发一套完整的远程控制小车系统,支持 WiFi 连接、MQTT 远程控制、图像回传等功能。

**硬件组成:**
- **ESP32-S3**: 主控制器,负责运动控制、网络通信、MQTT处理
- **ESP32-CAM**: 图像采集模块,负责视频流回传
- **小车底盘**: 直流减速电机 + 驱动模块(L298N/TB6612)
- **电源**: 7.4V/12V锂电池 + 降压模块

---

## 一、系统架构设计

### 1.1 整体架构

```
┌─────────────────────────────────────────────────────────────────┐
│                        用户端 (PC/手机)                          │
│  ┌──────────────┐    ┌──────────────┐    ┌──────────────┐      │
│  │  Web控制界面  │    │  MQTT客户端  │    │  视频播放器   │      │
│  │  (Vue/React) │    │  (Python/JS) │    │  (VLC/H5)    │      │
│  └──────┬───────┘    └──────┬───────┘    └──────┬───────┘      │
└─────────┼──────────────────┼──────────────────┼────────────────┘
          │                  │                  │
          ▼                  ▼                  ▼
    ┌─────────────────────────────────────────────────────────────┐
    │                      MQTT Broker (EMQX/                     │
    │                      Mosquitto)                             │
    │                      端口: 1883                              │
    └─────────────────────────────────────────────────────────────┘
          │                                         ▲
          │                                         │
          ▼                                         │
┌─────────────────────┐                    ┌─────────────────────┐
│     ESP32-S3        │                    │     ESP32-CAM       │
│  ┌───────────────┐  │                    │  ┌───────────────┐  │
│  │  MQTT Client  │──┼────────────────────│──│  HTTP Server  │  │
│  └───────────────┘  │                    │  └───────────────┘  │
│  ┌───────────────┐  │                    │  ┌───────────────┐  │
│  │  Motion Ctrl  │  │                    │  │  Camera       │  │
│  │  (PWM/Motor)  │  │                    │  │  (OV2640)     │  │
│  └───────────────┘  │                    │  └───────────────┘  │
│  ┌───────────────┐  │                    │  ┌───────────────┐  │
│  │  OLED Display │  │                    │  │  WiFi STA     │  │
│  └───────────────┘  │                    │  └───────────────┘  │
└─────────────────────┘                    └─────────────────────┘
```

### 1.2 硬件连接图

```
ESP32-S3 GPIO分配:
┌────────────────────────────────────────────────┐
│  GPIO4   → LED指示灯                            │
│  GPIO9   → LEDC 呼吸灯 (保留)                    │
│  GPIO16  → LEDC 舵机 (保留,可用于摄像头云台)      │
│  GPIO17  → 备用LED (保留)                        │
│  GPIO39  → 按钮 DOWN (保留)                      │
│  GPIO40  → 按钮 UP (保留)                        │
│  GPIO41  → I2C SDA (OLED)                       │
│  GPIO42  → I2C SCL (OLED)                       │
│  GPIO48  → RGB LED (保留)                        │
│                                                 │
│  【新增电机控制GPIO】                             │
│  GPIO1   → 电机A IN1 (左电机方向)                 │
│  GPIO2   → 电机A IN2 (左电机方向)                 │
│  GPIO3   → 电机A ENA (左电机PWM速度)              │
│  GPIO5   → 电机B IN3 (右电机方向)                 │
│  GPIO6   → 电机B IN4 (右电机方向)                 │
│  GPIO7   → 电机B ENB (右电机PWM速度)              │
│                                                 │
│  GPIO8   → 蜂鸣器 (可选,用于状态提示)              │
│  GPIO10  → 超声波Trig (可选,用于避障)              │
│  GPIO11  → 超声波Echo (可选,用于避障)              │
└────────────────────────────────────────────────┘

电机驱动模块 (L298N/TB6612):
┌────────────────────────────────────────────────┐
│  ESP32-S3          电机驱动模块        电机      │
│  ─────────────────────────────────────────────  │
│  GPIO1  ───────→  IN1                          │
│  GPIO2  ───────→  IN2                          │
│  GPIO3  ───────→  ENA (PWM)  ───→ 左电机        │
│  GPIO5  ───────→  IN3                          │
│  GPIO6  ───────→  IN4                          │
│  GPIO7  ───────→  ENB (PWM)  ───→ 右电机        │
│                                                 │
│  电源:                                          │
│  7.4V/12V ─────→ VCC                           │
│  GND      ─────→ GND                           │
└────────────────────────────────────────────────┘

ESP32-CAM 模块:
┌────────────────────────────────────────────────┐
│  ESP32-CAM 单独供电,通过WiFi连接到同一网络        │
│  使用HTTP协议提供MJPEG视频流                      │
│  默认地址: http://<esp32-cam-ip>:81/stream       │
└────────────────────────────────────────────────┘
```

---

## 二、MQTT 通信协议设计

### 2.1 Topic 结构设计

```
esp32car/
├── control/                    # 控制指令 (QoS 1)
│   ├── cmd                    # 小车控制指令 (JSON)
│   └── camera                 # 摄像头控制指令 (JSON)
├── status/                     # 状态上报 (QoS 0)
│   ├── heartbeat              # 心跳包 (每5秒)
│   ├── battery                # 电池电量
│   ├── position               # 位置信息 (如有编码器)
│   └── error                  # 错误信息
├── config/                     # 配置 (QoS 1)
│   ├── set                    # 设置配置
│   └── get                    # 获取配置
└── log/                        # 日志 (QoS 0)
    └── info                   # 运行日志
```

### 2.2 消息格式定义

#### 控制指令 (esp32car/control/cmd)
```json
{
  "cmd": "move",
  "params": {
    "direction": "forward",    // forward/backward/left/right/stop
    "speed": 80,               // 0-255 PWM值
    "duration": 1000           // 持续时间(ms), 0表示持续
  },
  "timestamp": 1704067200
}
```

#### 速度控制 (esp32car/control/cmd)
```json
{
  "cmd": "speed",
  "params": {
    "left": 100,               // 左电机速度 0-255
    "right": 100               // 右电机速度 0-255
  },
  "timestamp": 1704067200
}
```

#### 摄像头控制 (esp32car/control/camera)
```json
{
  "cmd": "resolution",
  "params": {
    "value": "vga"             // qqvga/qvga/vga/svga/xga/sxga/uxga
  }
}
```

```json
{
  "cmd": "quality",
  "params": {
  "value": 10                 // 0-63, 越小质量越高
  }
}
```

#### 心跳包 (esp32car/status/heartbeat)
```json
{
  "device_id": "esp32car_001",
  "status": "online",
  "wifi_rssi": -65,
  "timestamp": 1704067200
}
```

#### 电池状态 (esp32car/status/battery)
```json
{
  "voltage": 7.8,
  "percentage": 85,
  "timestamp": 1704067200
}
```

---

## 三、软件架构设计

### 3.1 ESP32-S3 模块架构

```rust
// 项目结构
src/
├── bin/
│   └── main.rs              # 主程序入口
├── lib.rs                   # 库入口
├── display_manager.rs       # OLED显示管理 (已有)
├── wifi.rs                  # WiFi连接 (已有,需扩展)
├── mqtt_client.rs           # MQTT客户端 (新增)
├── motor_control.rs         # 电机控制 (新增)
├── command_handler.rs       # 指令处理 (新增)
├── haldemo.rs              # HAL演示 (已有)
├── ble.rs                  # 蓝牙 (已有,可选)
└── utils.rs                # 工具函数 (新增)
```

### 3.2 核心模块设计

#### 1. MotorControl - 电机控制模块
```rust
pub struct MotorControl {
    pwm: Ledc,
    left_motor: Motor,
    right_motor: Motor,
}

pub struct Motor {
    in1: Output<'static>,
    in2: Output<'static>,
    ena: LedcChannel,
}

impl MotorControl {
    pub fn new(ledc: Ledc, pins: MotorPins) -> Self;
    pub fn move_forward(&mut self, speed: u8);
    pub fn move_backward(&mut self, speed: u8);
    pub fn turn_left(&mut self, speed: u8);
    pub fn turn_right(&mut self, speed: u8);
    pub fn stop(&mut self);
    pub fn set_speed(&mut self, left: u8, right: u8);
}
```

#### 2. MqttClient - MQTT客户端模块
```rust
pub struct MqttClient {
    stack: &'static Stack,
    client_id: &'static str,
    subscribed_topics: Vec<&'static str, 8>,
}

impl MqttClient {
    pub async fn connect(&mut self, broker: &str, port: u16) -> Result<(), Error>;
    pub async fn subscribe(&mut self, topic: &str) -> Result<(), Error>;
    pub async fn publish(&mut self, topic: &str, payload: &[u8]) -> Result<(), Error>;
    pub async fn handle_message(&mut self) -> Option<Message>;
}
```

#### 3. CommandHandler - 指令处理模块
```rust
pub struct CommandHandler {
    motor: &'static mut MotorControl,
    display: &'static DisplayManager,
}

impl CommandHandler {
    pub fn handle(&mut self, cmd: &Command) -> Response;
    pub fn parse_json(json: &str) -> Result<Command, Error>;
}

pub enum Command {
    Move { direction: Direction, speed: u8, duration: u32 },
    Speed { left: u8, right: u8 },
    Stop,
    GetStatus,
}
```

---

## 四、开发任务分解

### Phase 1: 基础框架搭建 (Week 1)

#### Task 1.1: 硬件准备与测试
- [ ] 采购L298N/TB6612电机驱动模块
- [ ] 搭建小车底盘和电机连接
- [ ] 测试ESP32-CAM独立运行
- [ ] 验证电源系统稳定性

#### Task 1.2: 电机控制模块开发
- [ ] 创建 `src/motor_control.rs`
- [ ] 实现LEDC PWM配置 (频率: 5kHz-20kHz)
- [ ] 实现Motor结构体 (GPIO控制)
- [ ] 实现MotorControl主控制器
- [ ] 编写基础运动函数 (前进/后退/左转/右转/停止)
- [ ] 添加速度调节功能 (PWM占空比 0-255)
- [ ] 在 `main.rs` 中集成测试

**代码模板:**
```rust
// src/motor_control.rs
use esp_hal::ledc::{Ledc, Channel, Timer, PWMMode};
use esp_hal::gpio::Output;

pub struct Motor {
    in1: Output<'static>,
    in2: Output<'static>,
    ena: Channel<'static>,
}

impl Motor {
    pub fn new(in1: Output<'static>, in2: Output<'static>, ena: Channel<'static>) -> Self {
        Self { in1, in2, ena }
    }

    pub fn forward(&mut self, speed: u8) {
        self.in1.set_high();
        self.in2.set_low();
        self.ena.set_duty(speed as u32 * 100 / 255);
    }

    pub fn backward(&mut self, speed: u8) {
        self.in1.set_low();
        self.in2.set_high();
        self.ena.set_duty(speed as u32 * 100 / 255);
    }

    pub fn stop(&mut self) {
        self.in1.set_low();
        self.in2.set_low();
        self.ena.set_duty(0);
    }
}

pub struct MotorControl {
    left: Motor,
    right: Motor,
}

impl MotorControl {
    pub fn new(ledc: Ledc, left_pins: MotorPins, right_pins: MotorPins) -> Self {
        // 初始化PWM定时器和通道
        // 创建左右电机实例
    }

    pub fn move_forward(&mut self, speed: u8) {
        self.left.forward(speed);
        self.right.forward(speed);
    }

    pub fn turn_left(&mut self, speed: u8) {
        self.left.backward(speed / 2);
        self.right.forward(speed);
    }

    // ... 其他方法
}
```

#### Task 1.3: 指令解析模块
- [ ] 创建 `src/command_handler.rs`
- [ ] 定义 `Command` 枚举
- [ ] 实现JSON解析 (使用 `serde_json` 或手动解析)
- [ ] 实现指令验证和错误处理
- [ ] 编写单元测试

### Phase 2: MQTT通信实现 (Week 2)

#### Task 2.1: MQTT客户端重构
- [ ] 修复现有 `src/mqtt.rs` 模块
- [ ] 解决与 `smoltcp` 和 `embassy-net` 的兼容性问题
- [ ] 实现异步 MQTT 连接和订阅
- [ ] 添加断线重连机制
- [ ] 在OLED上显示MQTT连接状态

**依赖添加:**
```toml
[dependencies]
# MQTT客户端库选项1: rumqttc (推荐)
rumqttc = { version = "0.24", default-features = false }
# MQTT客户端库选项2: mqttrs (已存在,需修复)
mqttrs = "0.4"
# JSON解析
serde = { version = "1.0", default-features = false, features = ["derive"] }
serde-json-core = "0.6"
```

#### Task 2.2: 消息处理逻辑
- [ ] 实现订阅主题列表管理
- [ ] 创建消息路由表 (cmd → handler)
- [ ] 实现控制指令解析和执行
- [ ] 添加状态上报逻辑 (心跳、电量)
- [ ] 实现错误处理和日志记录

**示例代码:**
```rust
// src/mqtt_client.rs
#[embassy_executor::task]
pub async fn mqtt_task(
    stack: &'static Stack,
    motor: &'static mut MotorControl,
) {
    let mut client = MqttClient::new(stack, "esp32car_001");
    
    // 连接MQTT服务器
    loop {
        match client.connect("broker.hivemq.com", 1883).await {
            Ok(_) => {
                display_manager::update_display_content("MQTT Connected", 2, 0);
                break;
            }
            Err(e) => {
                println!("MQTT connect error: {:?}", e);
                Timer::after_secs(5).await;
            }
        }
    }
    
    // 订阅控制主题
    client.subscribe("esp32car/control/cmd").await.unwrap();
    client.subscribe("esp32car/control/camera").await.unwrap();
    
    // 消息处理循环
    loop {
        match client.handle_message().await {
            Some(msg) => {
                handle_command(msg, motor).await;
            }
            None => {
                // 发送心跳
                send_heartbeat(&mut client).await;
                Timer::after_secs(5).await;
            }
        }
    }
}
```

#### Task 2.3: WiFi和MQTT集成
- [ ] 重构 `src/wifi.rs` 创建可复用的网络栈
- [ ] 移除BLE相关代码 (节省内存)
- [ ] 实现WiFi连接状态回调
- [ ] 在 `main.rs` 中按序启动: WiFi → MQTT

### Phase 3: 图像回传集成 (Week 3)

#### Task 3.1: ESP32-CAM配置
- [ ] 烧录 ESP32-CAM 固件 (Arduino示例: CameraWebServer)
- [ ] 配置WiFi连接参数
- [ ] 测试MJPEG视频流 (地址: http://<ip>:81/stream)
- [ ] 记录ESP32-CAM的IP地址

**Arduino示例代码 (供参考):**
```cpp
// ESP32-CAM 固件配置
#include "esp_camera.h"
#include <WiFi.h>

const char* ssid = "YOUR_WIFI_SSID";
const char* password = "YOUR_WIFI_PASSWORD";

void setup() {
  Serial.begin(115200);
  
  // 摄像头配置 (OV2640)
  camera_config_t config;
  // ... 引脚配置
  
  esp_err_t err = esp_camera_init(&config);
  if (err != ESP_OK) {
    Serial.printf("Camera init failed");
    return;
  }
  
  WiFi.begin(ssid, password);
  while (WiFi.status() != WL_CONNECTED) {
    delay(500);
  }
  
  Serial.print("Camera Ready! Use 'http://");
  Serial.print(WiFi.localIP());
  Serial.println("' to connect");
  
  startCameraServer();
}
```

#### Task 3.2: 视频流地址管理
- [ ] 在ESP32-S3中存储ESP32-CAM的IP地址
- [ ] 实现IP地址上报功能 (通过MQTT)
- [ ] 添加摄像头状态检测 (心跳机制)

#### Task 3.3: 控制端集成
- [ ] 开发简单的Web控制界面
- [ ] 集成视频播放器 (H5 video标签或MJPEG stream)
- [ ] 添加控制按钮和状态显示

### Phase 4: 控制端开发 (Week 4)

#### Task 4.1: Python控制脚本
- [ ] 创建 `control_client/` 目录
- [ ] 开发 `mqtt_controller.py` (MQTT客户端)
- [ ] 开发 `video_receiver.py` (视频流接收)
- [ ] 开发 `main.py` (集成控制界面)
- [ ] 添加键盘控制支持 (WASD + 空格)

**示例代码:**
```python
# control_client/mqtt_controller.py
import paho.mqtt.client as mqtt
import json
import time

class CarController:
    def __init__(self, broker="broker.hivemq.com", port=1883):
        self.client = mqtt.Client()
        self.client.on_connect = self.on_connect
        self.client.on_message = self.on_message
        self.broker = broker
        self.port = port
        
    def connect(self):
        self.client.connect(self.broker, self.port, 60)
        self.client.loop_start()
        
    def move(self, direction, speed=100, duration=0):
        cmd = {
            "cmd": "move",
            "params": {
                "direction": direction,
                "speed": speed,
                "duration": duration
            },
            "timestamp": int(time.time())
        }
        self.client.publish("esp32car/control/cmd", json.dumps(cmd))
        
    def stop(self):
        self.move("stop", 0, 0)
```

#### Task 4.2: Web控制界面 (可选)
- [ ] 使用 Vue.js/React 创建Web界面
- [ ] 集成 MQTT over WebSocket
- [ ] 添加虚拟摇杆控制
- [ ] 显示视频流和状态信息

### Phase 5: 测试与优化 (Week 5)

#### Task 5.1: 功能测试
- [ ] 单元测试: 电机控制、指令解析
- [ ] 集成测试: WiFi → MQTT → 电机
- [ ] 端到端测试: 控制端 → ESP32 → 小车运动
- [ ] 压力测试: 高频指令处理

#### Task 5.2: 性能优化
- [ ] 优化MQTT消息频率 (避免过于频繁)
- [ ] 添加指令缓冲队列
- [ ] 优化电机响应速度
- [ ] 调整PWM频率减少噪音

#### Task 5.3: 异常处理
- [ ] WiFi断线自动重连
- [ ] MQTT断线自动重连
- [ ] 电机堵转保护
- [ ] 电池低电量警报
- [ ] 紧急停止功能

---

## 五、硬件清单

### 必备组件
| 组件 | 数量 | 参考价格 | 备注 |
|------|------|----------|------|
| ESP32-S3 DevKit | 1 | ¥35 | 主控制器 |
| ESP32-CAM | 1 | ¥25 | 图像采集 |
| 电机驱动模块 (L298N) | 1 | ¥12 | 或TB6612FNG |
| TT直流减速电机 | 4 | ¥20 | 带轮子 |
| 小车底盘 | 1 | ¥25 | 亚克力/金属 |
| 7.4V 18650电池组 | 1 | ¥40 | 带保护板 |
| 降压模块 (LM2596) | 1 | ¥5 | 7.4V→5V |
| OLED 0.96寸 | 1 | ¥12 | I2C 128x32 |
| 杜邦线 | 若干 | ¥10 | 公对母/母对母 |

### 可选组件
| 组件 | 数量 | 用途 |
|------|------|------|
| 超声波模块 (HC-SR04) | 1 | 避障功能 |
| 舵机 (SG90) | 1 | 摄像头云台 |
| 蜂鸣器 | 1 | 状态提示 |
| 编码器电机 | 2 | 精确测速 |
| 电压检测模块 | 1 | 电池监控 |

---

## 六、开发环境配置

### 6.1 硬件连接步骤

1. **电机驱动连接:**
   ```
   ESP32-S3 GPIO1  → L298N IN1
   ESP32-S3 GPIO2  → L298N IN2
   ESP32-S3 GPIO3  → L298N ENA (PWM)
   ESP32-S3 GPIO5  → L298N IN3
   ESP32-S3 GPIO6  → L298N IN4
   ESP32-S3 GPIO7  → L298N ENB (PWM)
   
   L298N OUT1/2    → 左电机
   L298N OUT3/4    → 右电机
   L298N +12V      → 电池正极 (7.4V/12V)
   L298N GND       → 电池负极 + ESP32 GND
   L298N +5V       → ESP32 5V (如L298N带稳压)
   ```

2. **电源连接:**
   ```
   电池 (7.4V)     → 降压模块输入
   降压模块输出5V  → ESP32 5V引脚
   降压模块输出5V  → 电机驱动 (如需要)
   GND             → 共地连接
   ```

3. **ESP32-CAM独立配置:**
   ```
   使用USB转TTL模块连接ESP32-CAM
   烧录CameraWebServer示例
   配置WiFi参数
   记录分配的IP地址
   ```

### 6.2 软件依赖

**Rust工具链:**
```bash
# 安装ESP工具链
cargo install espup --locked
espup install
. $HOME/export-esp.sh

# 添加目标平台
rustup target add xtensa-esp32s3-none-elf
```

**Python控制端:**
```bash
pip install paho-mqtt opencv-python pillow
```

---

## 七、关键代码片段

### 7.1 主程序流程 (main.rs)

```rust
#![no_std]
#![no_main]

use embassy_executor::Spawner;
use embassy_time::{Duration, Timer};
use esp_hal::clock::CpuClock;
use esp_hal::timer::timg::TimerGroup;
use esp_hal::gpio::{Level, Output, OutputConfig};
use esp_hal::ledc::Ledc;
use esp_hal::i2c::master::{Config, I2c};

use {esp_backtrace as _, esp_println as _};
extern crate alloc;

mod display_manager;
mod wifi;
mod mqtt_client;
mod motor_control;
mod command_handler;

use motor_control::MotorControl;

const SSID: &str = "your_wifi_ssid";
const PASSWORD: &str = "your_wifi_password";

#[esp_rtos::main]
async fn main(spawner: Spawner) -> ! {
    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);
    
    // 内存分配
    esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: 73744);
    esp_alloc::heap_allocator!(size: 64 * 1024);
    
    // 初始化定时器
    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0);
    
    // 初始化I2C和OLED
    let i2c = I2c::new(peripherals.I2C0, Config::default())
        .expect("Failed to initialize I2C")
        .with_sda(peripherals.GPIO41)
        .with_scl(peripherals.GPIO42)
        .into_async();
    
    spawner.spawn(display_manager::display_task(i2c)).unwrap();
    display_manager::update_display_content("ESP32-Car Init...", 0, 0);
    
    // 初始化LEDC用于电机PWM
    let ledc = Ledc::new(peripherals.LEDC);
    
    // 初始化电机GPIO
    let left_in1 = Output::new(peripherals.GPIO1, Level::Low, OutputConfig::default());
    let left_in2 = Output::new(peripherals.GPIO2, Level::Low, OutputConfig::default());
    let right_in1 = Output::new(peripherals.GPIO5, Level::Low, OutputConfig::default());
    let right_in2 = Output::new(peripherals.GPIO6, Level::Low, OutputConfig::default());
    
    // 创建电机控制器
    let motor = MotorControl::new(
        ledc,
        (left_in1, left_in2, peripherals.GPIO3),
        (right_in1, right_in2, peripherals.GPIO7),
    );
    
    display_manager::update_display_content("Motor OK", 1, 0);
    
    // 启动WiFi和MQTT任务
    spawner.spawn(wifi::wifi_task(SSID, PASSWORD, peripherals.WIFI)).unwrap();
    
    // 主循环
    loop {
        Timer::after(Duration::from_secs(10)).await;
    }
}
```

### 7.2 Cargo.toml 依赖

```toml
[package]
edition = "2024"
name = "esp32-car"
version = "0.1.0"

[[bin]]
name = "esp32-car"
path = "./src/bin/main.rs"

[dependencies]
# ESP32 HAL
esp-hal = { version = "1.0.0", features = ["defmt", "esp32s3", "unstable"] }
esp-rtos = { version = "0.2.0", features = ["embassy", "esp-alloc", "esp-radio", "esp32s3"] }
esp-bootloader-esp-idf = { version = "0.4.0", features = ["defmt", "esp32s3"] }

# 异步运行时
embassy-executor = { version = "0.9.1", features = ["defmt"] }
embassy-time = { version = "0.5.0", features = ["defmt"] }
embassy-sync = "0.7.2"
embassy-futures = "0.1.2"

# 网络协议栈
esp-radio = { version = "0.17.0", features = ["wifi", "esp-alloc", "esp32s3", "smoltcp"] }
smoltcp = { version = "0.12.0", features = ["proto-dhcpv4", "proto-ipv4", "socket-tcp", "socket-udp"] }
blocking-network-stack = { git = "https://gitee.com/lflxp/blocking-network-stack.git" }

# MQTT客户端 (使用rumqttc或mqttrs)
# rumqttc = { version = "0.24", default-features = false }

# 显示驱动
ssd1306 = "0.10.0"
embedded-graphics = "0.8.1"
embedded-hal = "1.0"

# JSON序列化
serde = { version = "1.0", default-features = false, features = ["derive"] }
serde-json-core = "0.6"

# 工具库
critical-section = "1.2.0"
static_cell = "2.1.1"
heapless = "0.8"

# 日志和调试
esp-alloc = { version = "0.9.0", features = ["defmt"] }
esp-backtrace = { version = "0.18.1", features = ["esp32s3", "panic-handler", "println"] }
esp-println = { version = "0.16.1", features = ["defmt-espflash", "esp32s3"] }

[profile.release]
opt-level = 's'
lto = 'fat'
codegen-units = 1
```

---

## 八、常见问题与解决方案

### Q1: 电机不转或转动无力
**原因:** PWM频率过低或电流不足
**解决:**
- 调整PWM频率到5-20kHz
- 检查电源电压和电流容量
- 确保GND共地

### Q2: MQTT连接不稳定
**原因:** 内存不足或网络延迟
**解决:**
- 增大堆内存分配
- 添加断线重连机制
- 使用QoS 0减少确认开销

### Q3: ESP32-CAM视频卡顿
**原因:** 带宽不足或分辨率过高
**解决:**
- 降低分辨率到VGA或QVGA
- 降低帧率到10-15fps
- 优化JPEG质量 (0-63)

### Q4: 控制延迟高
**原因:** MQTT消息处理延迟
**解决:**
- 使用本地MQTT broker (减少延迟)
- 优化指令处理优先级
- 减少不必要的日志输出

---

## 九、扩展功能建议

### 9.1 短期可添加 (1-2周)
- **超声波避障**: 集成HC-SR04, 自动停止或绕行
- **编码器测速**: 精确控制行驶距离
- **电池监测**: ADC采集电池电压,低电量警报
- **蜂鸣器提示**: 状态变化和错误提示

### 9.2 中期可添加 (1个月)
- **摄像头云台**: SG90舵机控制摄像头方向
- **路径记忆**: 记录和回放行驶路径
- **循迹功能**: 红外传感器实现黑线循迹
- **手机APP**: React Native/Flutter控制端

### 9.3 长期可添加 (3个月)
- **SLAM建图**: ESP32-S3 + 激光雷达
- **视觉识别**: OpenMV或边缘AI模块
- **自主导航**: 基于视觉的自主避障和导航
- **多车协同**: 多辆小车协同作业

---

## 十、里程碑与验收标准

### Milestone 1: 基础运动控制 (Week 1)
- [x] 电机驱动正常,可以前进/后退/转向
- [x] PWM调速功能正常 (0-255)
- [x] OLED显示电机状态
- [x] 代码提交到Git仓库

### Milestone 2: 网络与MQTT (Week 2)
- [x] WiFi连接稳定
- [x] MQTT连接到公共Broker
- [x] 可以通过MQTT发送控制指令
- [x] 心跳和状态上报正常

### Milestone 3: 完整控制系统 (Week 3)
- [x] ESP32-CAM视频流正常
- [x] Python控制端可以控制小车
- [x] 可以同时看视频和控制
- [x] 端到端延迟 < 500ms

### Milestone 4: 优化与文档 (Week 4)
- [x] 异常处理完善
- [x] 性能优化完成
- [x] 文档编写完成
- [x] 项目演示视频

---

## 附录: 参考资源

### 官方文档
- [ESP-IDF 编程指南](https://docs.espressif.com/projects/esp-idf/)
- [esp-hal 文档](https://docs.esp-rs.org/esp-hal/)
- [Embassy 文档](https://embassy.dev/)

### 示例代码
- [esp-rs/esp-hal examples](https://github.com/esp-rs/esp-hal/tree/main/examples)
- [ESP32-CAM Arduino示例](https://github.com/espressif/arduino-esp32/tree/master/libraries/ESP32/examples/Camera)

### MQTT Broker推荐
- **公共测试**: broker.hivemq.com, test.mosquitto.org
- **本地部署**: EMQX, Mosquitto
- **云服务**: 阿里云IoT, AWS IoT Core

---

## 项目进度跟踪

| 阶段 | 计划时间 | 实际完成 | 状态 |
|------|----------|----------|------|
| Phase 1: 基础框架 | Week 1 |  | ⬜ |
| Phase 2: MQTT通信 | Week 2 |  | ⬜ |
| Phase 3: 图像回传 | Week 3 |  | ⬜ |
| Phase 4: 控制端 | Week 4 |  | ⬜ |
| Phase 5: 测试优化 | Week 5 |  | ⬜ |

---

**文档版本**: v1.0  
**创建日期**: 2026-02-12  
**最后更新**: 2026-02-12  
**作者**: AI Assistant
