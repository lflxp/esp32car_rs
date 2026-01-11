use esp_hal_smartled::SmartLedsAdapter;
use embassy_time::{Duration, Timer};
use esp_hal::gpio::Output;
use esp_hal::ledc::{channel, timer, Ledc, LowSpeed, LSGlobalClkSource};
use esp_hal::ledc::channel::ChannelIFace;
use esp_hal::ledc::timer::TimerIFace;
use esp_hal::gpio::DriveMode;

use esp_println::{println};
// use blocking_network_stack::Stack;
use esp_hal::rmt::Rmt;
use esp_hal::time::Rate;
use esp_hal::i2c::master::{Config, I2c};

// use esp_radio::ble::controller::BleConnector;
use {esp_backtrace as _, esp_println as _};
use smart_leds::{RGB8, SmartLedsWrite as _};
extern crate alloc;

use crate::display_manager;

#[embassy_executor::task]
pub async fn run() {
    loop {
        println!("Hello world from embassy!");
        Timer::after(Duration::from_millis(1_000)).await;
    }
}

#[embassy_executor::task]
pub async fn control_led(
    mut led: Output<'static>
) {
    loop {
        println!("LED on");
        led.set_high();
        // 更新OLED第1、2、3行显示
        display_manager::update_display_content("AESP32-S3 LED: ON Active", 0, 0);
        Timer::after(Duration::from_millis(1500)).await;
        println!("LED off");
        led.set_low();
        // 更新OLED第1、2、3行显示
        display_manager::update_display_content("BESP32-S3 LED: OFF Inactive", 0, 0);
        Timer::after(Duration::from_millis(1500)).await; 
    }
}

#[embassy_executor::task]
pub async fn control_led16(mut led: Output<'static>) {
    loop {
        println!("LED16 on");
        display_manager::update_display_content("LED16: ON Active", 1, 0);
        led.set_high();
        Timer::after(Duration::from_millis(1000)).await;
        println!("LED16 off");
        display_manager::update_display_content("LED16: OFF Inactive", 1, 0);
        led.set_low();
        Timer::after(Duration::from_millis(1000)).await; 
    }
}

#[embassy_executor::task]
pub async fn rgb_led(rmt: esp_hal::peripherals::RMT<'static>, pin: esp_hal::gpio::Output<'static>) {
    // Initialize the SmartLedsAdapter with the RMT peripheral
    // rgb
    let rmt = Rmt::new(rmt,  Rate::from_mhz(80)).unwrap();
    // SmartLeds (RGB) 的安全性
    // 你使用了 unsafe 块和 addr_of_mut! 来获取静态 Buffer。在 Embassy 中，这是一个标准操作，但要注意 BUFFER 的大小。25 个 PulseCode 只能驱动 一个 RGB LED（WS2812 的一个位就需要多个 Pulse）。
    // 如果你是驱动一串 LED，Buffer 大小应该是 LED数量 * 24 + 1。
    // 如果你只驱动板载的一个 LED，25 是够的。
    static mut BUFFER: [esp_hal::rmt::PulseCode; 25] = [esp_hal::rmt::PulseCode(0); 25];
    let mut led = unsafe { 
        let buffer_ref = &mut *core::ptr::addr_of_mut!(BUFFER);
        SmartLedsAdapter::new(rmt.channel0, pin, buffer_ref)
    };

    const LEVEL: u8 = 10;
    let mut color = RGB8::default();
    color.r = LEVEL;
    loop {
        // println!("LED16 on");
        // display_manager::update_display_content("LED16: ON Active", 1, 0);
        // led.set_high();
        // Timer::after(Duration::from_millis(1000)).await;
        // println!("LED16 off");
        // display_manager::update_display_content("LED16: OFF Inactive", 1, 0);
        // led.set_low();
        // Timer::after(Duration::from_millis(1000)).await; 
        led.write([color].into_iter()).unwrap();
        Timer::after(Duration::from_millis(1_000)).await;

        let tmp = color.r;
        color.r = color.b;
        color.b = color.g;
        color.g = tmp;
    }
}


