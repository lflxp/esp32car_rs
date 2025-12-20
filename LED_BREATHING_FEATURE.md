# LED 呼吸灯效果功能说明

## 功能介绍

本项目新增了 **LED 呼吸灯效果** 功能，可以实现 LED 逐渐变亮和变暗的呼吸效果。

## 实现原理

使用**软件 PWM（脉宽调制）** 技术实现呼吸灯效果：

- **占空比范围**：0-255（0 表示 LED 完全关闭，255 表示 LED 完全点亮）
- **动作机制**：通过快速开关 LED，控制单位时间内 LED 的亮灭时间比例
- **周期时间**：10 毫秒为一个 PWM 周期
- **占空比步长**：每个周期增减 5，实现平滑的渐亮和渐暗效果

## 使用的引脚

- **GPIO4**：连接的 LED，用于呼吸灯效果演示

## 代码实现

### 核心任务函数：`led_breath_task`

```rust
#[embassy_executor::task]
async fn led_breath_task(
    mut led: Output<'static>,
) {
    let max_duty = 255;        // 最大占空比
    let min_duty = 0;          // 最小占空比
    let mut duty = min_duty;
    let mut step = 5;          // 每次增减幅度
    let cycle_interval_ms = 10; // PWM 周期（毫秒）

    loop {
        // 更新占空比
        duty = (duty as i16 + step) as u8;

        // 占空比反向判断
        if duty >= max_duty {
            duty = max_duty;
            step = -5;  // 开始减暗
        } else if duty <= min_duty {
            duty = min_duty;
            step = 5;   // 开始变亮
        }

        // 计算 LED 亮的时间和灭的时间
        let on_time_us = (duty as u32 * cycle_interval_ms as u32 * 1000) / 256;
        let off_time_us = (cycle_interval_ms as u32 * 1000) - on_time_us;

        // LED 点亮
        led.set_high();
        Timer::after(Duration::from_micros(on_time_us as u64)).await;

        // LED 熄灭
        led.set_low();
        Timer::after(Duration::from_micros(off_time_us as u64)).await;
    }
}
```

### 初始化代码（在 main 函数中）

```rust
// 初始化 GPIO4 用于呼吸灯效果
let breath_led = Output::new(peripherals.GPIO4, Level::Low, OutputConfig::default());
spawner.spawn(led_breath_task(breath_led)).unwrap();
```

## 工作流程

1. **初始化**：占空比从 0 开始，步长为 +5
2. **变亮阶段**：占空比逐步增加（0 → 255），LED 逐渐变亮
3. **变暗阶段**：占空比逐步减少（255 → 0），LED 逐渐变暗
4. **循环**：在变亮和变暗之间无限循环

## 性能特性

| 参数 | 值 | 说明 |
|------|-----|------|
| **PWM 频率** | 100 Hz | 每 10ms 一个周期 |
| **占空比步长** | 5 | 每个周期改变 5 个单位 |
| **完整呼吸周期** | ~5 秒 | 从全暗到全亮再到全暗 |
| **GPIO 引脚** | GPIO4 | 可根据实际需求修改 |

## 调整呼吸效果

如需调整呼吸灯效果，可修改以下参数：

- **`step`**：改变占空比增减幅度，值越小呼吸效果越平滑
- **`cycle_interval_ms`**：改变 PWM 周期，影响呼吸速度
- **引脚**：将 `peripherals.GPIO4` 改为其他可用的 GPIO 引脚

### 示例：更平滑的呼吸效果

```rust
let mut step = 2;           // 减小步长为 2，使呼吸更平滑
let cycle_interval_ms = 5;  // 减小周期为 5ms，加快呼吸速度
```

## 其他已有的 LED 功能

项目中还保留了两个标准的数字 LED 控制任务：

- **GPIO17**：普通 LED，500ms 间隔闪烁（`control_led`）
- **GPIO16**：普通 LED，1000ms 间隔闪烁（`control_led16`）

## 编译和运行

```bash
# 编译项目
cargo build

# 运行项目
cargo run
```

## 注意事项

1. **硬件要求**：GPIO4 需连接一个 LED（建议加限流电阻）
2. **电流限制**：ESP32-S3 GPIO 的单个引脚最大输出电流为 40mA，建议使用额外的驱动电路来驱动高功率 LED
3. **异步任务**：呼吸灯任务运行在 Embassy 异步框架中，不会阻塞其他任务的执行

## 技术细节

- **编程语言**：Rust
- **嵌入式框架**：Embassy
- **硬件平台**：ESP32-S3
- **实现方式**：软件 PWM（通过精确的异步延迟实现，无需硬件 PWM 模块）
