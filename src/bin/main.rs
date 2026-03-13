use std::thread;
use std::time::Duration;
use std::sync::atomic::{AtomicU32, Ordering};

use anyhow::Result;
use esp_idf_hal::gpio::*;
use esp_idf_hal::i2c::{I2cConfig, I2cDriver};
use esp_idf_hal::peripherals::Peripherals;
use esp_idf_hal::prelude::*;
use esp_idf_hal::units::Hertz;

use esp_idf_svc::eventloop::EspSystemEventLoop;
use esp_idf_svc::log::EspLogger;
use esp_idf_svc::nvs::EspDefaultNvsPartition;
use esp_idf_svc::wifi::{BlockingWifi, EspWifi, Configuration, ClientConfiguration, AuthMethod};

use embedded_graphics::{
    mono_font::ascii::FONT_5X8,
    pixelcolor::BinaryColor,
    prelude::*,
    text::Text,
    mono_font::MonoTextStyle,
};
use ssd1306::{prelude::*, I2CDisplayInterface, Ssd1306};

use log::{info, warn, error};

use rustdemo1::display_manager;

const SSID: &str = "HUAWEI-1BN78K";
const PASSWORD: &str = "lxp15998960996";

static COUNTER: AtomicU32 = AtomicU32::new(0);

fn main() -> Result<()> {
    esp_idf_sys::link_patches();
    EspLogger::initialize_default();
    
    info!("ESP32-S3 STD Demo Starting...");
    
    let peripherals = Peripherals::take().unwrap();
    let sysloop = EspSystemEventLoop::take()?;
    let nvs_partition = EspDefaultNvsPartition::take()?;
    
    // ========== I2C OLED 显示 ==========
    info!("Initializing I2C for OLED...");
    let i2c = I2cDriver::new(
        peripherals.i2c0,
        peripherals.pins.gpio41,
        peripherals.pins.gpio42,
        &I2cConfig::new().baudrate(Hertz(400_000)),
    )?;
    
    let _display_thread = thread::Builder::new()
        .stack_size(4096)
        .spawn(move || {
            if let Err(e) = display_task(i2c) {
                error!("Display task failed: {:?}", e);
            }
        })?;
    
    display_manager::update_display_content("ESP32-S3 STD Mode", 0, 0);
    display_manager::update_display_content("Initializing...", 1, 0);
    
    // ========== WiFi 连接 ==========
    info!("Starting WiFi connection...");
    display_manager::update_display_content("WiFi Connecting...", 2, 0);
    display_manager::update_display_content(&format!("SSID: {}", SSID), 3, 0);
    
    match connect_wifi(peripherals.modem, sysloop, nvs_partition) {
        Ok(ip) => {
            info!("WiFi connected! IP: {}", ip);
            display_manager::update_display_content(&format!("IP: {}", ip), 2, 0);
        }
        Err(e) => {
            warn!("WiFi connection failed: {:?}", e);
            display_manager::update_display_content("WiFi Failed", 2, 0);
        }
    }
    
    // ========== 呼吸灯 (GPIO9 PWM 模拟) ==========
    info!("Initializing breathing LED on GPIO9...");
    let breath_pin = peripherals.pins.gpio9.into_output()?;
    
    let _led_thread = thread::Builder::new()
        .stack_size(4096)
        .spawn(move || {
            if let Err(e) = breathing_led_task(breath_pin) {
                error!("LED task failed: {:?}", e);
            }
        })?;
    
    // ========== 舵机 (GPIO17 PWM 模拟) ==========
    info!("Initializing servo on GPIO17...");
    let servo_pin = peripherals.pins.gpio17.into_output()?;
    
    let _servo_thread = thread::Builder::new()
        .stack_size(4096)
        .spawn(move || {
            if let Err(e) = servo_task(servo_pin) {
                error!("Servo task failed: {:?}", e);
            }
        })?;
    
    // ========== 按钮 + RGB LED ==========
    info!("Initializing buttons and RGB LED...");
    
    let up_pin = peripherals.pins.gpio40.into_input()?;
    let zero_pin = peripherals.pins.gpio0.into_input()?;
    let down_pin = peripherals.pins.gpio39.into_input()?;
    let rgb_pin = peripherals.pins.gpio48.into_output()?;
    
    let _btn_thread = thread::Builder::new()
        .stack_size(4096)
        .spawn(move || {
            if let Err(e) = button_and_rgb_task(up_pin, zero_pin, down_pin, rgb_pin) {
                error!("Button task failed: {:?}", e);
            }
        })?;
    
    // ========== 主循环心跳 ==========
    info!("Main loop started");
    let mut counter = 0u32;
    loop {
        counter = counter.wrapping_add(1);
        info!("Main loop iteration {}", counter);
        thread::sleep(Duration::from_secs(5));
    }
}