#[embassy_executor::task]
pub async fn led_breath_task(
    mut ledc: Ledc<'static>,
    led_gpio: esp_hal::gpio::Output<'static>,
    servo_gpio: esp_hal::gpio::Output<'static>,
) {
    // 使用硬件 LEDC 实现呼吸灯和舵机控制
    
    // 1. 配置全局慢速时钟
    ledc.set_global_slow_clock(LSGlobalClkSource::APBClk);

    // 2. 配置定时器 0 (用于呼吸灯，24kHz)
    let mut lstimer0 = ledc.timer::<LowSpeed>(timer::Number::Timer0);
    lstimer0.configure(timer::config::Config {
        duty: timer::config::Duty::Duty5Bit,
        clock_source: timer::LSClockSource::APBClk,
        frequency: esp_hal::time::Rate::from_khz(24),
    }).expect("Failed to configure timer 0");

    // 3. 配置定时器 1 (用于舵机，50Hz)
    let mut lstimer1 = ledc.timer::<LowSpeed>(timer::Number::Timer1);
    lstimer1.configure(timer::config::Config {
        duty: timer::config::Duty::Duty13Bit,
        clock_source: timer::LSClockSource::APBClk,
        frequency: esp_hal::time::Rate::from_hz(50),
    }).expect("Failed to configure timer 1");

    // 4. 配置通道 0 (呼吸灯)
    let mut channel0 = ledc.channel(channel::Number::Channel0, led_gpio);
    channel0.configure(channel::config::Config {
        timer: &lstimer0,
        duty_pct: 10,
        drive_mode: DriveMode::PushPull,
    }).expect("Failed to configure channel 0");

    // 5. 配置通道 1 (舵机)
    let mut servo_channel = ledc.channel(channel::Number::Channel1, servo_gpio);
    servo_channel.configure(channel::config::Config {
        timer: &lstimer1,
        duty_pct: 8,
        drive_mode: DriveMode::PushPull,
    }).expect("Failed to configure servo channel");

    println!("Breath LED initialized on GPIO 18");
    println!("Servo initialized on GPIO 16 with 50Hz PWM");

    loop {
        // 呼吸灯效果（梯度 1000ms）
        channel0.start_duty_fade(0, 100, 1000)
            .expect("Failed to start duty fade");
        while channel0.is_duty_fade_running() {
            Timer::after(Duration::from_millis(50)).await;
        }
        display_manager::update_display_content("Breath LED: Fading In +", 2, 0);
        // 从 100% 渐变到 0%（1000ms）
        channel0.start_duty_fade(100, 0, 1000)
            .expect("Failed to start duty fade");
        while channel0.is_duty_fade_running() {
            Timer::after(Duration::from_millis(50)).await;
        }
        display_manager::update_display_content("Breath LED: Fading Out -", 2, 0);
        
        // 舵机扫描
        // 50Hz PWM: 20ms 周期
        // 1ms  (5%) = 0 度   → set_duty(5)
        // 1.5ms (7.5%) = 90 度 → set_duty(8)
        // 2ms  (10%) = 180 度 → set_duty(10)
        
        println!("Servo: 0 degrees (1ms pulse width)");
        servo_channel.set_duty(5u8).ok();
        // servo_channel.set_duty_hw(410).ok();
        display_manager::update_display_content("Servo Angle: 0", 1, 0);
        Timer::after(Duration::from_millis(2000)).await;
        
        println!("Servo: 90 degrees (1.5ms pulse width)");
        servo_channel.set_duty(8u8).ok();
        // servo_channel.set_duty_hw(614).ok();
        display_manager::update_display_content("Servo Angle: 90", 1, 0);
        Timer::after(Duration::from_millis(2000)).await;
        
        println!("Servo: 180 degrees (2ms pulse width)");
        servo_channel.set_duty(10u8).ok();
        display_manager::update_display_content("Servo Angle: 180", 1, 0);
        Timer::after(Duration::from_millis(2000)).await;
    }
}

