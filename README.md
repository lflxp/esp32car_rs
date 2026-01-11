# 环境安装 

参考：https://docs.espressif.com/projects/rust/book/getting-started/toolchain.html

```
cargo install espup --locked
espup install
# 加载环境变量（必须执行，重中之重）
# espup install 执行完毕后，你的终端最后一行会出现类似这样的提示（复制你自己终端里的那行，不是下面的示例）：
. $HOME/export-esp.sh
cargo install esp-generate --locked
cargo install espflash --locked
brew install probe-rs
cargo install esp-config --features=tui --locked
# 编译 ESP32-S3 固件，自动适配xtensa架构，无警告无错误
cargo build --release --target xtensa-esp32s3-none-elf
# 编译并烧录到ESP32-S3，自动识别串口（macOS串口一般是 /dev/tty.usbserial-*）
cargo espflash flash --release --target xtensa-esp32s3-none-elf /dev/tty.usbserial-1410
cargo run --release
```

# 新建项目

```
cargo new esp32lcd
```

# cargo.toml配置

```
[package]
name = "esp32_ssd1306"
version = "0.1.0"
edition = "2021"

[dependencies]
# ESP32硬件抽象层
esp-idf-hal = { version = "0.41", features = ["esp32", "embassy-time-systick"] }
esp-idf-sys = { version = "0.48", features = ["binstart"] }
# SSD1306 OLED驱动
ssd1306 = { version = "0.11", features = ["i2c", "graphics"] }
# 嵌入式图形绘制（文字/基本图形）
embedded-graphics = "0.8"
# 字体（embedded-graphics兼容）
embedded-fonts = "0.5"
# 异步运行时（可选，简化延时）
embassy-executor = { version = "0.5", features = ["task-notify", "executor-thread"] }
embassy-time = { version = "0.5", features = ["tick-hz-1000"] }
```

# 代码

```
use core::fmt::Write;

use embedded_graphics::{
    mono_font::MonoTextStyle,
    pixelcolor::BinaryColor,
    prelude::*,
    primitives::{Circle, Line, Rectangle, StrokeAlignment, StrokeStyle},
    text::Text,
};
use embedded_fonts::Font6x12;
use esp_idf_hal::{
    delay::FreeRtos,
    i2c::I2cConfig,
    peripherals::Peripherals,
    prelude::*,
};
use esp_idf_sys as _; // If using the `binstart` feature of `esp-idf-sys`, always keep this module imported
use ssd1306::{prelude::*, I2CDisplayInterface, Ssd1306};

fn main() -> anyhow::Result<()> {
    // 初始化ESP32系统（必须）
    esp_idf_sys::link_patches();
    esp_idf_hal::sys::esp_log_level_set("*", esp_idf_hal::sys::ESP_LOG_INFO);

    // 获取ESP32外设
    let peripherals = Peripherals::take().unwrap();

    // 配置I2C总线（GPIO21=SDA, GPIO22=SCL）
    let sda = peripherals.pins.gpio21;
    let scl = peripherals.pins.gpio22;
    let i2c = peripherals.i2c0;
    let i2c_config = I2cConfig::new().baudrate(400.kHz().into());
    let i2c_driver = esp_idf_hal::i2c::I2cDriver::new(i2c, sda, scl, &i2c_config)?;

    // 初始化SSD1306 OLED驱动
    let interface = I2CDisplayInterface::new(i2c_driver);
    let mut display = Ssd1306::new(
        interface,
        DisplaySize128x64, // 0.96寸OLED分辨率
        DisplayRotation::Rotate0,
    )
    .into_buffered_graphics_mode();

    // 初始化OLED
    display.init()?;
    display.clear()?; // 清屏
    display.flush()?; // 刷新显示

    // 定义字体样式（6x12单色字体）
    let text_style = MonoTextStyle::new(&Font6x12, BinaryColor::On);

    // ========== 绘制文字 ==========
    // 第一行文字
    Text::new("Hello Rust!", Point::new(0, 10), text_style)
        .draw(&mut display)?;
    // 第二行文字（动态内容）
    let mut counter = 0;
    let mut text_buf = heapless::String::<32>::new();
    write!(&mut text_buf, "Count: {}", counter)?;
    Text::new(&text_buf, Point::new(0, 25), text_style)
        .draw(&mut display)?;

    // ========== 绘制基本图形 ==========
    // 绘制直线（从(0,35)到(127,35)）
    Line::new(Point::new(0, 35), Point::new(127, 35))
        .stroke_style(StrokeStyle::new(1, BinaryColor::On))
        .draw(&mut display)?;

    // 绘制矩形（左上角(10,40)，右下角(30,55)，边框宽度2）
    Rectangle::new(Point::new(10, 40), Size::new(20, 15))
        .stroke_style(StrokeStyle::new(2, BinaryColor::On))
        .stroke_alignment(StrokeAlignment::Inside)
        .draw(&mut display)?;

    // 绘制圆形（圆心(64,50)，半径10）
    Circle::new(Point::new(64, 50), 10)
        .stroke_style(StrokeStyle::new(1, BinaryColor::On))
        .draw(&mut display)?;

    // 绘制斜线（从(90,40)到(110,55)）
    Line::new(Point::new(90, 40), Point::new(110, 55))
        .stroke_style(StrokeStyle::new(1, BinaryColor::On))
        .draw(&mut display)?;

    // 刷新显示（将绘制内容输出到OLED）
    display.flush()?;

    // 循环更新计数器
    loop {
        counter += 1;
        text_buf.clear();
        write!(&mut text_buf, "Count: {}", counter)?;

        // 清除原计数器区域（绘制黑色背景覆盖）
        Rectangle::new(Point::new(0, 25), Size::new(60, 12))
            .fill_style(FillStyle::new(BinaryColor::Off))
            .draw(&mut display)?;

        // 绘制新计数器值
        Text::new(&text_buf, Point::new(0, 25), text_style)
            .draw(&mut display)?;

        // 刷新显示
        display.flush()?;

        // 延时1秒
        FreeRtos::delay_ms(1000u32);
    }
}
```

