# SSD1306 OLED 显示屏驱动实现

本项目使用 `esp-hal` 和 `ssd1306` 库在 ESP32-S3 上实现 SSD1306 OLED 显示屏驱动。

## 硬件接线 (ESP32-S3)

| ESP32-S3 引脚 | SSD1306 引脚 | 说明 |
|-------------|-----------|------|
| GPIO 43   | SDA       | I2C 数据线 |
| GPIO 44   | SCL       | I2C 时钟线 |
| 3.3V      | VCC       | 供电（不要接 5V） |
| GND       | GND       | 接地 |

## 项目结构

### 依赖配置 (`Cargo.toml`)

```toml
[dependencies]
ssd1306 = "0.9.0"                    # SSD1306 显示屏驱动库
display-interface = "0.5"             # 显示接口抽象层
embedded-graphics = "0.8.1"           # 图形绘制库
```

### 显示模块 (`src/display.rs`)

提供以下主要功能：

1. **`SimpleI2CInterface`** - 自定义 I2C 接口实现
   - 实现 `WriteOnlyDataCommand` trait
   - 处理命令和数据的发送

2. **`init_display()`** - 初始化显示屏
   - 创建 SSD1306 实例
   - 初始化显示缓冲区
   - 返回可用的显示对象

3. **`display_text_lines()`** - 显示多行文本
   - 清除显示缓冲区
   - 在指定位置绘制文本
   - 刷新显示屏

### 主程序 (`src/bin/main.rs`)

包含一个异步任务 `display_task()`：

```rust
#[embassy_executor::task]
async fn display_task() {
    match display::init_display() {
        Ok(mut disp) => {
            info!("Display task started");
            let mut counter = 0u32;
            loop {
                let msg = format!("Count: {}", counter);
                let _ = display::display_text_lines(&mut disp, &["SSD1306", &msg]);
                counter += 1;
                Timer::after(Duration::from_secs(1)).await;
            }
        }
        Err(_) => {
            esp_println::println!("Failed to initialize display");
        }
    }
}
```

## 使用说明

### 1. 编译项目

```bash
cargo build
```

### 2. 基本使用步骤

```rust
// 1. 初始化显示屏
let mut display = display::init_display()?;

// 2. 显示文本
display::display_text_lines(&mut display, &["Hello", "World"])?;

// 3. 在循环中更新显示
loop {
    let text = format!("Value: {}", some_value);
    display::display_text_lines(&mut display, &["Title", &text])?;
}
```

### 3. 显示文字配置

文字参数说明：
- **字体**: 使用 `FONT_5X8`（5x8 像素）
- **颜色**: `BinaryColor::On`（白色）或 `BinaryColor::Off`（黑色）
- **位置**: 由 `Point::new(x, y)` 指定
- **行间距**: 默认 10 像素

## 关键特性

✅ **支持 128x32 分辨率** - 标准 OLED 显示屏  
✅ **异步任务支持** - 基于 Embassy Executor  
✅ **图形绘制能力** - 使用 embedded-graphics 库  
✅ **低功耗设计** - 适合嵌入式应用  
✅ **灵活的文本显示** - 支持多行文本

## I2C 地址

默认 I2C 地址为 **0x3C**（部分模块可能为 0x3D）  
如需修改，在 `src/display.rs` 中编辑：

```rust
const DISPLAY_ADDR: u8 = 0x3C;  // 改为 0x3D 如有需要
```

## 常见问题

### 问题 1: 显示屏无显示

**解决方案**：
- 检查接线是否正确（SDA/SCL 切勿接反）
- 确认供电为 3.3V（不是 5V）
- 尝试更改 I2C 地址

### 问题 2: 编译错误

确保已安装所有依赖：
```bash
cargo update
cargo build --release
```

## 扩展功能

项目可轻松扩展以支持：
- 128x64 分辨率显示屏（修改 `DisplaySize128x64`）
- 屏幕旋转（修改 `DisplayRotation`）
- 图形绘制（直线、矩形、圆形等）
- 图像显示

## 参考资源

- [SSD1306 库文档](https://docs.rs/ssd1306/)
- [ESP-HAL 文档](https://docs.rs/esp-hal/)
- [Embedded Graphics 文档](https://docs.rs/embedded-graphics/)
