# GPIO 16 舵机控制说明

## 功能说明

GPIO 16 现已配置为**舵机控制引脚**，使用 **50Hz PWM 信号**。

## 硬件连接

```
ESP32-S3 GPIO 16 ──────→ 舵机信号线
ESP32-S3 GND      ──────→ 舵机 GND
外部电源正极      ──────→ 舵机电源（VCC）
外部电源负极      ──────→ GND（共地）
```

**重要：舵机通常需要独立的外部电源，不能直接从 ESP32-S3 的 3.3V 供电！**

## 工作原理

### PWM 信号规格

- **频率**：50 Hz（20ms 周期）
- **脉宽与角度的对应关系**：

| 角度 | 脉宽 | 占空比 | 代码设置 |
|------|------|-------|---------|
| 0° | 1.0 ms | 5% | `servo_channel.set_duty(5)` |
| 45° | 1.25 ms | 6.25% | `servo_channel.set_duty(6)` |
| 90° | 1.5 ms | 7.5% | `servo_channel.set_duty(8)` |
| 135° | 1.75 ms | 8.75% | `servo_channel.set_duty(9)` |
| 180° | 2.0 ms | 10% | `servo_channel.set_duty(10)` |

### 当前运行的程序逻辑

程序每个循环会：

1. **呼吸灯效果**（GPIO 18）
   - 0% → 100% 梯度（1000ms）
   - 100% → 0% 梯度（1000ms）

2. **舵机扫描**（GPIO 16）
   - 0° 停留 2 秒
   - 90° 停留 2 秒
   - 180° 停留 2 秒
   - 重复

## 代码位置

关键代码在 [src/bin/main.rs](src/bin/main.rs) 的 `led_breath_task()` 函数中：

```rust
// 配置舵机 PWM（50Hz）
let mut lstimer1 = ledc.timer::<LowSpeed>(timer::Number::Timer1);
lstimer1.configure(timer::config::Config {
    duty: timer::config::Duty::Duty13Bit,
    clock_source: timer::LSClockSource::APBClk,
    frequency: esp_hal::time::Rate::from_hz(50),
}).expect("Failed to configure timer 1");

// 配置 Channel 1 用于舵机
let mut servo_channel = ledc.channel(channel::Number::Channel1, servo_gpio);
servo_channel.configure(channel::config::Config {
    timer: &lstimer1,
    duty_pct: 8,
    drive_mode: DriveMode::PushPull,
}).expect("Failed to configure servo channel");

// 设置舵机角度
servo_channel.set_duty(5u8).ok();   // 0° 
servo_channel.set_duty(8u8).ok();   // 90°
servo_channel.set_duty(10u8).ok();  // 180°
```

## 修改舵机动作

### 方式 1：修改扫描角度

编辑 [src/bin/main.rs](src/bin/main.rs)，找到舵机扫描部分：

```rust
// 当前代码：0° → 90° → 180°
servo_channel.set_duty(5u8).ok();   // 改为其他值
Timer::after(Duration::from_millis(2000)).await;
```

改为你需要的角度：

```rust
// 示例：45° → 90° → 135°
servo_channel.set_duty(6u8).ok();   // 45°
Timer::after(Duration::from_millis(2000)).await;

servo_channel.set_duty(8u8).ok();   // 90°
Timer::after(Duration::from_millis(2000)).await;

servo_channel.set_duty(9u8).ok();   // 135°
Timer::after(Duration::from_millis(2000)).await;
```

### 方式 2：修改停留时间

改变 `Timer::after()` 的参数：

```rust
// 当前：停留 2000ms
Timer::after(Duration::from_millis(2000)).await;

// 改为 5 秒
Timer::after(Duration::from_millis(5000)).await;
```

### 方式 3：添加新的舵机动作

在循环中添加更多的角度设置：

```rust
loop {
    // ... 呼吸灯代码 ...
    
    // 快速摇动：0° ↔ 180°
    for _ in 0..5 {
        servo_channel.set_duty(5u8).ok();   // 0°
        Timer::after(Duration::from_millis(200)).await;
        servo_channel.set_duty(10u8).ok();  // 180°
        Timer::after(Duration::from_millis(200)).await;
    }
    
    // 暂停 1 秒
    Timer::after(Duration::from_millis(1000)).await;
}
```

## 编译和部署

修改代码后：

```bash
# 编译
cargo build --release

# 部署到 ESP32-S3
cargo run --release
```

## 故障排查

### 舵机不动作

- [ ] 检查电源连接（舵机需要独立电源）
- [ ] 检查 GPIO 16 是否连接到舵机
- [ ] 确认舵机电压为 5V 或 6V（取决于舵机型号）
- [ ] 检查 GND 是否共地

### 舵机抖动

- [ ] 降低 PWM 频率（改为 40Hz 试试）
- [ ] 增加外部电容稳压（舵机电源端并联 100μF 电容）
- [ ] 检查 GPIO 16 接线是否稳定

### 舵机转不到极限位置

- [ ] 尝试增加脉宽范围（0.5ms-2.5ms）
- [ ] 检查舵机是否有硬件限制
- [ ] 查阅舵机数据表获取准确的脉宽范围

## 可选的增强

### 线性插值（平滑转动）

```rust
// 从 0° 平滑转到 180°（2 秒内）
for duty in (5..=10).step_by(1) {
    servo_channel.set_duty(duty).ok();
    Timer::after(Duration::from_millis(250)).await;  // 步长 250ms
}
```

### 条件控制

```rust
// 根据某个条件控制舵机
if some_condition {
    servo_channel.set_duty(5u8).ok();   // 条件为真：转到 0°
} else {
    servo_channel.set_duty(10u8).ok();  // 条件为假：转到 180°
}
```

## 技术参考

- **LEDC 控制器**：ESP32-S3 的 PWM 模块
- **Timer 0**：用于呼吸灯（24 kHz）
- **Timer 1**：用于舵机（50 Hz）
- **Channel 0**：GPIO 18（呼吸灯）
- **Channel 1**：GPIO 16（舵机）

## 相关资源

- [ESP32-S3 LEDC 文档](https://docs.espressif.com/projects/esp-idf/en/latest/esp32s3/api-reference/peripherals/ledc.html)
- [舵机 PWM 标准](https://en.wikipedia.org/wiki/Servo_control)
- [esp-hal LEDC 示例](https://github.com/esp-rs/esp-hal/blob/main/examples/src/bin/ledc.rs)
