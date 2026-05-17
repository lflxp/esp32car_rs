use embassy_sync::signal::Signal;
use esp_println::println;
use esp_radio::esp_now::{BROADCAST_ADDRESS, EspNowManager, EspNowReceiver, PeerInfo};

extern crate alloc;

pub static ESP_NOW_RECEIVED_ACTION: Signal<embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex, u8> = Signal::new();

pub const MSG_TYPE_MOTOR_CONTROL: u8 = 0x05;
pub const DEVICE_MOTOR: u8 = 0x00;

pub const MOTOR_ACTION_STOP: u8 = 0x00;
pub const MOTOR_ACTION_FORWARD: u8 = 0x01;
pub const MOTOR_ACTION_BACKWARD: u8 = 0x02;
pub const MOTOR_ACTION_TURN_LEFT: u8 = 0x03;
pub const MOTOR_ACTION_TURN_RIGHT: u8 = 0x04;
pub const MOTOR_ACTION_SLOW_FORWARD: u8 = 0x05;
pub const MOTOR_ACTION_SLOW_BACKWARD: u8 = 0x06;

#[repr(C, packed)]
#[derive(Clone, Copy, Debug)]
pub struct EspNowMessage {
    pub msg_type: u8,
    pub device: u8,
    pub action: u8,
    pub reserved: u8,
}

impl EspNowMessage {
    pub fn from_bytes(data: &[u8]) -> Option<Self> {
        if data.len() < 4 {
            return None;
        }
        Some(EspNowMessage {
            msg_type: data[0],
            device: data[1],
            action: data[2],
            reserved: data[3],
        })
    }
}

pub fn process_esp_now_message(data: &[u8]) {
    if let Some(msg) = EspNowMessage::from_bytes(data) {
        println!("ESP-NOW: type=0x{:02X}, device=0x{:02X}, action=0x{:02X}", 
                 msg.msg_type, msg.device, msg.action);
        
        match msg.msg_type {
            MSG_TYPE_MOTOR_CONTROL => {
                if msg.device == DEVICE_MOTOR {
                    println!("Motor control action: 0x{:02X}", msg.action);
                    ESP_NOW_RECEIVED_ACTION.signal(msg.action);
                } else {
                    println!("Unknown device: 0x{:02X}", msg.device);
                }
            }
            _ => {
                println!("Unknown message type: 0x{:02X}", msg.msg_type);
            }
        }
    } else {
        println!("Invalid ESP-NOW message length: {} bytes", data.len());
    }
}

#[embassy_executor::task]
pub async fn esp_now_receiver_task(
    manager: &'static EspNowManager<'static>,
    mut receiver: EspNowReceiver<'static>,
) {
    println!("ESP-NOW receiver task started, waiting for messages...");
    
    loop {
        let received = receiver.receive_async().await;
        let data = received.data();
        
        println!("ESP-NOW Received from {:?}: {} bytes", 
                 received.info.src_address, data.len());
        
        process_esp_now_message(data);
        
        if received.info.dst_address == BROADCAST_ADDRESS {
            if !manager.peer_exists(&received.info.src_address) {
                let result = manager.add_peer(PeerInfo {
                    interface: esp_radio::esp_now::EspNowWifiInterface::Sta,
                    peer_address: received.info.src_address,
                    lmk: None,
                    channel: None,
                    encrypt: false,
                });
                
                if result.is_ok() {
                    println!("Added ESP-NOW peer: {:?}", received.info.src_address);
                }
            }
        }
    }
}

#[embassy_executor::task]
pub async fn motor_action_handler_task() {
    println!("Motor action handler task started");
    
    loop {
        let action = ESP_NOW_RECEIVED_ACTION.wait().await;
        
        let action_name = match action {
            MOTOR_ACTION_STOP => "Stop",
            MOTOR_ACTION_FORWARD => "Forward",
            MOTOR_ACTION_BACKWARD => "Backward",
            MOTOR_ACTION_TURN_LEFT => "Turn Left",
            MOTOR_ACTION_TURN_RIGHT => "Turn Right",
            MOTOR_ACTION_SLOW_FORWARD => "Slow Forward",
            MOTOR_ACTION_SLOW_BACKWARD => "Slow Backward",
            _ => "Unknown",
        };
        
        println!("Processing motor action: {} (0x{:02X})", action_name, action);
        
        let cmd = crate::drv8833::MotorCommand::from_action(action);
        crate::drv8833::set_motor_command(cmd);
        
        crate::display_manager::update_display_content(
            &alloc::format!("Motor: {}", action_name),
            0, 0
        );
    }
}
