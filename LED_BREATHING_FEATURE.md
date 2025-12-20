# LED 呼吸灯效果功能说明

## 功能介绍

本项目新增了 **LED 呼吸灯效果** 功能，可以实现 LED 逐渐变亮和变暗的呼吸效果。

## 实现原理

采用 **硬件 LEDC PWM** 技术实现呼吸灯效果（使用 ESP32-S3 内置的 LEDC 模块）：

- **PWM 频率**：24 kHz（在低速定时器上）
- **占空比范围**：0-100%（通过 PWM Fade 功能平滑过渡）
- **Fade 机制**：使用硬件 PWM Fade 功能自动完成从一个占空比到另一个占空比的平滑过渡
- **周期时间**：每个方向（变亮或变暗）耗时 1000ms

## 使用的引脚

- **GPIO18**：连接的 LED，用于呼吸灯效果演示

## 核心优势

相比软件 PWM 的优势：

| 特性 | 硬件 LEDC | 软件 PWM |
|------|---------|---------|
| **CPU 占用** | 极低（完全由硬件管理） | 较高（需要频繁中断） |
| **精度** | 高精度（硬件控制） | 相对较低 |
| **功耗** | 低 | 较高 |
| **平滑度** | 非常平滑（硬件 Fade） | 需要软件步进 |
| **扩展性** | 支持多个独立通道 | 受限于 CPU 资源 |

## 代码实现

### 核心任务函数：`led_breath_task`

```rust
#[embassy_executor::task]
async fn led_breath_task(
    ledc: Ledc<'static>,
    led_gpio: esp_hal::gpio::Output<'static>,
) {
    // 1. 配置全局慢速时钟
    let mut ledc = ledc;
    ledc.set_global_slow_clock(LSGlobalClkSource::APBClk);

    // 2. 配置定时器（LowSpeed Timer 0）
    let mut lstimer0 = ledc.timer::<LowSpeed>(timer::Number::Timer0);
    lstimer0.configure(timer::config::Config {
        duty: timer::config::Duty::Duty5Bit,
        clock_source: timer::LSClockSource::APBClk,
        frequency: esp_hal::time::Rate::from_khz(24),
    }).expect("Failed to configure timer");

    // 3. 配置通道（LowSpeed Channel 0）
    let mut channel0 = ledc.channel(channel::Number::Channel0, led_gpio);
    channel0.configure(channel::config::Config {
        timer: &lstimer0,
        duty_pct: 10,  // 初始占空比 10%
        drive_mode: DriveMode::PushPull,
    }).expect("Failed to configure channel");

    // 4. 使用 PWM Fade 实现平滑的呼吸效果
    loop {
        // 从 0% 渐变到 100%（1000ms）
        channel0.start_duty_fade(0, 100, 1000)
            .expect("Failed to start duty fade");
        while channel0.is_duty_fade_running() {
            Timer::after(Duration::from_millis(50)).await;
        }

        // 从 100% 渐变到 0%（1000ms）
        channel0.start_duty_fade(100, 0, 1000)
            .expect("Failed to start duty fade");
        while channel0.is_duty_fade_running() {
            Timer::after(Duration::from_millis(50)).await;
        }
    }
}
```

### 初始化代码（在 main 函数中）

```rust
// 初始化硬件 LEDC 用于呼吸灯效果
let ledc = Ledc::new(peripherals.LEDC);
let breath_led = Output::new(peripherals.GPIO18, Level::Low, OutputConfig::default());
spawner.spawn(led_breath_task(ledc, breath_led)).unwrap();
```

## 工作流程

1. **初始化 LEDC**：配置全局时钟源为 APB 时钟
2. **配置定时器**：设置低速定时器 0，频率 24 kHz
3. **配置通道**：绑定通道 0 到 GPIO18
4. **Fade 循环**：
   - 使用 `start_duty_fade` 启动占空比渐变
   - 使用 `is_duty_fade_running` 等待渐变完成
   - 无限循环实现连续的呼吸效果

## 性能特性

| 参数 | 值 | 说明 |
|------|-----|------|
| **PWM 频率** | 24 kHz | 在低速定时器上 |
| **占空比精度** | 5 bit | 32 个离散等级 |
| **Fade 时间** | 1000 ms | 每个方向耗时 1 秒 |
| **完整呼吸周期** | 2 秒 | 变亮 1s + 变暗 1s |
| **GPIO 引脚** | GPIO18 | 支持的 LEDC 通道 |

## 调整呼吸效果

如需调整呼吸灯效果，可修改以下参数：

```rust
// 修改 Fade 时间（单位：毫秒）
channel0.start_duty_fade(0, 100, 2000)  // 改为 2000ms（2秒）

// 修改占空比范围
channel0.start_duty_fade(20, 80, 1000)  // 从 20% 变到 80%

// 修改 PWM 频率（在 configure 时）
frequency: esp_hal::time::Rate::from_khz(48)  // 提高到 48 kHz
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

## 硬件连接

GPIO18 需要连接一个 LED 和限流电阻（推荐 220-470Ω）：

```
ESP32-S3
GPIO18 ──┬── LED (+) ──┐
         │             │
         R (220-470Ω)  │
         │             │
        GND ───────────┴── LED (-)
```

## 技术特性

- **编程语言**：Rust
- **嵌入式框架**：Embassy
- **硬件平台**：ESP32-S3
- **实现方式**：硬件 LEDC PWM 模块（非阻塞异步）
- **官方参考**：基于 esp-hal 官方 LEDC 示例

## 相关 API 文档

- `Ledc::new()` - 创建 LEDC 驱动
- `ledc.timer()` - 获取定时器句柄
- `ledc.channel()` - 获取通道句柄
- `channel.start_duty_fade()` - 启动占空比渐变
- `channel.is_duty_fade_running()` - 检查渐变是否进行中
