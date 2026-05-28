use esp_println::println;
use esp_radio::esp_now::{BROADCAST_ADDRESS, EspNowManager, EspNowReceiver, PeerInfo};
use embassy_time::{Duration, Timer, Instant};

extern crate alloc;

pub const MSG_TYPE_MOTOR_CONTROL: u8 = 0x05;
pub const DEVICE_MOTOR: u8 = 0x00;

pub const MOTOR_CMD_FORWARD: u8 = 0x01;
pub const MOTOR_CMD_BACKWARD: u8 = 0x02;
pub const MOTOR_CMD_TURN_LEFT: u8 = 0x03;
pub const MOTOR_CMD_TURN_RIGHT: u8 = 0x04;
pub const MOTOR_CMD_STOP: u8 = 0x05;

pub const MOTOR_ACTION_STOP: u8 = 0x00;
pub const MOTOR_ACTION_FORWARD: u8 = 0x01;
pub const MOTOR_ACTION_BACKWARD: u8 = 0x02;
pub const MOTOR_ACTION_TURN_LEFT: u8 = 0x03;
pub const MOTOR_ACTION_TURN_RIGHT: u8 = 0x04;
pub const MOTOR_ACTION_SLOW_FORWARD: u8 = 0x05;
pub const MOTOR_ACTION_SLOW_BACKWARD: u8 = 0x06;

static mut LAST_ESP_NOW_TIME: Option<Instant> = None;
static mut ESP_NOW_MSG_COUNT: u32 = 0;

fn update_espnow_display(status: &str) {
    crate::display_manager::update_display_content(status, 0, 0);
}

pub fn get_espnow_status() -> &'static str {
    unsafe {
        if let Some(last_time) = LAST_ESP_NOW_TIME {
            let elapsed = Instant::now().duration_since(last_time);
            if elapsed < Duration::from_millis(500) {
                return "OK";
            } else if elapsed < Duration::from_secs(2) {
                return "Idle";
            }
        }
        "Wait"
    }
}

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

#[repr(C, packed)]
#[derive(Clone, Copy, Debug)]
pub struct MotorCmd {
    pub cmd: u8,
    pub speed: u8,
}

impl MotorCmd {
    pub fn from_bytes(data: &[u8]) -> Option<Self> {
        if data.len() < 2 {
            return None;
        }
        Some(MotorCmd {
            cmd: data[0],
            speed: data[1],
        })
    }
    
    pub fn to_action(&self) -> u8 {
        match self.cmd {
            MOTOR_CMD_FORWARD => MOTOR_ACTION_FORWARD,
            MOTOR_CMD_BACKWARD => MOTOR_ACTION_BACKWARD,
            MOTOR_CMD_TURN_LEFT => MOTOR_ACTION_TURN_LEFT,
            MOTOR_CMD_TURN_RIGHT => MOTOR_ACTION_TURN_RIGHT,
            MOTOR_CMD_STOP => MOTOR_ACTION_STOP,
            _ => MOTOR_ACTION_STOP,
        }
    }
}

pub fn process_esp_now_message(data: &[u8]) {
    unsafe {
        LAST_ESP_NOW_TIME = Some(Instant::now());
        ESP_NOW_MSG_COUNT += 1;
    }
    
    if is_text_format(data) {
        process_text_command(data);
        return;
    }
    
    if data.len() >= 4 {
        if let Some(msg) = EspNowMessage::from_bytes(data) {
            match msg.msg_type {
                MSG_TYPE_MOTOR_CONTROL => {
                    if msg.device == DEVICE_MOTOR {
                        crate::drv8833::set_motor_action(msg.action);
                        update_espnow_display(&alloc::format!("ESP-NOW: #{:04}", unsafe { ESP_NOW_MSG_COUNT }));
                    }
                }
                _ => {}
            }
        }
    } else if data.len() >= 2 {
        if let Some(motor_cmd) = MotorCmd::from_bytes(data) {
            let action = motor_cmd.to_action();
            
            let action_name = match motor_cmd.cmd {
                MOTOR_CMD_FORWARD => "Fwd",
                MOTOR_CMD_BACKWARD => "Bwd",
                MOTOR_CMD_TURN_LEFT => "Left",
                MOTOR_CMD_TURN_RIGHT => "Right",
                MOTOR_CMD_STOP => "Stop",
                _ => "???",
            };
            
            crate::drv8833::set_motor_action(action);
            let speed = crate::speed_control::get_speed();
            update_espnow_display(&alloc::format!("ESP-NOW: {} S{}", action_name, speed));
        }
    } else if data.len() >= 1 {
        crate::drv8833::set_motor_action(data[0]);
        update_espnow_display(&alloc::format!("ESP-NOW: #{:04}", unsafe { ESP_NOW_MSG_COUNT }));
    }
}

