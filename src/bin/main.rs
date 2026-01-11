#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]
#![deny(clippy::large_stack_frames)]

use rustdemo1::{display_manager, wifi, haldemo};
use embassy_executor::Spawner;
use embassy_time::{Duration, Timer};
use esp_hal::clock::CpuClock;
use esp_hal::timer::timg::TimerGroup;
use esp_hal::gpio::{Level, Output, OutputConfig};
use esp_hal::ledc::Ledc;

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
    // let gpio47 = peripherals.GPIO47;
    // let gpio21 = peripherals.GPIO21;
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
    
    // 初始化 OLED 显示屏任务
    // 启动显示任务
    // 目前gpio41和gpio42用于I2C0的SDA和SCL
    // 不能动态传递GPIO，需要在haldemo.rs中直接使用peripherals::GPIO41等
    let sda = Output::new(gpio41, Level::Low, OutputConfig::default());
    let scl = Output::new(gpio42, Level::Low, OutputConfig::default());
    // let sda = Output::new(gpio47, Level::Low, OutputConfig::default());
    // let scl = Output::new(gpio21, Level::Low, OutputConfig::default());
    spawner.spawn(haldemo::display_task(i2c0, sda, scl)).unwrap();
    spawner.spawn(haldemo::run()).unwrap();

    // 初始化 RGB LED (GPIO 48)
    let rgb_led_pin = Output::new(gpio48, Level::Low, OutputConfig::default());
    spawner.spawn(haldemo::rgb_led(rmt_peripheral, rgb_led_pin)).unwrap();
    
    loop {
        println!("Hello world!");
        Timer::after(Duration::from_millis(1_000)).await;
    }

    // for inspiration have a look at the examples at https://github.com/esp-rs/esp-hal/tree/esp-hal-v~1.0/examples
}