#[embassy_executor::task]
pub async fn display_task(i2c0: esp_hal::peripherals::I2C0<'static>, sda: Output<'static>, scl: Output<'static>) {
    // 0.96寸 OLED 使用 GPIO41(SDA) 和 GPIO42(SCL)
    // 128x32 分辨率 SSD1306 OLED 显示屏
    let i2c: I2c<'_, esp_hal::Async> = I2c::new(i2c0, Config::default())
        .expect("Failed to initialize I2C")
        .with_sda(sda)
        .with_scl(scl)
        .into_async();
    
    // 0.96寸 OLED 使用 GPIO47(SDA) 和 GPIO21(SCL)
    // 128x64 分辨率 SSD1306 OLED 显示屏
    // let i2c = I2c::new(peripherals.I2C0, Config::default())
    //     .expect("Failed to initialize I2C")
    //     .with_sda(peripherals.GPIO47)
    //     .with_scl(peripherals.GPIO21);
    println!("I2C initialized successfully on GPIO41(SDA) and GPIO42(SCL)");

    use ssd1306::{prelude::*, I2CDisplayInterface, Ssd1306};
    use embedded_graphics::{mono_font::ascii::FONT_5X8, pixelcolor::BinaryColor, prelude::*, text::Text, mono_font::MonoTextStyle};

    println!("Display task: Initializing SSD1306...");
    
    let interface = I2CDisplayInterface::new(i2c);
    let mut display = Ssd1306::new(interface, DisplaySize128x32, DisplayRotation::Rotate0)
        .into_buffered_graphics_mode();
    
    println!("Display task: Display object created, initializing...");
    if display.init().is_ok() {
        println!("Display task: Display initialized successfully");
        
        // 显示初始内容
        let _ = display.clear(BinaryColor::Off);
        let style = MonoTextStyle::new(&FONT_5X8, BinaryColor::On);
        let _ = Text::new("ESP32-S3", Point::new(0, 8), style).draw(&mut display);
        let _ = Text::new("OLED Ready", Point::new(0, 16), style).draw(&mut display);
        let _ = Text::new("Waiting...", Point::new(0, 24), style).draw(&mut display);
        let _ = display.flush();
        
        println!("Display task: Initial content displayed");
    } else {
        println!("ERROR: Failed to initialize display");
        return;
    }
    
    // 主循环：定期更新显示
    loop {
        Timer::after(Duration::from_millis(200)).await;
        
        // 获取全局显示内容
        let content = display_manager::get_display_content();
        
        // 更新OLED显示
        let _ = display.clear(BinaryColor::Off);
        let style = MonoTextStyle::new(&FONT_5X8, BinaryColor::On);
        
        // 显示四行文字（每行从各自的X位置开始）
        for line_idx in 0..4 {
            let text = content.line_str(line_idx);
            if !text.is_empty() {
                let x_pos = content.get_x_position(line_idx) as i32;
                let y_pos = 8 + (line_idx as i32) * 8;  // Y坐标：8, 16, 24, 32
                let _ = Text::new(text, Point::new(x_pos, y_pos), style).draw(&mut display);
            }
        }
        
        let _ = display.flush();
    }
}

// ======http client example start======
// 将 HTTP 请求部分移出主循环，避免阻塞主任务
// let mut rx_buffer = [0u8; 1536];
// let mut tx_buffer = [0u8; 1536];
// let mut socket = stack.get_socket(&mut rx_buffer, &mut tx_buffer);
// println!("Making HTTP request");
// socket.work();
// socket
//     .open(IpAddress::Ipv4(Ipv4Addr::new(142, 250, 185, 115)), 80)
//     .unwrap();
// socket
//     .write(b"GET / HTTP/1.0\r\nHost: www.mobile-j.de\r\n\r\n")
//     .unwrap();

// // ANCHOR: reponse
// let deadline = time::Instant::now() + HalDuration::from_millis(200);
// let mut buffer = [0u8; 512];
// while let Ok(len) = socket.read(&mut buffer) {
//     let to_print = unsafe { core::str::from_utf8_unchecked(&buffer[..len]) };
//     print!("{}", to_print);

//     if time::Instant::now() > deadline {
//         println!("Timeout");
//         break;
//     }
// }
// println!();
// // ANCHOR_END: reponse

// // ANCHOR: socket_close
// socket.disconnect();
// let deadline = time::Instant::now() + HalDuration::from_secs(5);
// while time::Instant::now() < deadline {
//     socket.work();
// }
// ======http client example end======