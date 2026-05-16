#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]
#![deny(clippy::large_stack_frames)]

use rustdemo1::{display_manager, wifi, haldemo, esp_now};
use embassy_executor::Spawner;
use embassy_time::{Duration, Timer};
use esp_hal::clock::CpuClock;
use esp_hal::timer::timg::TimerGroup;
use esp_hal::gpio::{Level, Output, OutputConfig, Pull, Input, InputConfig};
use esp_hal::ledc::Ledc;
use esp_hal::i2c::master::{Config, I2c};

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
// #[embassy_executor::main]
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
    let gpio0 = peripherals.GPIO0;
    let gpio39 = peripherals.GPIO39;
    let gpio17 = peripherals.GPIO17;
    let gpio40 = peripherals.GPIO40;
    let gpio41 = peripherals.GPIO41;
    let gpio42 = peripherals.GPIO42;
    // let gpio47 = peripherals.GPIO47;
    // let gpio21 = peripherals.GPIO21;
    let gpio48 = peripherals.GPIO48;
    let i2c0 = peripherals.I2C0;
    let ledc_peripheral = peripherals.LEDC;
    let rmt_peripheral = peripherals.RMT;
    let bt_peripheral = peripherals.BT;
    // lcd
    let gpio18 = peripherals.GPIO18;
    let gpio23 = peripherals.GPIO21;
    // TB6612 电机驱动引脚
    let gpio5 = peripherals.GPIO5;
    let gpio6 = peripherals.GPIO6;
    let gpio7 = peripherals.GPIO7;
    let gpio8 = peripherals.GPIO8;
    let gpio10 = peripherals.GPIO10;
    let gpio11 = peripherals.GPIO11;
    let gpio12 = peripherals.GPIO12;

    let timg0 = TimerGroup::new(timg0_peripheral);
    esp_rtos::start(timg0.timer0);

    println!("Embassy initialized!");

    // 0.96寸 OLED 使用 GPIO41(SDA) 和 GPIO42(SCL)
    // 128x32 分辨率 SSD1306 OLED 显示屏
    // 你把 GPIO 先封装成 Output 再传给 display_task（见 main.rs），但 I2C 通常需要直接使用外设的 pin（如 peripherals.GPIO41/42）由 I2C 驱动器复用，使用 Output 可能没有把引脚切到 I2C 模式，导致没有 I2C 总线活动。
    // 另一个更稳妥的做法是把 I2C 初始化放到 main，用正确的 pin（peripherals.GPIO41/GPIO42）创建 I2c，然后把 I2c 对象传给显示任务，这样更清晰也更可靠。
    let i2c: I2c<'_, esp_hal::Async> = I2c::new(i2c0, Config::default())
        .expect("Failed to initialize I2C")
        .with_sda(gpio46)
        .with_scl(gpio20)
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

    // WIFI配置
    display_manager::update_display_content("Connecting to WiFi...", 0, 0);
    display_manager::update_display_content(&format!("SSID: {}", SSID), 1, 0);
    display_manager::update_display_content(&format!("Password: {}", PASSWORD), 2, 0);
    // spawner.spawn(wifi::wifi_and_ble_connect(SSID, PASSWORD, wifi_peripheral, bt_peripheral)).unwrap(); 

    println!("Start busy loop on main");

    let esp_now_led = Output::new(gpio4, Level::Low, OutputConfig::default());
    spawner.spawn(rustdemo1::esp_now::esp_now_led_control_task(esp_now_led)).unwrap();
    println!("ESP-NOW LED control task spawned on GPIO4");
    
    spawner.spawn(rustdemo1::mqtt::esp_now_only_task(wifi_peripheral)).unwrap();
    println!("ESP-NOW only task spawned");

    let ledc = Ledc::new(ledc_peripheral);
    let breath_gpio = Output::new(gpio9, Level::Low, OutputConfig::default());
    let servo_gpio = Output::new(gpio17, Level::Low, OutputConfig::default());
    spawner.spawn(rustdemo1::esp_now::esp_now_ledc_combined_task(ledc, breath_gpio, servo_gpio)).unwrap();
    println!("ESP-NOW LEDC combined task spawned (Breath GPIO9 + Servo GPIO17)");

    let rgb_gpio = Output::new(gpio48, Level::Low, OutputConfig::default());
    spawner.spawn(rustdemo1::esp_now::esp_now_rgb_control_task(rmt_peripheral, rgb_gpio)).unwrap();
    println!("ESP-NOW RGB LED control task spawned on GPIO48");

    // TB6612 电机驱动初始化
    // GPIO5 -> AIN1 (电机A方向控制1)
    // GPIO6 -> AIN2 (电机A方向控制2)
    // GPIO7 -> PWMA (电机A PWM速度控制)
    // GPIO8 -> BIN1 (电机B方向控制1)
    // GPIO10 -> BIN2 (电机B方向控制2)
    // GPIO11 -> PWMB (电机B PWM速度控制)
    // GPIO12 -> STBY (待机控制，可选)
    let motor_ain1 = Output::new(gpio5, Level::Low, OutputConfig::default());
    let motor_ain2 = Output::new(gpio6, Level::Low, OutputConfig::default());
    let motor_pwma = Output::new(gpio7, Level::Low, OutputConfig::default());
    let motor_bin1 = Output::new(gpio8, Level::Low, OutputConfig::default());
    let motor_bin2 = Output::new(gpio10, Level::Low, OutputConfig::default());
    let motor_pwmb = Output::new(gpio11, Level::Low, OutputConfig::default());
    let motor_stby = Some(Output::new(gpio12, Level::Low, OutputConfig::default()));
    
    spawner.spawn(rustdemo1::tb6612::tb6612_motor_control_task(
        motor_ain1, motor_ain2, motor_pwma,
        motor_bin1, motor_bin2, motor_pwmb,
        motor_stby
    )).unwrap();
    println!("TB6612 Motor control task spawned (GPIO5-12)");

    // MQTT 相关代码（已注释，保留供后续使用）
    // let mqtt_led = Output::new(gpio4, Level::Low, OutputConfig::default());
    // spawner.spawn(rustdemo1::mqtt::mqtt_led_control_task(mqtt_led)).unwrap();
    // println!("MQTT + ESP-NOW LED control task spawned on GPIO4");
    // 
    // spawner.spawn(rustdemo1::mqtt::wifi_mqtt_task(SSID, PASSWORD, wifi_peripheral)).unwrap();
    // println!("WiFi + MQTT + ESP-NOW task spawned");

    // 初始化普通 LED (GPIO 17)
    // let led = Output::new(gpio4, Level::Low, OutputConfig::default());
    // spawner.spawn(haldemo::control_led(led)).unwrap();
    
    // 原呼吸灯任务已由 ESP-NOW LEDC 合并任务替代
    // let ledc = Ledc::new(ledc_peripheral);
    // let breath_led = Output::new(gpio9, Level::Low, OutputConfig::default());
    // let servo_gpio = Output::new(gpio17, Level::Low, OutputConfig::default());
    // spawner.spawn(haldemo::led_breath_task(ledc, breath_led, servo_gpio)).unwrap();
    
    // spawner.spawn(haldemo::run()).unwrap();

    // 初始化 RGB LED (GPIO 48) - 已由 ESP-NOW RGB 控制任务替代
    // let rgb_led_pin = Output::new(gpio48, Level::Low, OutputConfig::default());
    // spawner.spawn(haldemo::rgb_led(rmt_peripheral, rgb_led_pin)).unwrap();

    // 初始化按键（GPIO40，上拉输入模式）- RMT 已用于 ESP-NOW RGB 控制
    let up = Input::new(gpio40, InputConfig::default().with_pull(Pull::Up));
    let zero = Input::new(gpio0, InputConfig::default().with_pull(Pull::Up));
    let down = Input::new(gpio39, InputConfig::default().with_pull(Pull::Up));
    // 按键任务暂时禁用，因为 RMT 已用于 ESP-NOW RGB 控制
    // spawner.spawn(haldemo::control_btn(up, zero, down, rmt_peripheral, rgb_led_pin)).unwrap();
    let _ = (up, zero, down);

    loop {
        println!("Hello World!");
        // 延迟一段时间以避免重复触发
        Timer::after(Duration::from_millis(100_050)).await;
    }

    // for inspiration have a look at the examples at https://github.com/esp-rs/esp-hal/tree/esp-hal-v~1.0/examples
}