// ========== OLED 显示任务 ==========
fn display_task(i2c: I2cDriver<'static>) -> Result<()> {
    info!("Display task: Initializing SSD1306...");
    
    let interface = I2CDisplayInterface::new(i2c);
    let mut display = Ssd1306::new(interface, DisplaySize128x32, DisplayRotation::Rotate0)
        .into_buffered_graphics_mode();
    
    display.init()?;
    info!("Display task: Display initialized successfully");
    
    let style = MonoTextStyle::new(&FONT_5X8, BinaryColor::On);
    
    loop {
        let content = display_manager::get_display_content();
        
        display.clear(BinaryColor::Off)?;
        
        for line_idx in 0..4 {
            let text = content.line_str(line_idx);
            if !text.is_empty() {
                let x_pos = content.get_x_position(line_idx) as i32;
                let y_pos = 8 + (line_idx as i32) * 8;
                Text::new(text, Point::new(x_pos, y_pos), style).draw(&mut display)?;
            }
        }
        
        display.flush()?;
        thread::sleep(Duration::from_millis(200));
    }
}

// ========== 呼吸灯任务 (软件 PWM 模拟) ==========
fn breathing_led_task(mut pin: Gpio9<Output>) -> Result<()> {
    info!("Breathing LED task: Starting...");
    
    loop {
        // 渐亮
        for i in 0..=100 {
            let on_time = i * 10;
            let off_time = 1000 - on_time;
            for _ in 0..10 {
                pin.set_high()?;
                thread::sleep(Duration::from_micros(on_time as u64));
                pin.set_low()?;
                thread::sleep(Duration::from_micros(off_time as u64));
            }
        }
        display_manager::update_display_content("Breath: Fading In +", 1, 0);
        
        // 渐暗
        for i in (0..=100).rev() {
            let on_time = i * 10;
            let off_time = 1000 - on_time;
            for _ in 0..10 {
                pin.set_high()?;
                thread::sleep(Duration::from_micros(on_time as u64));
                pin.set_low()?;
                thread::sleep(Duration::from_micros(off_time as u64));
            }
        }
        display_manager::update_display_content("Breath: Fading Out -", 1, 0);
    }
}

// ========== 舵机任务 (软件 PWM 模拟 50Hz) ==========
fn servo_task(mut pin: Gpio17<Output>) -> Result<()> {
    info!("Servo task: Starting...");
    
    loop {
        // 0度 (1ms pulse, 20ms period)
        info!("Servo: 0 degrees");
        for _ in 0..50 {
            pin.set_high()?;
            thread::sleep(Duration::from_micros(1000));
            pin.set_low()?;
            thread::sleep(Duration::from_micros(19000));
        }
        display_manager::update_display_content("Servo: 0 deg", 2, 0);
        thread::sleep(Duration::from_millis(500));
        
        // 90度 (1.5ms pulse)
        info!("Servo: 90 degrees");
        for _ in 0..50 {
            pin.set_high()?;
            thread::sleep(Duration::from_micros(1500));
            pin.set_low()?;
            thread::sleep(Duration::from_micros(18500));
        }
        display_manager::update_display_content("Servo: 90 deg", 2, 0);
        thread::sleep(Duration::from_millis(500));
        
        // 180度 (2ms pulse)
        info!("Servo: 180 degrees");
        for _ in 0..50 {
            pin.set_high()?;
            thread::sleep(Duration::from_micros(2000));
            pin.set_low()?;
            thread::sleep(Duration::from_micros(18000));
        }
        display_manager::update_display_content("Servo: 180 deg", 2, 0);
        thread::sleep(Duration::from_millis(500));
    }
}

