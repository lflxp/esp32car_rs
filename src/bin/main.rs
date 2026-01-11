#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]
#![deny(clippy::large_stack_frames)]

use esp_hal_smartled::SmartLedsAdapter;
use rustdemo1::{display_manager, wifi, haldemo};
use esp_hal::i2c::master::{Config, I2c};
use embassy_executor::Spawner;
use embassy_time::{Duration, Timer};
use esp_hal::clock::CpuClock;
use esp_hal::timer::timg::TimerGroup;
use esp_hal::gpio::{Level, Output, OutputConfig};
use esp_hal::ledc::Ledc;
use esp_hal::rmt::Rmt;
use esp_hal::time::Rate;

use esp_println::{println};
// use blocking_network_stack::Stack;

// use esp_radio::ble::controller::BleConnector;
use {esp_backtrace as _, esp_println as _};
extern crate alloc;
use alloc::format;


const SSID: &str = "HUAWEI-1BN78K";
const PASSWORD: &str = "lxp15998960996";

// const SSID: &str = "newifi_7584";
// const PASSWORD: &str = "17338385658";

// This creates a default app-descriptor required by the esp-idf bootloader.
// For more information see: <https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/system/app_image_format.html#application-description>
esp_bootloader_esp_idf::esp_app_desc!();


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

    // Extract peripherals
    let wifi_peripheral = peripherals.WIFI;
    let timg0_peripheral = peripherals.TIMG0;
    let gpio4 = peripherals.GPIO4;
    let gpio9 = peripherals.GPIO9;
    let gpio17 = peripherals.GPIO17;
    let gpio41 = peripherals.GPIO41;
    let gpio42 = peripherals.GPIO42;
    let gpio48 = peripherals.GPIO48;
    let i2c0 = peripherals.I2C0;
    let ledc_peripheral = peripherals.LEDC;
    let rmt_peripheral = peripherals.RMT;

    let timg0 = TimerGroup::new(timg0_peripheral);
    esp_rtos::start(timg0.timer0);

    println!("Embassy initialized!");

    // WIFI配置
    display_manager::update_display_content("Connecting to WiFi...", 0, 0);
    display_manager::update_display_content(&format!("SSID: {}", SSID), 1, 0);
    display_manager::update_display_content(&format!("Password: {}", PASSWORD), 2, 0);
    wifi::wifi_connect(SSID, PASSWORD, wifi_peripheral);

    println!("Start busy loop on main");

    // 初始化普通 LED (GPIO 17)
    let led = Output::new(gpio4, Level::Low, OutputConfig::default());
    spawner.spawn(haldemo::control_led(led)).unwrap();
    
    // 初始化硬件 LEDC 用于呼吸灯效果 (GPIO 18) 和舵机控制 (GPIO 16)
    let ledc = Ledc::new(ledc_peripheral);
    let breath_led = Output::new(gpio9, Level::Low, OutputConfig::default());
    let servo_gpio = Output::new(gpio17, Level::Low, OutputConfig::default());
    spawner.spawn(haldemo::led_breath_task(ledc, breath_led, servo_gpio)).unwrap();

    // 0.96寸 OLED 使用 GPIO41(SDA) 和 GPIO42(SCL)
    // 128x32 分辨率 SSD1306 OLED 显示屏
    let i2c: I2c<'_, esp_hal::Async> = I2c::new(i2c0, Config::default())
        .expect("Failed to initialize I2C")
        .with_sda(gpio41)
        .with_scl(gpio42)
        .into_async();
    
    // 0.96寸 OLED 使用 GPIO47(SDA) 和 GPIO21(SCL)
    // 128x64 分辨率 SSD1306 OLED 显示屏
    // let i2c = I2c::new(peripherals.I2C0, Config::default())
    //     .expect("Failed to initialize I2C")
    //     .with_sda(peripherals.GPIO47)
    //     .with_scl(peripherals.GPIO21);
    println!("I2C initialized successfully on GPIO41(SDA) and GPIO42(SCL)");
    
    // 启动显示任务
    spawner.spawn(haldemo::display_task(i2c)).unwrap();
    spawner.spawn(haldemo::run()).unwrap();

    // rgb
    let rmt = Rmt::new(rmt_peripheral,  Rate::from_mhz(80)).unwrap();
    // SmartLeds (RGB) 的安全性
    // 你使用了 unsafe 块和 addr_of_mut! 来获取静态 Buffer。在 Embassy 中，这是一个标准操作，但要注意 BUFFER 的大小。25 个 PulseCode 只能驱动 一个 RGB LED（WS2812 的一个位就需要多个 Pulse）。
    // 如果你是驱动一串 LED，Buffer 大小应该是 LED数量 * 24 + 1。
    // 如果你只驱动板载的一个 LED，25 是够的。
    static mut BUFFER: [esp_hal::rmt::PulseCode; 25] = [esp_hal::rmt::PulseCode(0); 25];
    let led = unsafe { 
        let buffer_ref = &mut *core::ptr::addr_of_mut!(BUFFER);
        SmartLedsAdapter::new(rmt.channel0, gpio48, buffer_ref)
    };

    spawner.spawn(haldemo::rgb_led(led)).unwrap();
    
    loop {
        println!("Hello world!");
        Timer::after(Duration::from_millis(1_000)).await;
    }

    // for inspiration have a look at the examples at https://github.com/esp-rs/esp-hal/tree/esp-hal-v~1.0/examples
}
