use core::str;
use embassy_sync::signal::Signal;
use embassy_sync::channel::Channel;
use embassy_time::{Duration, Timer};
use esp_hal::gpio::Output;
use esp_hal::rng::Rng;
use esp_hal::time::Instant;
use esp_println::println;
use blocking_network_stack::Stack;
use smoltcp::wire::IpAddress;
use smoltcp::iface::{SocketSet, SocketStorage};
use smoltcp::wire::DhcpOption;
use core::net::Ipv4Addr;
use embedded_io::{Read, Write};
use esp_radio::wifi::{ClientConfig, ModeConfig};
use esp_radio::esp_now::{BROADCAST_ADDRESS, PeerInfo};

use crate::display_manager;
use crate::esp_now;
extern crate alloc;
use alloc::format;

pub const MQTT_BROKER: [u8; 4] = [192, 168, 3, 23];
pub const MQTT_PORT: u16 = 1883;
pub const MQTT_CLIENT_ID: &str = "esp32s3-led";
pub const MQTT_TOPIC: &str = "esp32/led/cmd";
pub const MQTT_USERNAME: &str = "admin";
pub const MQTT_PASSWORD: &str = "elastic28003x";

static LED_COMMAND: Signal<embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex, LedCommand> = Signal::new();

static mut RX_BUFFER: [u8; 4096] = [0u8; 4096];
static mut TX_BUFFER: [u8; 4096] = [0u8; 4096];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LedCommand {
    On,
    Off,
    Unknown,
}

impl LedCommand {
    pub fn from_json(data: &[u8]) -> Self {
        let json_str = str::from_utf8(data).unwrap_or("");
        
        let json_lower = json_str.to_lowercase();
        
        if json_lower.contains("\"led\"") {
            if json_lower.contains("\"on\"") {
                return LedCommand::On;
            } else if json_lower.contains("\"off\"") {
                return LedCommand::Off;
            }
        }
        
        if json_lower.contains("\"state\"") {
            if json_lower.contains("\"on\"") {
                return LedCommand::On;
            } else if json_lower.contains("\"off\"") {
                return LedCommand::Off;
            }
        }
        
        if json_lower.trim() == "on" {
            return LedCommand::On;
        } else if json_lower.trim() == "off" {
            return LedCommand::Off;
        }
        
        LedCommand::Unknown
    }
}

#[embassy_executor::task]
pub async fn mqtt_led_control_task(mut led: Output<'static>) {
    println!("MQTT + ESP-NOW LED control task started");
    
    loop {
        if let Some(cmd) = LED_COMMAND.try_take() {
            match cmd {
                LedCommand::On => {
                    led.set_low();
                    println!("LED turned ON via MQTT");
                    display_manager::update_display_content("LED: ON (MQTT)", 0, 0);
                }
                LedCommand::Off => {
                    led.set_high();
                    println!("LED turned OFF via MQTT");
                    display_manager::update_display_content("LED: OFF (MQTT)", 0, 0);
                }
                LedCommand::Unknown => {
                    println!("Unknown MQTT LED command");
                }
            }
        }
        
        if let Some(cmd) = esp_now::ESP_NOW_LED_COMMAND.try_take() {
            match cmd {
                esp_now::LedCommand::On => {
                    led.set_low();
                    println!("LED turned ON via ESP-NOW");
                    display_manager::update_display_content("LED: ON (ESP-NOW)", 0, 0);
                }
                esp_now::LedCommand::Off => {
                    led.set_high();
                    println!("LED turned OFF via ESP-NOW");
                    display_manager::update_display_content("LED: OFF (ESP-NOW)", 0, 0);
                }
                esp_now::LedCommand::Unknown => {
                    println!("Unknown ESP-NOW LED command");
                }
            }
        }
        
        Timer::after(Duration::from_millis(50)).await;
    }
}

pub fn set_led_command(cmd: LedCommand) {
    LED_COMMAND.signal(cmd);
}

fn encode_remaining_length(len: usize) -> (usize, [u8; 4]) {
    let mut bytes = [0u8; 4];
    let mut idx = 0;
    let mut value = len;
    
    loop {
        let mut byte = (value % 128) as u8;
        value /= 128;
        if value > 0 {
            byte |= 0x80;
        }
        bytes[idx] = byte;
        idx += 1;
        if value == 0 {
            break;
        }
    }
    (idx, bytes)
}