// ========== 按钮 + RGB LED 任务 ==========
fn button_and_rgb_task(
    up_pin: Gpio40<Input>,
    zero_pin: Gpio0<Input>,
    down_pin: Gpio39<Input>,
    mut rgb_pin: Gpio48<Output>,
) -> Result<()> {
    info!("Button task: Starting...");
    
    let mut rgb_state = false;
    let mut counter_val: u32 = 0;
    
    let mut last_up = up_pin.is_high();
    let mut last_zero = zero_pin.is_high();
    let mut last_down = down_pin.is_high();
    
    info!("Button task: Ready, waiting for input");
    
    loop {
        let current_up = up_pin.is_high();
        let current_zero = zero_pin.is_high();
        let current_down = down_pin.is_high();
        
        // UP 按钮：计数递增 + RGB 切换
        if last_up && !current_up {
            counter_val = counter_val.wrapping_add(1);
            info!("Button UP pressed, counter: {}", counter_val);
            
            // RGB LED 切换
            rgb_state = !rgb_state;
            if rgb_state {
                rgb_pin.set_high()?;
            } else {
                rgb_pin.set_low()?;
            }
            
            display_manager::update_display_content(&format!("Count Up: {}", counter_val), 0, 0);
            display_manager::update_display_content(&format!("RGB: {}", if rgb_state { "ON" } else { "OFF" }), 3, 0);
        }
        
        // ZERO 按钮：计数递减 + RGB 切换
        if last_zero && !current_zero {
            counter_val = counter_val.wrapping_sub(1);
            info!("Button ZERO pressed, counter: {}", counter_val);
            
            rgb_state = !rgb_state;
            if rgb_state {
                rgb_pin.set_high()?;
            } else {
                rgb_pin.set_low()?;
            }
            
            display_manager::update_display_content(&format!("Count Down: {}", counter_val), 0, 0);
            display_manager::update_display_content(&format!("RGB: {}", if rgb_state { "ON" } else { "OFF" }), 3, 0);
        }
        
        // DOWN 按钮：计数重置
        if last_down && !current_down {
            counter_val = 0;
            info!("Button DOWN pressed, counter reset to 0");
            display_manager::update_display_content("Count Reset: 0", 0, 0);
        }
        
        last_up = current_up;
        last_zero = current_zero;
        last_down = current_down;
        
        thread::sleep(Duration::from_millis(50));
    }
}

// ========== WiFi 连接 ==========
fn connect_wifi(
    modem: esp_idf_hal::modem::Modem,
    sysloop: EspSystemEventLoop,
    nvs_partition: EspDefaultNvsPartition,
) -> Result<std::net::Ipv4Addr> {
    info!("WiFi: Initializing...");
    
    let wifi = BlockingWifi::wrap(
        EspWifi::new(modem, sysloop.clone(), Some(nvs_partition))?,
        sysloop,
    )?;
    
    info!("WiFi: Setting configuration...");
    wifi.set_configuration(&Configuration::Client(ClientConfiguration {
        ssid: SSID.try_into()?,
        password: PASSWORD.try_into()?,
        auth_method: AuthMethod::WPA2Personal,
        ..Default::default()
    }))?;
    
    info!("WiFi: Starting...");
    wifi.start()?;
    
    info!("WiFi: Connecting...");
    wifi.connect()?;
    
    info!("WiFi: Waiting for IP...");
    wifi.wait_netif_up()?;
    
    let ip_info = wifi.wifi().sta_netif().get_ip_info()?;
    info!("WiFi: Connected! IP: {}", ip_info.ip);
    
    Ok(ip_info.ip)
}
