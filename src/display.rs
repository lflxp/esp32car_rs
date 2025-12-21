use display_interface::{DataFormat, DisplayError, WriteOnlyDataCommand};
use embedded_graphics::{
    mono_font::{ascii::FONT_5X8, MonoTextStyle},
    pixelcolor::BinaryColor,
    prelude::*,
    text::Text,
};
use ssd1306::{prelude::*, Ssd1306};

/// SSD1306 I2C 地址（0x3C 或 0x3D）
pub static mut DISPLAY_ADDR: u8 = 0x3C;

/// 扫描 I2C 总线找到 SSD1306 地址
pub fn scan_i2c_addresses<I2C>(i2c: &mut I2C) -> Option<u8>
where
    I2C: embedded_hal::i2c::I2c,
{
    esp_println::println!("Scanning I2C bus for SSD1306 display...");
    // 注意：esp-hal 1.0 的 I2C 可能在某些硬件状态下挂起
    // 尽管有超时配置，但 I2C 操作仍可能阻塞
    // 此处没有真正的超时机制，只是尝试探测
    
    for addr in 0x10..0x50 {
        esp_println::println!("[I2C] Probing address 0x{:02X}...", addr);
        match i2c.write(addr, &[0x00]) {
            Ok(_) => {
                esp_println::println!("Found I2C device at address 0x{:02X}", addr);
                return Some(addr);
            }
            Err(e) => {
                esp_println::println!("[I2C] Address 0x{:02X}: No device ({:?})", addr, e);
            }
        }
    }
    esp_println::println!("No I2C device found in address range 0x30-0x3F");
    None
}

/// I2C 显示接口实现
pub struct I2CInterface<I2C> {
    i2c: I2C,
}

impl<I2C> I2CInterface<I2C>
where
    I2C: embedded_hal::i2c::I2c,
{
    pub fn new(i2c: I2C) -> Self {
        Self { i2c }
    }
}

impl<I2C> WriteOnlyDataCommand for I2CInterface<I2C>
where
    I2C: embedded_hal::i2c::I2c,
{
    fn send_commands(&mut self, cmds: DataFormat) -> Result<(), DisplayError> {
        // I2C 命令格式: 0x00 (控制字节) + 命令数据
        let addr = unsafe { DISPLAY_ADDR };
        match cmds {
            DataFormat::U8(cmds) => {
                for (idx, cmd) in cmds.iter().enumerate() {
                    let buf = [0x00, *cmd];
                    match self.i2c.write(addr, &buf) {
                        Ok(_) => {
                            esp_println::println!("[I2C] Sent command {}: 0x{:02X}", idx, cmd);
                        },
                        Err(_) => {
                            esp_println::println!("[I2C] ERROR: Failed to send command 0x{:02X} to address 0x{:02X}", cmd, addr);
                            return Err(DisplayError::BusWriteError);
                        }
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn send_data(&mut self, buf: DataFormat) -> Result<(), DisplayError> {
        // I2C 数据格式: 0x40 (控制字节) + 数据
        let addr = unsafe { DISPLAY_ADDR };
        match buf {
            DataFormat::U8(data) => {
                esp_println::println!("[I2C] Sending {} bytes of display data", data.len());
                // 分块发送数据（I2C 缓冲区限制通常为 32 字节）
                for (chunk_idx, chunk) in data.chunks(31).enumerate() {
                    let mut send_buf = [0u8; 32];
                    send_buf[0] = 0x40; // 数据控制字节
                    send_buf[1..=chunk.len()].copy_from_slice(chunk);
                    
                    match self.i2c.write(addr, &send_buf[..=chunk.len()]) {
                        Ok(_) => {
                            esp_println::println!("[I2C] Sent data chunk {}: {} bytes", chunk_idx, chunk.len());
                        },
                        Err(_) => {
                            esp_println::println!("[I2C] ERROR: Failed to send data chunk {} to address 0x{:02X}", chunk_idx, addr);
                            return Err(DisplayError::BusWriteError);
                        }
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
}

/// 初始化 SSD1306 显示屏
pub fn init_display<I2C>(i2c: I2C) -> Result<Ssd1306<I2CInterface<I2C>, DisplaySize128x32, ssd1306::mode::BufferedGraphicsMode<DisplaySize128x32>>, ()>
where
    I2C: embedded_hal::i2c::I2c + 'static,
{
    esp_println::println!("\n=== SSD1306 Display Initialization ===");
    esp_println::println!("[INIT] Using hardcoded SSD1306 address: 0x3C");
    
    // 跳过地址扫描 - esp-hal 1.0 I2C 扫描会卡死
    // 如果显示屏在 0x3D，改这里：unsafe { DISPLAY_ADDR = 0x3D; }
    unsafe { DISPLAY_ADDR = 0x3D; }
    
    esp_println::println!("[INIT] Creating I2C interface...");
    let interface = I2CInterface::new(i2c);
    
    esp_println::println!("[INIT] Creating SSD1306 driver (WITHOUT init)...");
    let mut display = Ssd1306::new(interface, DisplaySize128x32, DisplayRotation::Rotate0)
        .into_buffered_graphics_mode();
    
    // NOTE: 不调用 display.init()，因为在 esp-hal 1.0 中会挂起
    // 显示屏在硬重置后可能已经初始化，或者需要外部初始化
    
    esp_println::println!("[INIT] Clearing buffer and attempting to display...");
    display.clear_buffer();
    
    match display.flush() {
        Ok(_) => {
            esp_println::println!("[SUCCESS] Display interface is working!");
            esp_println::println!("[INFO] Skipped SSD1306.init() due to esp-hal I2C limitations\n");
            Ok(display)
        }
        Err(e) => {
            esp_println::println!("[ERROR] Failed to flush display: {:?}", e);
            esp_println::println!("[ERROR] I2C communication with display failed");
            esp_println::println!("[ERROR] Possible causes:");
            esp_println::println!("  1. Display not powered or wrong address (0x3C vs 0x3D)");
            esp_println::println!("  2. GPIO 41/42 not connected properly");
            esp_println::println!("  3. Missing pull-up resistors on SDA/SCL\n");
            Err(())
        }
    }
}

/// 在显示屏上显示多行文本
pub fn display_text_lines<I2C>(
    display: &mut Ssd1306<I2CInterface<I2C>, DisplaySize128x32, ssd1306::mode::BufferedGraphicsMode<DisplaySize128x32>>,
    lines: &[&str],
) -> Result<(), ()>
where
    I2C: embedded_hal::i2c::I2c,
{
    display.clear_buffer();
    
    let text_style = MonoTextStyle::new(&FONT_5X8, BinaryColor::On);
    
    for (i, line) in lines.iter().enumerate() {
        let y = (i as i32) * 10;
        Text::new(line, Point::new(0, y), text_style)
            .draw(display)
            .ok();
    }
    
    display.flush().map_err(|_| ())?;
    Ok(())
}