fn decode_remaining_length(buf: &[u8]) -> Result<(usize, usize), &'static str> {
    let mut multiplier = 1;
    let mut value = 0;
    let mut idx = 0;
    
    loop {
        if idx >= buf.len() {
            return Err("Buffer too small");
        }
        let byte = buf[idx];
        idx += 1;
        value += ((byte & 0x7F) as usize) * multiplier;
        multiplier *= 128;
        if (byte & 0x80) == 0 {
            break;
        }
        if multiplier > 128 * 128 * 128 {
            return Err("Malformed remaining length");
        }
    }
    
    Ok((value, idx))
}

fn build_connect_packet(client_id: &str, username: &str, password: &str) -> heapless::Vec<u8, 512> {
    let mut packet = heapless::Vec::new();
    
    let protocol_name: &[u8] = b"\x00\x04MQTT";
    let protocol_level = 0x04u8;
    let connect_flags = 0xC2u8;
    let keep_alive: [u8; 2] = [0x00, 0x3C];
    
    let client_id_bytes = client_id.as_bytes();
    let client_id_len = (client_id_bytes.len() as u16).to_be_bytes();
    
    let username_bytes = username.as_bytes();
    let username_len = (username_bytes.len() as u16).to_be_bytes();
    
    let password_bytes = password.as_bytes();
    let password_len = (password_bytes.len() as u16).to_be_bytes();
    
    let remaining_len = protocol_name.len() + 1 + 1 + 2 
        + 2 + client_id_bytes.len()
        + 2 + username_bytes.len()
        + 2 + password_bytes.len();
    let (len_bytes_count, len_bytes) = encode_remaining_length(remaining_len);
    
    packet.push(0x10).ok();
    for i in 0..len_bytes_count {
        packet.push(len_bytes[i]).ok();
    }
    
    packet.extend_from_slice(protocol_name).ok();
    packet.push(protocol_level).ok();
    packet.push(connect_flags).ok();
    packet.extend_from_slice(&keep_alive).ok();
    packet.extend_from_slice(&client_id_len).ok();
    packet.extend_from_slice(client_id_bytes).ok();
    packet.extend_from_slice(&username_len).ok();
    packet.extend_from_slice(username_bytes).ok();
    packet.extend_from_slice(&password_len).ok();
    packet.extend_from_slice(password_bytes).ok();
    
    packet
}

fn build_subscribe_packet(topic: &str, packet_id: u16) -> heapless::Vec<u8, 256> {
    let mut packet = heapless::Vec::new();
    
    let topic_bytes = topic.as_bytes();
    let topic_len = (topic_bytes.len() as u16).to_be_bytes();
    let pid = packet_id.to_be_bytes();
    
    let remaining_len = 2 + 2 + topic_bytes.len() + 1;
    let (len_bytes_count, len_bytes) = encode_remaining_length(remaining_len);
    
    packet.push(0x82).ok();
    for i in 0..len_bytes_count {
        packet.push(len_bytes[i]).ok();
    }
    
    packet.extend_from_slice(&pid).ok();
    packet.extend_from_slice(&topic_len).ok();
    packet.extend_from_slice(topic_bytes).ok();
    packet.push(0x00).ok();
    
    packet
}

fn build_pingreq_packet() -> [u8; 2] {
    [0xC0, 0x00]
}

fn parse_connack(buf: &[u8]) -> Result<bool, &'static str> {
    if buf.len() < 4 {
        return Err("CONNACK too short");
    }
    if buf[0] != 0x20 {
        return Err("Not a CONNACK");
    }
    let return_code = buf[3];
    Ok(return_code == 0x00)
}

fn parse_suback(buf: &[u8]) -> Result<bool, &'static str> {
    if buf.len() < 5 {
        return Err("SUBACK too short");
    }
    if buf[0] != 0x90 {
        return Err("Not a SUBACK");
    }
    let return_code = buf[4];
    Ok(return_code == 0x00)
}

