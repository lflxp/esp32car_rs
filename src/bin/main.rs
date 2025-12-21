#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]
#![deny(clippy::large_stack_frames)]

use defmt::info;
use embassy_executor::Spawner;
use embassy_time::{Duration, Timer};
use esp_hal::clock::CpuClock;
use esp_hal::timer::timg::TimerGroup;
use esp_hal::gpio::{Level, Output, OutputConfig};
use esp_hal::ledc::{channel, timer, Ledc, LowSpeed, LSGlobalClkSource};
use esp_hal::ledc::channel::ChannelIFace;
use esp_hal::ledc::timer::TimerIFace;
use esp_hal::gpio::DriveMode;
use esp_radio::ble::controller::BleConnector;
use {esp_backtrace as _, esp_println as _};
// use rustdemo1::display;

extern crate alloc;

// This creates a default app-descriptor required by the esp-idf bootloader.
// For more information see: <https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/system/app_image_format.html#application-description>
esp_bootloader_esp_idf::esp_app_desc!();

#[embassy_executor::task]
async fn run() {
    loop {
        esp_println::println!("Hello world from embassy!");
        Timer::after(Duration::from_millis(1_000)).await;
    }
}

#[embassy_executor::task]
async fn control_led(
    mut led: Output<'static>
) {
    loop {
        esp_println::println!("LED on");
        led.set_high();
        Timer::after(Duration::from_millis(500)).await;
        esp_println::println!("LED off");
        led.set_low();
        Timer::after(Duration::from_millis(500)).await; 
    }
}

#[embassy_executor::task]
async fn control_led16(mut led: Output<'static>) {
    loop {
        esp_println::println!("LED16 on");
        led.set_high();
        Timer::after(Duration::from_millis(1000)).await;
        esp_println::println!("LED16 off");
        led.set_low();
        Timer::after(Duration::from_millis(1000)).await; 
    }
}

#[embassy_executor::task]
async fn led_breath_task(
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

    esp_println::println!("Breath LED initialized on GPIO 18");
    esp_println::println!("Servo initialized on GPIO 16 with 50Hz PWM");

    loop {
        // 呼吸灯效果（梯度 1000ms）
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
        
        // 舵机扫描
        // 50Hz PWM: 20ms 周期
        // 1ms  (5%) = 0 度   → set_duty(5)
        // 1.5ms (7.5%) = 90 度 → set_duty(8)
        // 2ms  (10%) = 180 度 → set_duty(10)
        
        esp_println::println!("Servo: 0 degrees (1ms pulse width)");
        servo_channel.set_duty(5u8).ok();
        Timer::after(Duration::from_millis(2000)).await;
        
        esp_println::println!("Servo: 90 degrees (1.5ms pulse width)");
        servo_channel.set_duty(8u8).ok();
        Timer::after(Duration::from_millis(2000)).await;
        
        esp_println::println!("Servo: 180 degrees (2ms pulse width)");
        servo_channel.set_duty(10u8).ok();
        Timer::after(Duration::from_millis(2000)).await;
    }
}

#[embassy_executor::task]
async fn display_task(_i2c_ptr: usize) {
    info!("Display task running");
    
    loop {
        Timer::after(Duration::from_secs(1)).await;
    }
}

#[allow(
    clippy::large_stack_frames,
    reason = "it's not unusual to allocate larger buffers etc. in main"
)]
#[esp_rtos::main]
async fn main(spawner: Spawner) -> ! {
    // generator version: 1.1.0

    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

    esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: 73744);
    // COEX needs more RAM - so we've added some more
    esp_alloc::heap_allocator!(size: 64 * 1024);

    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0);

    info!("Embassy initialized!");

    let radio_init = esp_radio::init().expect("Failed to initialize Wi-Fi/BLE controller");
    let (mut _wifi_controller, _interfaces) =
        esp_radio::wifi::new(&radio_init, peripherals.WIFI, Default::default())
            .expect("Failed to initialize Wi-Fi controller");
    let _connector = BleConnector::new(&radio_init, peripherals.BT, Default::default());

    // 初始化普通 LED (GPIO 17)
    let led = Output::new(peripherals.GPIO17, Level::Low, OutputConfig::default());
    spawner.spawn(control_led(led)).unwrap();
    
    // 初始化硬件 LEDC 用于呼吸灯效果 (GPIO 18) 和舵机控制 (GPIO 16)
    let ledc = Ledc::new(peripherals.LEDC);
    let breath_led = Output::new(peripherals.GPIO18, Level::Low, OutputConfig::default());
    let servo_gpio = Output::new(peripherals.GPIO16, Level::Low, OutputConfig::default());
    spawner.spawn(led_breath_task(ledc, breath_led, servo_gpio)).unwrap();
    
    // ========================================
    // 初始化 I2C 用于 SSD1306 显示屏
    // ========================================
    // ⚠️  重要：I2C 需要上拉电阻！
    // 
    // 如果程序卡在 "[INIT] Clearing buffer and attempting to display..."，
    // 说明 I2C 通信失败。最常见的原因是缺少上拉电阻。
    //
    // 必须在 SDA 和 SCL 线上各焊接一个 4.7kΩ 或 10kΩ 电阻到 VCC(3.3V)：
    //
    //        ┌─── SDA ─── GPIO 41
    //        │
    //   VCC ─┼─ 4.7k Ω ─┤
    //   3.3V │           ├─── LCD
    //        │           │
    //        └─ 4.7k Ω ─┼─── GPIO 42
    //        │   SCL     │
    //       GND ─────────┴─── GND
    //
    // 如果没有这两个电阻，I2C 无法工作！
    // ========================================
    // ESP32-S3 I2C 的硬件默认映射：
    // I2C0: SDA=GPIO41, SCL=GPIO42（目前使用的配置）
    // I2C1: SDA=GPIO8,  SCL=GPIO9  （可选）
    // ========================================
    
    // 暂时注释显示屏 - 诊断硬件问题
    // let i2c_freq = 100; // I2C 频率（kHz）：50, 100, 200, 400
    // let i2c_config = esp_hal::i2c::master::Config::default()
    //     .with_frequency(esp_hal::time::Rate::from_khz(i2c_freq));
    
    // match esp_hal::i2c::master::I2c::new(peripherals.I2C0, i2c_config) {
    //     Ok(i2c) => {
    //         esp_println::println!("I2C initialized with GPIO {} (SDA) and GPIO {} (SCL) at {} kHz", 41, 42, i2c_freq);
    //         match display::init_display(i2c) {
    //             Ok(mut display_inst) => {
    //                 info!("Display initialized and displaying text");
    //                 // 显示初始信息
    //                 let _ = display::display_text_lines(&mut display_inst, &["SSD1306", "GPIO 41/42"]);
    //             }
    //             Err(_) => {
    //                 esp_println::println!("Failed to init display");
    //             }
    //         }
    //     }
    //     Err(e) => {
    //         esp_println::println!("Failed to create I2C: {:?}", e);
    //     }
    // }
    
    // 启动显示任务
    // spawner.spawn(display_task(0)).unwrap();
    
    // TODO: Spawn some tasks
    // let _ = spawner;
    spawner.spawn(run()).unwrap();

    loop {
        info!("Hello world!");
        Timer::after(Duration::from_secs(1)).await;
    }

    // for inspiration have a look at the examples at https://github.com/esp-rs/esp-hal/tree/esp-hal-v~1.0/examples
}