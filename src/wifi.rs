//! WiFi 模块 (std 模式)
//! 
//! 使用 esp-idf-svc 实现 WiFi 连接功能

use anyhow::Result;
use esp_idf_svc::eventloop::EspSystemEventLoop;
use esp_idf_svc::nvs::EspDefaultNvsPartition;
use esp_idf_svc::wifi::{BlockingWifi, EspWifi, Configuration, ClientConfiguration, AuthMethod};

use crate::display_manager;

pub fn connect_wifi(
    modem: esp_idf_hal::modem::Modem,
    sysloop: EspSystemEventLoop,
    nvs_partition: EspDefaultNvsPartition,
    ssid: &str,
    password: &str,
) -> Result<std::net::Ipv4Addr> {
    log::info!("WiFi: Initializing...");
    
    display_manager::update_display_content("WiFi Init...", 0, 0);
    
    let wifi = BlockingWifi::wrap(
        EspWifi::new(modem, sysloop.clone(), Some(nvs_partition))?,
        sysloop,
    )?;
    
    log::info!("WiFi: Setting configuration...");
    display_manager::update_display_content("WiFi Config...", 0, 0);
    
    wifi.set_configuration(&Configuration::Client(ClientConfiguration {
        ssid: ssid.try_into()?,
        password: password.try_into()?,
        auth_method: AuthMethod::WPA2Personal,
        ..Default::default()
    }))?;
    
    log::info!("WiFi: Starting...");
    display_manager::update_display_content("WiFi Start...", 0, 0);
    
    wifi.start()?;
    
    log::info!("WiFi: Connecting to {}...", ssid);
    display_manager::update_display_content(&format!("Connect: {}", ssid), 0, 0);
    
    wifi.connect()?;
    
    log::info!("WiFi: Waiting for IP...");
    display_manager::update_display_content("Wait IP...", 0, 0);
    
    wifi.wait_netif_up()?;
    
    let ip_info = wifi.wifi().sta_netif().get_ip_info()?;
    log::info!("WiFi: Connected! IP: {}", ip_info.ip);
    
    display_manager::update_display_content(&format!("IP: {}", ip_info.ip), 0, 0);
    
    Ok(ip_info.ip)
}

pub fn scan_wifi(
    modem: esp_idf_hal::modem::Modem,
    sysloop: EspSystemEventLoop,
    nvs_partition: EspDefaultNvsPartition,
) -> Result<Vec<esp_idf_svc::wifi::AccessPointInfo>> {
    let wifi = BlockingWifi::wrap(
        EspWifi::new(modem, sysloop.clone(), Some(nvs_partition))?,
        sysloop,
    )?;
    
    wifi.start()?;
    
    let scan_result = wifi.scan()?;
    
    Ok(scan_result.collect())
}