fn parse_publish(buf: &[u8]) -> Result<(&str, &[u8]), &'static str> {
    if buf.len() < 2 {
        return Err("PUBLISH too short");
    }
    let fixed_header = buf[0];
    if (fixed_header & 0xF0) != 0x30 {
        return Err("Not a PUBLISH");
    }
    
    let (remaining_len, header_len) = decode_remaining_length(&buf[1..])?;
    let data_start = 1 + header_len;
    
    if buf.len() < data_start + 2 {
        return Err("PUBLISH missing topic length");
    }
    
    let topic_len = ((buf[data_start] as usize) << 8) | (buf[data_start + 1] as usize);
    let topic_start = data_start + 2;
    let topic_end = topic_start + topic_len;
    
    if buf.len() < topic_end {
        return Err("PUBLISH incomplete topic");
    }
    
    let topic = str::from_utf8(&buf[topic_start..topic_end]).map_err(|_| "Invalid UTF-8 topic")?;
    
    let qos = (fixed_header >> 1) & 0x03;
    let payload_start = if qos > 0 { topic_end + 2 } else { topic_end };
    let payload = &buf[payload_start..data_start + remaining_len];
    
    Ok((topic, payload))
}

fn timestamp() -> smoltcp::time::Instant {
    smoltcp::time::Instant::from_micros(
        esp_hal::time::Instant::now()
            .duration_since_epoch()
            .as_micros() as i64,
    )
}

pub fn create_interface(device: &mut esp_radio::wifi::WifiDevice) -> smoltcp::iface::Interface {
    smoltcp::iface::Interface::new(
        smoltcp::iface::Config::new(smoltcp::wire::HardwareAddress::Ethernet(
            smoltcp::wire::EthernetAddress::from_bytes(&device.mac_address()),
        )),
        device,
        timestamp(),
    )
}

