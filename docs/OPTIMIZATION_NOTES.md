# LED 呼吸灯效果优化变更记录

## 优化前后对比

### 优化前：软件 PWM
- 使用 GPIO 快速开关来模拟 PWM
- CPU 需要频繁进行时间计算和 GPIO 开关
- 实现相对简单，但资源占用较高

**代码特点**：
```rust
// 软件方式：需要手动计算占空比时间
let on_time_us = (duty as u32 * cycle_interval_ms as u32 * 1000) / 256;
led.set_high();
Timer::after(Duration::from_micros(on_time_us)).await;
led.set_low();
Timer::after(Duration::from_micros(off_time_us)).await;
```

### 优化后：硬件 LEDC PWM
- 使用 ESP32-S3 内置的 LEDC（LED PWM Controller）模块
- 硬件自动处理 PWM，CPU 占用极低
- 支持平滑的 Fade 功能，呼吸效果更自然

**代码特点**：
```rust
// 硬件方式：使用 Fade 功能，硬件自动过渡
channel0.start_duty_fade(0, 100, 1000)   // 0-100%，1秒内完成
while channel0.is_duty_fade_running() {
    Timer::after(Duration::from_millis(50)).await;
}
```

## 主要改进

### 1. **效率提升**
| 方面 | 优化前 | 优化后 |
|------|--------|--------|
| CPU 占用 | 中等（频繁中断） | 极低（硬件管理） |
| 功耗 | 较高 | 低（硬件自动） |
| PWM 频率 | ~100 Hz | 24 kHz |

### 2. **功能增强**
- 新增 `start_duty_fade()` API，支持硬件自动渐变
- 支持多个独立 LEDC 通道（可扩展到更多 LED）
- Fade 功能使呼吸效果更平滑自然

### 3. **代码简化**
- 无需手动计算占空比时间
- 无需频繁的 GPIO 开关
- 逻辑更清晰，更易维护

## 文件变更

### 1. 导入添加
```rust
use esp_hal::ledc::{channel, timer, Ledc, LowSpeed, LSGlobalClkSource};
use esp_hal::ledc::channel::ChannelIFace;
use esp_hal::ledc::timer::TimerIFace;
use esp_hal::gpio::DriveMode;
```

### 2. 任务函数签名变更
```rust
// 优化前
async fn led_breath_task(mut led: Output<'static>)

// 优化后
async fn led_breath_task(
    ledc: Ledc<'static>,
    led_gpio: esp_hal::gpio::Output<'static>,
)
```

### 3. 初始化代码变更
```rust
// 优化前
let breath_led = Output::new(peripherals.GPIO18, Level::Low, OutputConfig::default());
spawner.spawn(led_breath_task(breath_led)).unwrap();

// 优化后
let ledc = Ledc::new(peripherals.LEDC);
let breath_led = Output::new(peripherals.GPIO18, Level::Low, OutputConfig::default());
spawner.spawn(led_breath_task(ledc, breath_led)).unwrap();
```

## 配置详情

### LEDC 定时器配置
- **定时器**：LowSpeed Timer 0
- **频率**：24 kHz
- **时钟源**：APB 时钟
- **占空比精度**：5 bit（32 个等级）

### 通道配置
- **通道**：LowSpeed Channel 0
- **GPIO**：GPIO18
- **驱动模式**：推挽（Push-Pull）
- **初始占空比**：10%

### Fade 配置
- **变亮时间**：1000 ms（0% → 100%）
- **变暗时间**：1000 ms（100% → 0%）
- **完整周期**：2 秒

## 扩展可能性

利用硬件 LEDC 的多通道特性，可以轻松扩展到多个 LED：

```rust
// 可以配置 8 个独立的 LEDC 通道（Channel0-7）
// 每个通道可以独立控制一个 LED 的呼吸效果
let mut channel1 = ledc.channel(channel::Number::Channel1, other_gpio);
let mut channel2 = ledc.channel(channel::Number::Channel2, another_gpio);
// ... 以此类推
```

## 编译结果
✅ **编译成功**，无错误和警告

## 测试建议

1. 观察 LED 呼吸效果是否平滑
2. 验证其他 LED 任务（GPIO17、GPIO16）是否正常工作
3. 使用示波器测量 GPIO18 的 PWM 波形（应为 24 kHz）
4. 检查功耗是否相比之前有所降低

## 参考资料

- ESP-HAL LEDC 官方示例
- ESP32-S3 LEDC 模块文档
- Embassy 异步框架文档
