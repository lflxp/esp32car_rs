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
    ledc: Ledc<'static>,
    led_gpio: esp_hal::gpio::Output<'static>,
) {
    // 使用硬件 LEDC 实现呼吸灯效果（比软件 PWM 更高效）
    
    // 1. 配置全局慢速时钟
    let mut ledc = ledc;
    ledc.set_global_slow_clock(LSGlobalClkSource::APBClk);

    // 2. 配置定时器
    let mut lstimer0 = ledc.timer::<LowSpeed>(timer::Number::Timer0);
    lstimer0.configure(timer::config::Config {
        duty: timer::config::Duty::Duty5Bit,
        clock_source: timer::LSClockSource::APBClk,
        frequency: esp_hal::time::Rate::from_khz(24),
    }).expect("Failed to configure timer");

    // 3. 配置通道
    let mut channel0 = ledc.channel(channel::Number::Channel0, led_gpio);
    channel0.configure(channel::config::Config {
        timer: &lstimer0,
        duty_pct: 10,
        drive_mode: DriveMode::PushPull,
    }).expect("Failed to configure channel");

    // 4. 使用 PWM Fade 实现平滑的呼吸效果
    loop {
        // 从 0% 渐变到 100%（1000ms）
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
    
    // 初始化硬件 LEDC 用于呼吸灯效果
    let ledc = Ledc::new(peripherals.LEDC);
    let breath_led = Output::new(peripherals.GPIO18, Level::Low, OutputConfig::default());
    spawner.spawn(led_breath_task(ledc, breath_led)).unwrap();
    
    // TODO: Spawn some tasks
    // let _ = spawner;
    spawner.spawn(run()).unwrap();

    loop {
        info!("Hello world!");
        Timer::after(Duration::from_secs(1)).await;
    }

    // for inspiration have a look at the examples at https://github.com/esp-rs/esp-hal/tree/esp-hal-v~1.0/examples
}