#[embassy_executor::task]
pub async fn wifi_mqtt_task(
    ssid: &'static str,
    password: &'static str,
    wifi_peripheral: esp_hal::peripherals::WIFI<'static>,
) {
    println!("Starting WiFi + MQTT task...");
    
    static RADIO_INIT: static_cell::StaticCell<esp_radio::Controller<'static>> = static_cell::StaticCell::new();
    let radio_init = match esp_radio::init() {
        Ok(r) => RADIO_INIT.init(r),
        Err(e) => {
            println!("Failed to initialize radio: {:?}, will retry...", e);
            loop {
                Timer::after_secs(5).await;
            }
        }
    };
    
    let (mut wifi_controller, interfaces) = match esp_radio::wifi::new(radio_init, wifi_peripheral, Default::default()) {
        Ok(result) => result,
        Err(e) => {
            println!("Failed to initialize WiFi: {:?}, will retry...", e);
            loop {
                Timer::after_secs(5).await;
            }
        }
    };
    
    let mut device = interfaces.sta;
    let iface = create_interface(&mut device);
    
    let mut socket_set_entries: [SocketStorage; 3] = Default::default();
    let mut socket_set = SocketSet::new(&mut socket_set_entries[..]);
    let mut dhcp_socket = smoltcp::socket::dhcpv4::Socket::new();
    dhcp_socket.set_outgoing_options(&[DhcpOption {
        kind: 12,
        data: b"esp32-mqtt",
    }]);
    socket_set.add(dhcp_socket);
    
    let rng = Rng::new();
    let now = || Instant::now().duration_since_epoch().as_millis();
    let stack = Stack::new(iface, device, socket_set, now, rng.random());
    
    let esp_now_instance = interfaces.esp_now;
    esp_now_instance.set_channel(1).ok();
    println!("ESP-NOW initialized on channel 1");
    
    let (esp_now_manager, esp_now_sender, esp_now_receiver) = esp_now_instance.split();
    
    static ESP_NOW_MANAGER: static_cell::StaticCell<esp_radio::esp_now::EspNowManager<'static>> = static_cell::StaticCell::new();
    let esp_now_manager_ref = ESP_NOW_MANAGER.init(esp_now_manager);
    
    static ESP_NOW_SENDER: static_cell::StaticCell<embassy_sync::mutex::Mutex<embassy_sync::blocking_mutex::raw::NoopRawMutex, esp_radio::esp_now::EspNowSender<'static>>> = static_cell::StaticCell::new();
    let esp_now_sender_ref = ESP_NOW_SENDER.init(embassy_sync::mutex::Mutex::new(esp_now_sender));
    
    static ESP_NOW_RECEIVER: static_cell::StaticCell<esp_radio::esp_now::EspNowReceiver<'static>> = static_cell::StaticCell::new();
    let esp_now_receiver_ref = ESP_NOW_RECEIVER.init(esp_now_receiver);
    
    let _ = wifi_controller.set_power_saving(esp_radio::wifi::PowerSaveMode::None);
    
    let client_config = ModeConfig::Client(
        ClientConfig::default()
            .with_ssid(ssid.into())
            .with_password(password.into()),
    );
    
    if wifi_controller.set_config(&client_config).is_err() {
        println!("Failed to set WiFi config, will retry...");
        loop {
            Timer::after_secs(5).await;
        }
    }
    
    if wifi_controller.start().is_err() {
        println!("Failed to start WiFi, will retry...");
        loop {
            Timer::after_secs(5).await;
        }
    }
    
    let broker_addr = IpAddress::Ipv4(Ipv4Addr::new(
        MQTT_BROKER[0], MQTT_BROKER[1], MQTT_BROKER[2], MQTT_BROKER[3]
    ));
    
    'main_loop: loop {
        println!("Connecting to WiFi: {}", ssid);
        display_manager::update_display_content(&format!("WiFi: {}", ssid), 0, 0);
        
        let mut wifi_retry_count = 0u32;
        const MAX_WIFI_RETRIES: u32 = 20;
        
        'wifi_connect: loop {
            match wifi_controller.connect() {
                Ok(_) => {}
                Err(e) => {
                    wifi_retry_count += 1;
                    println!("WiFi connect attempt {} failed: {:?}", wifi_retry_count, e);
                    if wifi_retry_count >= MAX_WIFI_RETRIES {
                        println!("Max WiFi retries reached, waiting and restarting...");
                        Timer::after_secs(10).await;
                        continue 'main_loop;
                    }
                    Timer::after_secs(2).await;
                    continue 'wifi_connect;
                }
            }
            
            let mut wait_count = 0u32;
            'wait_connect: loop {
                match wifi_controller.is_connected() {
                    Ok(true) => {
                        println!("WiFi connected!");
                        break 'wifi_connect;
                    }
                    Ok(false) => {
                        wait_count += 1;
                        if wait_count > 100 {
                            println!("WiFi connection timeout, retrying...");
                            break 'wait_connect;
                        }
                    }
                    Err(e) => {
                        println!("WiFi connection error: {:?}, retrying...", e);
                        break 'wait_connect;
                    }
                }
                Timer::after(Duration::from_millis(100)).await;
            }
            
            if let Ok(true) = wifi_controller.is_connected() {
                break 'wifi_connect;
            }
            
            wifi_retry_count += 1;
            if wifi_retry_count >= MAX_WIFI_RETRIES {
                println!("Max WiFi retries reached, waiting and restarting...");
                Timer::after_secs(10).await;
                continue 'main_loop;
            }
            
            Timer::after_secs(2).await;
        }
        
        println!("Waiting for IP address...");
        display_manager::update_display_content("Getting IP...", 1, 0);
        
        let mut ip_wait_count = 0u32;
        'get_ip: loop {
            stack.work();
            
            if stack.is_iface_up() {
                if let Ok(ip_info) = stack.get_ip_info() {
                    println!("Got IP: {:?}", ip_info.ip);
                    display_manager::update_display_content(&format!("IP: {}", ip_info.ip), 1, 0);
                    break 'get_ip;
                }
            }
            
            ip_wait_count += 1;
            if ip_wait_count > 200 {
                println!("IP acquisition timeout, reconnecting WiFi...");
                continue 'main_loop;
            }
            
            Timer::after(Duration::from_millis(100)).await;
        }
        
        println!("Starting MQTT subscription to {}", MQTT_TOPIC);
        
        #[allow(static_mut_refs)]
        let mut socket = unsafe { 
            stack.get_socket(&mut RX_BUFFER, &mut TX_BUFFER) 
        };
        
        'mqtt_loop: loop {
            if wifi_controller.is_connected().is_err() || matches!(wifi_controller.is_connected(), Ok(false)) {
                println!("WiFi disconnected, reconnecting...");
                continue 'main_loop;
            }
            
            println!("Connecting to MQTT broker at {}:{}", broker_addr, MQTT_PORT);
            display_manager::update_display_content("MQTT: Connecting...", 1, 0);
            
            match socket.open(broker_addr, MQTT_PORT) {
                Ok(_) => {}
                Err(e) => {
                    println!("Failed to open socket: {:?}, retrying...", e);
                    Timer::after_secs(3).await;
                    continue 'mqtt_loop;
                }
            }
            
            let connect_packet = build_connect_packet(MQTT_CLIENT_ID, MQTT_USERNAME, MQTT_PASSWORD);
            if socket.write_all(&connect_packet).is_err() {
                println!("Failed to send CONNECT, retrying...");
                Timer::after_secs(3).await;
                continue 'mqtt_loop;
            }
            let _ = socket.flush();
            
            let mut resp_buf = [0u8; 256];
            let n = match socket.read(&mut resp_buf) {
                Ok(n) => n,
                Err(e) => {
                    println!("Failed to read CONNACK: {:?}, retrying...", e);
                    Timer::after_secs(3).await;
                    continue 'mqtt_loop;
                }
            };
            
            match parse_connack(&resp_buf[..n]) {
                Ok(true) => {
                    println!("MQTT connection accepted");
                    display_manager::update_display_content("MQTT: Connected!", 1, 0);
                }
                Ok(false) => {
                    println!("MQTT connection rejected, retrying...");
                    Timer::after_secs(5).await;
                    continue 'mqtt_loop;
                }
                Err(e) => {
                    println!("CONNACK parse error: {:?}, retrying...", e);
                    Timer::after_secs(3).await;
                    continue 'mqtt_loop;
                }
            }
            
            let subscribe_packet = build_subscribe_packet(MQTT_TOPIC, 1);
            if socket.write_all(&subscribe_packet).is_err() {
                println!("Failed to send SUBSCRIBE, retrying...");
                Timer::after_secs(3).await;
                continue 'mqtt_loop;
            }
            let _ = socket.flush();
            
            let n = match socket.read(&mut resp_buf) {
                Ok(n) => n,
                Err(e) => {
                    println!("Failed to read SUBACK: {:?}, retrying...", e);
                    Timer::after_secs(3).await;
                    continue 'mqtt_loop;
                }
            };
            
            match parse_suback(&resp_buf[..n]) {
                Ok(true) => {
                    println!("Subscribed to topic: {}", MQTT_TOPIC);
                    display_manager::update_display_content("MQTT: Subscribed!", 1, 0);
                }
                Ok(false) => {
                    println!("Subscribe failed, retrying...");
                    Timer::after_secs(3).await;
                    continue 'mqtt_loop;
                }
                Err(e) => {
                    println!("SUBACK parse error: {:?}, retrying...", e);
                    Timer::after_secs(3).await;
                    continue 'mqtt_loop;
                }
            }
            
            let mut recv_buf = [0u8; 2048];
            let mut ping_counter = 0u32;
            
            println!("Entering MQTT + ESP-NOW message loop...");
            
            'message_loop: loop {
                if let Ok(false) = wifi_controller.is_connected() {
                    println!("WiFi disconnected, reconnecting...");
                    break 'message_loop;
                }
                
                socket.work();
                
                match socket.read(&mut recv_buf) {
                    Ok(0) => {
                        println!("Connection closed by broker");
                        break 'message_loop;
                    }
                    Ok(n) => {
                        if recv_buf[0] == 0x30 || recv_buf[0] == 0x32 || recv_buf[0] == 0x34 {
                            match parse_publish(&recv_buf[..n]) {
                                Ok((topic, payload)) => {
                                    println!("MQTT PUBLISH - Topic: '{}', Payload: {:?}", topic, payload);
                                    let cmd = LedCommand::from_json(payload);
                                    println!("Parsed command: {:?}", cmd);
                                    set_led_command(cmd);
                                }
                                Err(e) => {
                                    println!("Failed to parse PUBLISH: {:?}", e);
                                }
                            }
                        } else if recv_buf[0] == 0xD0 {
                            println!("PINGRESP received");
                        }
                    }
                    Err(e) => {
                        println!("Socket read error: {:?}, reconnecting...", e);
                        break 'message_loop;
                    }
                }
                
                if let Some(received) = esp_now_receiver_ref.receive() {
                    let data = received.data();
                    println!("ESP-NOW Received from {:?}: {:?}", received.info.src_address, data);
                    
                    esp_now::process_esp_now_message(data);
                    
                    if received.info.dst_address == BROADCAST_ADDRESS {
                        if !esp_now_manager_ref.peer_exists(&received.info.src_address) {
                            let _ = esp_now_manager_ref.add_peer(PeerInfo {
                                interface: esp_radio::esp_now::EspNowWifiInterface::Sta,
                                peer_address: received.info.src_address,
                                lmk: None,
                                channel: None,
                                encrypt: false,
                            });
                            println!("Added ESP-NOW peer: {:?}", received.info.src_address);
                        }
                    }
                }
                
                ping_counter += 1;
                if ping_counter >= 3000 {
                    let ping = build_pingreq_packet();
                    if socket.write_all(&ping).is_err() {
                        println!("Failed to send PINGREQ, reconnecting...");
                        break 'message_loop;
                    }
                    let _ = socket.flush();
                    ping_counter = 0;
                    println!("PINGREQ sent");
                }
                
                Timer::after(Duration::from_millis(10)).await;
            }
            
            socket.disconnect();
            socket.close();
            println!("Socket closed, waiting 3 seconds before reconnect...");
            Timer::after_secs(3).await;
        }
    }
}

