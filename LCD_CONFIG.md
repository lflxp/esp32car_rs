# SSD1306 LCD 显示屏配置说明

## GPIO 引脚配置

已针对您的硬件进行配置，使用 **GPIO 41** (SDA) 和 **GPIO 42** (SCL)

### 当前引脚配置
- **SDA (数据线)**: GPIO 41
- **SCL (时钟线)**: GPIO 42  
- **I2C 总线**: I2C0
- **频率**: 100 kHz

### 如需修改引脚，编辑 `src/bin/main.rs` 中的以下部分：

```rust
// 修改这里的 GPIO 引脚
let i2c_config = esp_hal::i2c::master::Config::default()
    .with_frequency(esp_hal::time::Rate::from_khz(100));
match esp_hal::i2c::master::I2c::new(peripherals.I2C0, i2c_config) {
```

## 硬件连接线序

| ESP32-S3 | SSD1306 | 说明 |
|---------|---------|------|
| GPIO 41 | SDA | I2C 数据线 |
| GPIO 42 | SCL | I2C 时钟线 |
| 3.3V    | VCC | 供电（**必须是 3.3V，不能是 5V**） |
| GND     | GND | 接地 |

## I2C 地址

默认设置：**0x3C**

如需更改，编辑 `src/display.rs` 中的常量：

```rust
const DISPLAY_ADDR: u8 = 0x3C;  // 改为 0x3D 如果屏幕无显示
```

## I2C 频率调整

当前设置为 100 kHz（标准速度），如需提高到 400 kHz，修改：

```rust
.with_frequency(esp_hal::time::Rate::from_khz(400))
```

## 故障排查

### 1. LCD 仍然无显示

**检查清单：**
- ✓ 确认接线是否正确（SDA/SCL 不要接反）
- ✓ 确认供电为 **3.3V**（不是 5V，会烧屏）
- ✓ 查看串口输出，是否有 I2C 初始化错误
- ✓ 尝试更改 I2C 地址（0x3D）

### 2. 编译错误

确保所有依赖已正确安装：

```bash
cargo clean
cargo build --release
```

### 3. I2C 扫描示例

要扫描 I2C 地址，可以添加以下代码进行测试：

```rust
// 在 init_display 前加入 I2C 扫描代码
for addr in 0x08..0x78 {
    match i2c.write(addr, &[0x00]) {
        Ok(_) => esp_println::println!("Found device at 0x{:02X}", addr),
        Err(_) => {}
    }
}
```

## 显示功能

### 显示文本示例

```rust
// 显示多行文本
display::display_text_lines(&mut display_inst, &["Line 1", "Line 2", "Line 3"])?;
```

### 支持的分辨率
- 128x32（当前配置）
- 128x64（需修改 `DisplaySize128x32` 为 `DisplaySize128x64`）

## 关键文件

- [src/display.rs](src/display.rs) - 显示驱动模块
- [src/bin/main.rs](src/bin/main.rs) - 主程序（I2C 初始化位置）
- [Cargo.toml](Cargo.toml) - 依赖配置

## 构建和运行

```bash
# 编译
cargo build

# 编译优化版本
cargo build --release

# 运行
cargo run
```

## 技术细节

### I2C 通信格式

- **命令发送**: `0x00` (控制字节) + 命令
- **数据发送**: `0x40` (控制字节) + 数据

### 显示刷新频率

当前配置每 1 秒更新一次显示内容（可在 `src/bin/main.rs` 中修改）

## 相关资源

- [SSD1306 规范表](https://cdn-shop.adafruit.com/datasheets/SSD1306.pdf)
- [ESP32-S3 技术规格](https://www.espressif.com/sites/default/files/documentation/esp32-s3_datasheet_en.pdf)
- [esp-hal 文档](https://docs.rs/esp-hal/)
