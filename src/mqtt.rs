use core::str::FromStr;
use embassy_executor::Spawner;
use embassy_net::{Ipv4Address, TcpSocket};
use embassy_time::{Duration, Timer};
use esp_hal::{
    peripherals::{Peripherals, WIFI},
    prelude::*,
    timer::timg::TimerGroup,
    Rng,
};
use esp_backtrace as _;
use esp_println::println;
use mqttrs::{
    Client, Connect, ConnectReturnCode, Packet, Publish, QoS, QosPid,
};
use heapless::Vec;
use wifi::WifiCredentials;

// MQTT 配置
const MQTT_BROKER: &str = "broker.hivemq.com";  // 公共 MQTT 服务器
const MQTT_PORT: u16 = 1883;
const MQTT_CLIENT_ID: &str = "esp32-client";
const MQTT_TOPIC: &str = "esp32/sensors/temperature";
const MQTT_USERNAME: Option<&str> = None;  // 如果需要认证
const MQTT_PASSWORD: Option<&str> = None;  // 如果需要认证

// WiFi 配置 - 请修改为你的网络设置
const WIFI_SSID: &str = "your_wifi_ssid";
const WIFI_PASSWORD: &str = "your_wifi_password";

async fn run_mqtt_client(stack: &'static embassy_net::Stack<'static>) {
    println!("Starting MQTT client...");
    
    // 解析 MQTT 服务器地址
    let addrs = embassy_net::dns::resolve(stack, MQTT_BROKER).await;
    if addrs.is_empty() {
        println!("Failed to resolve MQTT broker hostname");
        return;
    }
    
    let server_ip = addrs[0];
    println!("Connecting to MQTT broker at {}:{}", server_ip, MQTT_PORT);
    
    loop {
        match connect_and_publish(stack, server_ip).await {
            Ok(_) => {
                println!("MQTT session completed successfully");
            }
            Err(e) => {
                println!("MQTT error: {:?}", e);
                println!("Reconnecting in 5 seconds...");
                Timer::after_secs(5).await;
            }
        }
    }
}

async fn connect_and_publish(
    stack: &'static embassy_net::Stack<'static>,
    server_ip: embassy_net::IpAddress,
) -> Result<(), &'static str> {
    // 创建 TCP socket
    let mut socket = TcpSocket::new(stack, &mut []);
    
    // 连接到 MQTT 服务器
    socket
        .connect((server_ip, MQTT_PORT))
        .await
        .map_err(|_| "Failed to connect to MQTT server")?;
    
    println!("Connected to MQTT server");
    
    // 准备 MQTT 连接包
    let connect = Connect {
        protocol: mqttrs::Protocol::MQTT311,
        keep_alive: 60,
        client_id: MQTT_CLIENT_ID.into(),
        clean_session: true,
        last_will: None,
        username: MQTT_USERNAME.map(|s| s.into()),
        password: MQTT_PASSWORD.map(|s| s.as_bytes().into()),
    };
    
    // 发送连接请求
    let packet = Packet::Connect(connect);
    let mut buf = [0u8; 1024];
    let len = mqttrs::encode_slice(&packet, &mut buf).map_err(|_| "Failed to encode CONNECT")?;
    
    socket.write_all(&buf[..len]).await.map_err(|_| "Failed to send CONNECT")?;
    socket.flush().await.map_err(|_| "Failed to flush socket")?;
    
    // 等待连接响应
    let mut resp_buf = [0u8; 1024];
    let n = socket.read(&mut resp_buf).await.map_err(|_| "Failed to read CONNACK")?;
    
    let packet = mqttrs::decode(&resp_buf[..n]).map_err(|_| "Failed to decode CONNACK")?;
    
    match packet {
        Packet::Connack(connack) => {
            if connack.code == ConnectReturnCode::Accepted {
                println!("MQTT connection accepted");
            } else {
                return Err("MQTT connection rejected");
            }
        }
        _ => return Err("Unexpected packet type"),
    }
    
    // 发布消息循环
    let mut counter = 0;
    loop {
        counter += 1;
        
        // 模拟传感器数据
        let temperature = 20.0 + (counter as f32 * 0.1).sin() * 5.0;
        let message = format!("{{\"device\":\"esp32\",\"temp\":{:.2},\"counter\":{}}}", temperature, counter);
        
        println!("Publishing: {}", message);
        
        // 创建发布包
        let publish = Publish {
            dup: false,
            retain: false,
            topic_name: MQTT_TOPIC.into(),
            qospid: QosPid::AtMostOnce,
            payload: message.as_bytes().into(),
        };
        
        let packet = Packet::Publish(publish);
        let len = mqttrs::encode_slice(&packet, &mut buf).map_err(|_| "Failed to encode PUBLISH")?;
        
        socket.write_all(&buf[..len]).await.map_err(|_| "Failed to send PUBLISH")?;
        socket.flush().await.map_err(|_| "Failed to flush socket")?;
        
        // 等待 2 秒后发送下一条消息
        Timer::after_secs(2).await;
        
        // 检查连接状态（简单实现）
        if counter % 10 == 0 {
            // 可以在这里添加 ping 请求来保持连接
            let ping = Packet::Pingreq;
            let len = mqttrs::encode_slice(&ping, &mut buf).map_err(|_| "Failed to encode PINGREQ")?;
            socket.write_all(&buf[..len]).await.map_err(|_| "Failed to send PINGREQ")?;
            socket.flush().await.map_err(|_| "Failed to flush socket")?;
        }
    }
}

// 简单的 MQTT 解码器辅助函数
fn decode_mqtt_response(buf: &[u8]) -> Result<Packet, &'static str> {
    match mqttrs::decode(buf) {
        Ok((packet, _)) => Ok(packet),
        Err(_) => Err("Failed to decode MQTT packet"),
    }
}