#[embassy_executor::task]
pub async fn esp_now_only_task(
    wifi_peripheral: esp_hal::peripherals::WIFI<'static>,
) {
    println!("Starting ESP-NOW only task...");
    
    static RADIO_INIT: static_cell::StaticCell<esp_radio::Controller<'static>> = static_cell::StaticCell::new();
    let radio_init = match esp_radio::init() {
        Ok(r) => RADIO_INIT.init(r),
        Err(e) => {
            println!("Failed to initialize radio: {:?}, will retry...", e);
            loop {
                Timer::after_secs(5).await;
            }
        }
    };
    
    let (mut wifi_controller, interfaces) = match esp_radio::wifi::new(radio_init, wifi_peripheral, Default::default()) {
        Ok(result) => result,
        Err(e) => {
            println!("Failed to initialize WiFi: {:?}, will retry...", e);
            loop {
                Timer::after_secs(5).await;
            }
        }
    };
    
    println!("Setting WiFi to Station mode for ESP-NOW...");
    let client_config = esp_radio::wifi::ModeConfig::Client(esp_radio::wifi::ClientConfig::default());
    if wifi_controller.set_config(&client_config).is_err() {
        println!("Failed to set WiFi config");
    }
    
    println!("Starting WiFi controller for ESP-NOW...");
    match wifi_controller.start() {
        Ok(_) => println!("WiFi controller started successfully"),
        Err(e) => {
            println!("Failed to start WiFi controller: {:?}", e);
            loop {
                Timer::after_secs(5).await;
            }
        }
    }
    
    let esp_now_instance = interfaces.esp_now;
    
    println!("ESP-NOW device initialized");
    
    esp_now_instance.set_channel(1).ok();
    println!("ESP-NOW initialized on channel 1");
    
    let (esp_now_manager, _esp_now_sender, mut esp_now_receiver) = esp_now_instance.split();
    
    static ESP_NOW_MANAGER: static_cell::StaticCell<esp_radio::esp_now::EspNowManager<'static>> = static_cell::StaticCell::new();
    let esp_now_manager_ref = ESP_NOW_MANAGER.init(esp_now_manager);
    
    println!("ESP-NOW receiver started, waiting for messages...");
    println!("Make sure sender is on channel 1!");
    
    loop {
        let received = esp_now_receiver.receive_async().await;
        let data = received.data();
        
        println!("=== ESP-NOW MESSAGE RECEIVED ===");
        println!("  From MAC: {:02X?}", received.info.src_address);
        println!("  To MAC: {:02X?}", received.info.dst_address);
        println!("  Data len: {} bytes", data.len());
        println!("  Raw data: {:02X?}", data);
        
        esp_now::process_esp_now_message(data);
        
        if received.info.dst_address == BROADCAST_ADDRESS {
            if !esp_now_manager_ref.peer_exists(&received.info.src_address) {
                let _ = esp_now_manager_ref.add_peer(PeerInfo {
                    interface: esp_radio::esp_now::EspNowWifiInterface::Sta,
                    peer_address: received.info.src_address,
                    lmk: None,
                    channel: None,
                    encrypt: false,
                });
                println!("Added ESP-NOW peer: {:02X?}", received.info.src_address);
            }
        }
    }
}