fn is_text_format(data: &[u8]) -> bool {
    if data.is_empty() {
        return false;
    }
    
    data.iter().all(|&b| b >= 0x20 && b <= 0x7E)
}

fn process_text_command(data: &[u8]) {
    let text = core::str::from_utf8(data).unwrap_or("");
    println!("ESP-NOW text command: '{}'", text);
    
    match text {
        "su" | "+" => {
            let new_speed = crate::speed_control::speed_up();
            println!("Speed up: {}", new_speed);
            update_espnow_display(&alloc::format!("ESP-NOW: Spd+={}", new_speed));
        }
        "sd" | "-" => {
            let new_speed = crate::speed_control::speed_down();
            println!("Speed down: {}", new_speed);
            update_espnow_display(&alloc::format!("ESP-NOW: Spd-={}", new_speed));
        }
        "sr" => {
            let new_speed = crate::speed_control::speed_reset();
            println!("Speed reset: {}", new_speed);
            update_espnow_display(&alloc::format!("ESP-NOW: Spd={}", new_speed));
        }
        "mm" => {
            crate::speed_control::set_mode(crate::speed_control::MODE_MICRO);
            println!("Mode: Micro");
            update_espnow_display("ESP-NOW: Mode=M");
        }
        "mc" => {
            crate::speed_control::set_mode(crate::speed_control::MODE_CONTINUOUS);
            println!("Mode: Continuous");
            update_espnow_display("ESP-NOW: Mode=C");
        }
        "bz" => {
            crate::buzzer::beep();
            println!("Buzzer test: beep!");
            update_espnow_display("ESP-NOW: Buzzer!");
        }
        _ => {
            println!("ESP-NOW: Unknown text command '{}'", text);
        }
    }
}

#[embassy_executor::task]
pub async fn esp_now_receiver_task(
    manager: &'static EspNowManager<'static>,
    mut receiver: EspNowReceiver<'static>,
) {
    println!("ESP-NOW receiver task started");
    update_espnow_display("ESP-NOW: Wait");
    
    loop {
        let received = receiver.receive_async().await;
        let data = received.data();
        
        process_esp_now_message(data);
        
        if received.info.dst_address == BROADCAST_ADDRESS {
            if !manager.peer_exists(&received.info.src_address) {
                let result = manager.add_peer(PeerInfo {
                    interface: esp_radio::esp_now::EspNowWifiInterface::Ap,
                    peer_address: received.info.src_address,
                    lmk: None,
                    channel: None,
                    encrypt: false,
                });
                
                if result.is_ok() {
                    println!("Peer added");
                }
            }
        }
    }
}

#[embassy_executor::task]
pub async fn espnow_status_monitor_task() {
    println!("ESP-NOW status monitor task started");
    
    loop {
        let status = get_espnow_status();
        let msg_count = unsafe { ESP_NOW_MSG_COUNT };
        
        match status {
            "Idle" => {
                update_espnow_display(&alloc::format!("ESP-NOW: Idle #{:04}", msg_count));
            }
            "Wait" => {
                update_espnow_display(&alloc::format!("ESP-NOW: Wait #{:04}", msg_count));
            }
            _ => {}
        }
        
        Timer::after(Duration::from_millis(500)).await;
    }
}
