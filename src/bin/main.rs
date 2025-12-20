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
use esp_radio::ble::controller::BleConnector;
use {esp_backtrace as _, esp_println as _};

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
    mut led: Output<'static>,
) {
    // 软件 PWM 实现呼吸灯效果
    // 占空比范围 0-255（表示 LED 亮度）
    let max_duty = 255;
    let min_duty = 0;
    let mut duty = min_duty;
    let mut step = 5;

    // 每个呼吸周期的总时间（毫秒）
    let cycle_interval_ms = 10;

    loop {
        // 更新占空比
        duty = (duty as i16 + step) as u8;

        // 占空比超出范围时反向
        if duty >= max_duty {
            duty = max_duty;
            step = -5;
        } else if duty <= min_duty {
            duty = min_duty;
            step = 5;
        }

        // 软件 PWM：根据占空比控制 LED 开关
        // 在一个时间周期内，LED 亮的时间比例 = duty / 256
        let on_time_us = (duty as u32 * cycle_interval_ms as u32 * 1000) / 256;
        let off_time_us = (cycle_interval_ms as u32 * 1000) - on_time_us;

        // LED 点亮
        led.set_high();
        Timer::after(Duration::from_micros(on_time_us as u64)).await;

        // LED 熄灭
        led.set_low();
        Timer::after(Duration::from_micros(off_time_us as u64)).await;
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

    // 初始化普通 LED
    let led = Output::new(peripherals.GPIO17, Level::Low, OutputConfig::default());
    spawner.spawn(control_led(led)).unwrap();
    let led16 = Output::new(peripherals.GPIO16, Level::Low, OutputConfig::default());
    spawner.spawn(control_led16(led16)).unwrap();
    
    // 初始化 GPIO4 用于呼吸灯效果
    let breath_led = Output::new(peripherals.GPIO18, Level::Low, OutputConfig::default());
    spawner.spawn(led_breath_task(breath_led)).unwrap();
    
    // TODO: Spawn some tasks
    // let _ = spawner;
    spawner.spawn(run()).unwrap();

    loop {
        info!("Hello world!");
        Timer::after(Duration::from_secs(1)).await;
    }

    // for inspiration have a look at the examples at https://github.com/esp-rs/esp-hal/tree/esp-hal-v~1.0/examples
}