# 四、代码解释

1. 系统初始化：esp_idf_sys::link_patches() 是ESP32 Rust开发的必选步骤，用于链接系统补丁。
2. I2C配置：初始化GPIO21/SDA和GPIO22/SCL为I2C总线，波特率400kHz（SSD1306推荐）。
3. OLED初始化：
   * 使用I2CDisplayInterface封装I2C驱动；
   * 指定屏幕分辨率DisplaySize128x64（0.96寸OLED标准）；
   * 旋转角度DisplayRotation::Rotate0（可根据屏幕安装方向调整）。
4. 图形绘制：
   * 文字：使用embedded-graphics的Text结合Font6x12字体绘制；
   * 基本图形：直线、矩形、圆形等通过primitives模块实现；
   * 每次绘制后需调用flush()将内容刷新到OLED屏幕。
5. 循环更新：每秒更新计数器值，先清除原区域再绘制新值，实现动态显示。

# 五、编译与烧录
1. 连接ESP32开发板到电脑；
2. 编译并烧录（替换/dev/ttyUSB0为你的串口）：

> cargo espflash flash --monitor /dev/ttyUSB0

# 六、常见问题解决

1. OLED无显示：
   * 检查接线（SDA/SCL是否接反，VCC是否为3.3V）；
   * 确认I2C地址（代码中默认0x3C，若无效可改为0x3D）；
   * 检查ESP32串口日志（cargo espflash monitor）是否有I2C错误。
2. 编译报错：
   * 确保Rust工具链为xtensa-esp32-none-elf；
   * 更新依赖版本（cargo update）；
   * 确认ESP-IDF环境变量已加载（source ~/export-esp.sh）。
3. 文字显示乱码：
   * 确保字体库与embedded-graphics版本兼容；
   * 检查文字坐标是否超出屏幕范围（128x64）。

# 扩展功能

   * 显示中文：需导入中文字库（如u8g2转译的点阵字体），结合embedded-graphics实现；
   * 显示图片：将图片转为单色点阵数据，通过Image绘制；
   * 屏幕翻转：修改DisplayRotation为Rotate90/Rotate180/Rotate270。
   
此示例覆盖了0.96寸SSD1306 OLED的核心驱动能力，可直接适配ESP32开发板，且代码结构清晰，便于扩展其他功能。

# RGB 

1. cargo add smart-leds
<!-- 2. cargo add esp-hal-smartled --features esp32s3 --git "https://github.com/esp-rs/esp-hal-community.git" --rev "444bd6b57dff8eac2f9de5288d8fba67d6468119" -->
3. cargo add esp-hal-smartled

✅ 修复内容：

将 esp-hal-smartled 从 git 依赖改为 crates.io 的 0.17.0 版本（兼容 esp-hal 1.0.0）
删除了无效的 rgb_led 任务函数
修正了 SmartLedsAdapter 的初始化方式，使用正确的 buffer 语法
使用 core::ptr::addr_of_mut! 安全地处理静态可变引用
清理了未使用的导入 (smart_led_buffer 和 Instant)
程序现在正常运行，RGB LED、OLED 显示、舵机控制等功能都在正常工作！

# WIFI

https://www.youtube.com/watch?v=tx_ynPOQF4w&list=PL0U7YUX2VnBFbwTi96wUB1nZzPVN3HzgS&index=2

https://docs.espressif.com/projects/rust/no_std-training/03_6_http_client.html

https://github.com/esp-rs/no_std-training/blob/main/intro/http-client/examples/http-client.rs

https://chatgpt.com/?utm_source=microsoft&utm_medium=paid_search&utm_campaign=MSFT_C_SEM_BBR_Core_CHT_BAU_ACQ_PER_MIX_ALL_APAC_JP_JA_110625&c_id=570612908&c_agid=1186375036367645&c_crid=&c_kwid={keywordid}&c_ims=&c_pms=140031&c_nw=o&c_dvc=c&msclkid=8c93e6110034161818f48f4cea39a1ff
https://github.com/esp-rs/esp-idf-svc/blob/master/examples/wifi.rs

https://github.com/flyaruu/rust-on-esp32

https://github.com/esp-rs/esp-idf-template?tab=readme-ov-file

https://www.youtube.com/watch?v=XgLW42G2rKI&list=PL71Y0EmrppR3Mu2nL7WE_OE8m5lqGxFJx
https://www.youtube.com/watch?v=L1ScupSwqts&t=556s

https://github.com/esp-rs/esp-hal/blob/main/examples/ble/bas_peripheral/src/main.rs