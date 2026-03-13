use std::thread;
use std::time::Duration;

use anyhow::Result;
use esp_idf_hal::gpio::*;
use esp_idf_hal::i2c::{I2cConfig, I2cDriver};
use esp_idf_hal::ledc::{LedcChannelDriver, LedcTimerDriver, LedcDriver};
use esp_idf_hal::ledc::config::TimerConfig;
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

fn main() -> Result<()> {
    esp_idf_sys::link_patches();
    EspLogger::initialize_default();
    
    info!("ESP32-S3 STD Demo Starting...");
    
    let peripherals = Peripherals::take().unwrap();
    let sysloop = EspSystemEventLoop::take()?;
    let nvs_partition = EspDefaultNvsPartition::take()?;
    
    info!("Initializing I2C for OLED...");
    let i2c = I2cDriver::new(
        peripherals.i2c0,
        peripherals.pins.gpio41,
        peripherals.pins.gpio42,
        &I2cConfig::new().baudrate(Hertz(400_000)),
    )?;
    
    let _display_thread = thread::spawn(move || {
        if let Err(e) = display_task(i2c) {
            error!("Display task failed: {:?}", e);
        }
    });
    
    display_manager::update_display_content("ESP32-S3 STD Mode", 0, 0);
    display_manager::update_display_content("Initializing...", 1, 0);
    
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
    
    info!("Main loop started");
    let mut counter = 0u32;
    loop {
        counter = counter.wrapping_add(1);
        info!("Main loop iteration {}", counter);
        thread::sleep(Duration::from_secs(5));
    }
}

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
