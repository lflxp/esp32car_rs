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
use esp_hal::gpio::{Level, Output, OutputConfig, Pull, Input, InputConfig};
use esp_hal::ledc::Ledc;
use esp_hal::i2c::master::{Config, I2c};

use esp_println::{println};
// use blocking_network_stack::Stack;

// use esp_radio::ble::controller::BleConnector;
use {esp_backtrace as _, esp_println as _};
extern crate alloc;
use alloc::format;


// const SSID: &str = "HUAWEI-1BN78K";
// const PASSWORD: &str = "lxp15998960996";

const SSID: &str = "newifi_7584";
const PASSWORD: &str = "17338385658";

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

    let timg0 = TimerGroup::new(timg0_peripheral);
    esp_rtos::start(timg0.timer0);

    println!("Embassy initialized!");

    // 0.96寸 OLED 使用 GPIO41(SDA) 和 GPIO42(SCL)
    // 128x32 分辨率 SSD1306 OLED 显示屏
    // 你把 GPIO 先封装成 Output 再传给 display_task（见 main.rs），但 I2C 通常需要直接使用外设的 pin（如 peripherals.GPIO41/42）由 I2C 驱动器复用，使用 Output 可能没有把引脚切到 I2C 模式，导致没有 I2C 总线活动。
    // 另一个更稳妥的做法是把 I2C 初始化放到 main，用正确的 pin（peripherals.GPIO41/GPIO42）创建 I2c，然后把 I2c 对象传给显示任务，这样更清晰也更可靠。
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

    // WIFI配置
    display_manager::update_display_content("Connecting to WiFi...", 0, 0);
    display_manager::update_display_content(&format!("SSID: {}", SSID), 1, 0);
    display_manager::update_display_content(&format!("Password: {}", PASSWORD), 2, 0);
    spawner.spawn(wifi::wifi_and_ble_connect(SSID, PASSWORD, wifi_peripheral, bt_peripheral)).unwrap(); 

    println!("Start busy loop on main");

    // 初始化普通 LED (GPIO 17)
    // let led = Output::new(gpio4, Level::Low, OutputConfig::default());
    // spawner.spawn(haldemo::control_led(led)).unwrap();
    
    // 初始化硬件 LEDC 用于呼吸灯效果 (GPIO 18) 和舵机控制 (GPIO 16)
    let ledc = Ledc::new(ledc_peripheral);
    let breath_led = Output::new(gpio9, Level::Low, OutputConfig::default());
    let servo_gpio = Output::new(gpio17, Level::Low, OutputConfig::default());
    spawner.spawn(haldemo::led_breath_task(ledc, breath_led, servo_gpio)).unwrap();
    
    spawner.spawn(haldemo::run()).unwrap();

    // 初始化 RGB LED (GPIO 48)
    let rgb_led_pin = Output::new(gpio48, Level::Low, OutputConfig::default());
    spawner.spawn(haldemo::rgb_led(rmt_peripheral, rgb_led_pin)).unwrap();

    // 初始化按键（GPIO40，上拉输入模式）
    let btn = Input::new(gpio40, InputConfig::default().with_pull(Pull::Up));

    // 初始化计数器
    let mut counter: u32 = 0;
    // 记录上一次按键状态，用于检测边沿
    let mut last_btn_state = btn.is_high();

    println!("按钮计数功能已启动！");
    println!("初始计数值：{}", counter);
    // 在需要使用update_led的地方添加状态变量
    // let mut led_current_state = false; // 初始状态为低电平

    // // 调用时传入状态引用
    // update_led(&mut led, option, &mut led_current_state);

    loop {
        // 读取当前按钮状态
        let current_btn_state = btn.is_high();
        
        // 检测下降沿（按钮被按下）
        if last_btn_state && !current_btn_state {
            counter += 1; // 计数器递增
            println!("按钮被按下！当前计数值：{}", counter);
            
            // 更新显示屏上的计数值
            display_manager::update_display_content(&format!("Count: {}", counter), 0, 0);
        }
        
        // 更新上一次按钮状态
        last_btn_state = current_btn_state;
        
        // 延迟一段时间以避免重复触发
        Timer::after(Duration::from_millis(50)).await;
    }

    // for inspiration have a look at the examples at https://github.com/esp-rs/esp-hal/tree/esp-hal-v~1.0/examples
}


/// 根据当前选项更新LED状态（示例：不同选项对应不同LED状态）
fn update_led(led: &mut Output<'_>, option: u8, led_state: &mut bool) {
    match option {
        0 => {
            led.set_level(Level::Low);
            *led_state = false;    // 选项0：LED灭
        },
        1 => {
            led.set_level(Level::High);
            *led_state = true;     // 选项1：LED亮
        },
        2 => {
            // 根据当前状态翻转LED
            if *led_state {
                led.set_level(Level::Low);
                *led_state = false;
            } else {
                led.set_level(Level::High);
                *led_state = true;
            }
        },
        _ => {
            led.set_level(Level::Low);
            *led_state = false;
        },
    }
}