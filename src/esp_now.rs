use embassy_sync::signal::Signal;
use embassy_time::{Duration, Timer};
use esp_hal::gpio::Output;
use esp_println::println;
use esp_radio::esp_now::{BROADCAST_ADDRESS, EspNowManager, EspNowReceiver, PeerInfo};
use esp_hal::{
    gpio::DriveMode,
    ledc::{
        channel::{self, ChannelIFace},
        timer::{self, TimerIFace},
        Ledc, LowSpeed, LSGlobalClkSource
    },
    rmt::Rmt,
    time::Rate,
};
use esp_hal_smartled::SmartLedsAdapter;
use smart_leds::{RGB8, SmartLedsWrite as _};

extern crate alloc;

use crate::display_manager;

pub static ESP_NOW_LED_COMMAND: Signal<embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex, LedCommand> = Signal::new();
pub static ESP_NOW_SERVO_COMMAND: Signal<embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex, ServoCommand> = Signal::new();
pub static ESP_NOW_RGB_COMMAND: Signal<embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex, RgbCommand> = Signal::new();
pub static ESP_NOW_BREATH_COMMAND: Signal<embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex, BreathCommand> = Signal::new();

pub const MSG_TYPE_LED_CONTROL: u8 = 0x01;
pub const MSG_TYPE_SERVO_CONTROL: u8 = 0x02;
pub const MSG_TYPE_RGB_CONTROL: u8 = 0x03;
pub const MSG_TYPE_BREATH_CONTROL: u8 = 0x04;
pub const MSG_TYPE_MOTOR_CONTROL: u8 = 0x05;

pub const DEVICE_TYPE_LED: u8 = 0x01;
pub const DEVICE_TYPE_SERVO: u8 = 0x02;
pub const DEVICE_TYPE_RGB: u8 = 0x03;
pub const DEVICE_TYPE_BREATH: u8 = 0x04;

pub const ACTION_OFF: u8 = 0x00;
pub const ACTION_ON: u8 = 0x01;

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

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LedCommand {
    On,
    Off,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ServoCommand {
    pub angle: u8,
}

impl ServoCommand {
    pub fn from_action(action: u8) -> Self {
        ServoCommand { angle: action }
    }
    
    pub fn to_degrees(&self) -> u8 {
        self.angle.min(180)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RgbCommand {
    pub color: u8,
}

impl RgbCommand {
    pub fn from_action(action: u8) -> Self {
        RgbCommand { color: action }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BreathCommand {
    pub brightness: u8,
}

impl BreathCommand {
    pub fn from_action(action: u8) -> Self {
        BreathCommand { brightness: action }
    }
    
    pub fn to_percent(&self) -> u8 {
        self.brightness.min(100)
    }
}

#[embassy_executor::task]
pub async fn esp_now_led_control_task(mut led: Output<'static>) {
    println!("ESP-NOW LED control task started on GPIO4");
    
    loop {
        match ESP_NOW_LED_COMMAND.try_take() {
            Some(cmd) => {
                match cmd {
                    LedCommand::On => {
                        led.set_high();
                        println!("LED turned ON via ESP-NOW");
                        display_manager::update_display_content("ESP-NOW: LED ON", 0, 0);
                    }
                    LedCommand::Off => {
                        led.set_low();
                        println!("LED turned OFF via ESP-NOW");
                        display_manager::update_display_content("ESP-NOW: LED OFF", 0, 0);
                    }
                    LedCommand::Unknown => {
                        println!("Unknown ESP-NOW LED command");
                    }
                }
            }
            None => {}
        }
        
        Timer::after(Duration::from_millis(50)).await;
    }
}

pub fn set_esp_now_led_command(cmd: LedCommand) {
    ESP_NOW_LED_COMMAND.signal(cmd);
}

pub fn process_esp_now_message(data: &[u8]) {
    if let Some(msg) = EspNowMessage::from_bytes(data) {
        println!("ESP-NOW Message: type=0x{:02X}, device=0x{:02X}, action=0x{:02X}, reserved=0x{:02X}", 
                 msg.msg_type, msg.device, msg.action, msg.reserved);
        
        match msg.msg_type {
            MSG_TYPE_LED_CONTROL => {
                if msg.device == DEVICE_TYPE_LED {
                    let cmd = match msg.action {
                        ACTION_ON => LedCommand::On,
                        ACTION_OFF => LedCommand::Off,
                        _ => LedCommand::Unknown,
                    };
                    println!("LED control command: {:?}", cmd);
                    set_esp_now_led_command(cmd);
                }
            }
            MSG_TYPE_SERVO_CONTROL => {
                let cmd = ServoCommand::from_action(msg.action);
                println!("Servo control command: angle={}°", cmd.to_degrees());
                ESP_NOW_SERVO_COMMAND.signal(cmd);
            }
            MSG_TYPE_RGB_CONTROL => {
                let cmd = RgbCommand::from_action(msg.action);
                println!("RGB LED control command: color=0x{:02X}", cmd.color);
                ESP_NOW_RGB_COMMAND.signal(cmd);
            }
            MSG_TYPE_BREATH_CONTROL => {
                let cmd = BreathCommand::from_action(msg.action);
                println!("Breath LED control command: brightness={}%", cmd.to_percent());
                ESP_NOW_BREATH_COMMAND.signal(cmd);
            }
            MSG_TYPE_MOTOR_CONTROL => {
                crate::tb6612::process_motor_message(msg.action);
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
pub async fn esp_now_breath_control_task(
    mut ledc: Ledc<'static>,
    breath_gpio: Output<'static>,
) {
    println!("ESP-NOW Breath LED control task started");
    
    ledc.set_global_slow_clock(LSGlobalClkSource::APBClk);
    
    let mut lstimer0 = ledc.timer::<LowSpeed>(timer::Number::Timer0);
    lstimer0.configure(timer::config::Config {
        duty: timer::config::Duty::Duty5Bit,
        clock_source: timer::LSClockSource::APBClk,
        frequency: esp_hal::time::Rate::from_khz(24),
    }).expect("Failed to configure breath timer");

    let mut channel0 = ledc.channel(channel::Number::Channel0, breath_gpio);
    channel0.configure(channel::config::Config {
        timer: &lstimer0,
        duty_pct: 0,
        drive_mode: DriveMode::PushPull,
    }).expect("Failed to configure breath channel");

    let mut current_brightness: u8 = 0;
    let mut is_breathing = false;
    
    loop {
        if let Some(cmd) = ESP_NOW_BREATH_COMMAND.try_take() {
            let brightness = cmd.to_percent();
            println!("Breath LED brightness set to {}%", brightness);
            
            if brightness == 0 {
                is_breathing = false;
                channel0.set_duty(0u8).ok();
                display_manager::update_display_content("Breath: OFF", 2, 0);
            } else if brightness == 100 {
                is_breathing = false;
                channel0.set_duty(100u8).ok();
                display_manager::update_display_content("Breath: ON 100%", 2, 0);
            } else {
                current_brightness = brightness;
                is_breathing = true;
                display_manager::update_display_content(&alloc::format!("Breath: {}%", brightness), 2, 0);
            }
        }
        
        if is_breathing {
            channel0.start_duty_fade(0, current_brightness, 1000)
                .expect("Failed to start duty fade");
            while channel0.is_duty_fade_running() {
                Timer::after(Duration::from_millis(50)).await;
            }
            
            channel0.start_duty_fade(current_brightness, 0, 1000)
                .expect("Failed to start duty fade");
            while channel0.is_duty_fade_running() {
                Timer::after(Duration::from_millis(50)).await;
            }
        } else {
            Timer::after(Duration::from_millis(100)).await;
        }
    }
}

#[embassy_executor::task]
pub async fn esp_now_rgb_control_task(
    rmt: esp_hal::peripherals::RMT<'static>,
    rgb_gpio: Output<'static>,
) {
    println!("ESP-NOW RGB LED control task started");
    
    let rmt = Rmt::new(rmt, Rate::from_mhz(80)).unwrap();
    static mut BUFFER: [esp_hal::rmt::PulseCode; 25] = [esp_hal::rmt::PulseCode(0); 25];
    let mut led = unsafe { 
        let buffer_ref = &mut *core::ptr::addr_of_mut!(BUFFER);
        SmartLedsAdapter::new(rmt.channel0, rgb_gpio, buffer_ref)
    };

    let mut current_color = RGB8::default();
    
    loop {
        if let Some(cmd) = ESP_NOW_RGB_COMMAND.try_take() {
            let color_code = cmd.color;
            println!("RGB LED color set to 0x{:02X}", color_code);
            
            current_color = match color_code {
                0x00 => RGB8 { r: 0, g: 0, b: 0 },
                0x01 => RGB8 { r: 255, g: 0, b: 0 },
                0x02 => RGB8 { r: 0, g: 255, b: 0 },
                0x03 => RGB8 { r: 0, g: 0, b: 255 },
                0x04 => RGB8 { r: 255, g: 255, b: 0 },
                0x05 => RGB8 { r: 255, g: 0, b: 255 },
                0x06 => RGB8 { r: 0, g: 255, b: 255 },
                0x07 => RGB8 { r: 255, g: 255, b: 255 },
                0x08 => RGB8 { r: 128, g: 0, b: 0 },
                0x09 => RGB8 { r: 0, g: 128, b: 0 },
                0x0A => RGB8 { r: 0, g: 0, b: 128 },
                _ => {
                    let r = (color_code >> 5) & 0x07;
                    let g = (color_code >> 2) & 0x07;
                    let b = color_code & 0x03;
                    RGB8 { 
                        r: r.saturating_mul(32), 
                        g: g.saturating_mul(32), 
                        b: b.saturating_mul(64) 
                    }
                }
            };
            
            led.write([current_color].into_iter()).unwrap();
            
            let color_name = match color_code {
                0x00 => "OFF",
                0x01 => "RED",
                0x02 => "GREEN",
                0x03 => "BLUE",
                0x04 => "YELLOW",
                0x05 => "MAGENTA",
                0x06 => "CYAN",
                0x07 => "WHITE",
                0x08 => "DARK RED",
                0x09 => "DARK GREEN",
                0x0A => "DARK BLUE",
                _ => "CUSTOM",
            };
            display_manager::update_display_content(&alloc::format!("RGB: {}", color_name), 3, 0);
        }
        
        Timer::after(Duration::from_millis(50)).await;
    }
}

#[embassy_executor::task]
pub async fn esp_now_ledc_combined_task(
    mut ledc: Ledc<'static>,
    breath_gpio: Output<'static>,
    servo_gpio: Output<'static>,
) {
    println!("ESP-NOW LEDC combined task started (Breath + Servo)");
    
    ledc.set_global_slow_clock(LSGlobalClkSource::APBClk);
    
    let mut lstimer0 = ledc.timer::<LowSpeed>(timer::Number::Timer0);
    lstimer0.configure(timer::config::Config {
        duty: timer::config::Duty::Duty5Bit,
        clock_source: timer::LSClockSource::APBClk,
        frequency: esp_hal::time::Rate::from_khz(24),
    }).expect("Failed to configure breath timer");

    let mut lstimer1 = ledc.timer::<LowSpeed>(timer::Number::Timer1);
    lstimer1.configure(timer::config::Config {
        duty: timer::config::Duty::Duty13Bit,
        clock_source: timer::LSClockSource::APBClk,
        frequency: esp_hal::time::Rate::from_hz(50),
    }).expect("Failed to configure servo timer");

    let mut breath_channel = ledc.channel(channel::Number::Channel0, breath_gpio);
    breath_channel.configure(channel::config::Config {
        timer: &lstimer0,
        duty_pct: 0,
        drive_mode: DriveMode::PushPull,
    }).expect("Failed to configure breath channel");

    let mut servo_channel = ledc.channel(channel::Number::Channel1, servo_gpio);
    servo_channel.configure(channel::config::Config {
        timer: &lstimer1,
        duty_pct: 8,
        drive_mode: DriveMode::PushPull,
    }).expect("Failed to configure servo channel");

    println!("Breath LED initialized on GPIO9 (24kHz PWM)");
    println!("Servo initialized on GPIO17 (50Hz PWM)");

    let mut current_brightness: u8 = 0;
    let mut is_breathing = false;
    
    loop {
        if let Some(cmd) = ESP_NOW_BREATH_COMMAND.try_take() {
            let brightness = cmd.to_percent();
            println!("Breath LED brightness set to {}%", brightness);
            
            if brightness == 0 {
                is_breathing = false;
                breath_channel.set_duty(0u8).ok();
                display_manager::update_display_content("Breath: OFF", 2, 0);
            } else if brightness == 100 {
                is_breathing = false;
                breath_channel.set_duty(100u8).ok();
                display_manager::update_display_content("Breath: ON 100%", 2, 0);
            } else {
                current_brightness = brightness;
                is_breathing = true;
                display_manager::update_display_content(&alloc::format!("Breath: {}%", brightness), 2, 0);
            }
        }
        
        if let Some(cmd) = ESP_NOW_SERVO_COMMAND.try_take() {
            let angle = cmd.to_degrees();
            println!("Servo angle set to {} degrees", angle);
            
            let duty = match angle {
                0 => 5u8,
                180 => 10u8,
                a => {
                    let ratio = a as f32 / 180.0;
                    (5.0 + ratio * 5.0) as u8
                }
            };
            
            servo_channel.set_duty(duty).ok();
            display_manager::update_display_content(&alloc::format!("Servo: {} deg", angle), 1, 0);
        }
        
        if is_breathing {
            breath_channel.start_duty_fade(0, current_brightness, 1000)
                .expect("Failed to start duty fade");
            while breath_channel.is_duty_fade_running() {
                if ESP_NOW_SERVO_COMMAND.try_take().is_some() {
                    let cmd = ESP_NOW_SERVO_COMMAND.try_take().unwrap_or(ServoCommand { angle: 90 });
                    let angle = cmd.to_degrees();
                    let duty = (5.0 + (angle as f32 / 180.0) * 5.0) as u8;
                    servo_channel.set_duty(duty).ok();
                    display_manager::update_display_content(&alloc::format!("Servo: {} deg", angle), 1, 0);
                }
                Timer::after(Duration::from_millis(50)).await;
            }
            
            breath_channel.start_duty_fade(current_brightness, 0, 1000)
                .expect("Failed to start duty fade");
            while breath_channel.is_duty_fade_running() {
                Timer::after(Duration::from_millis(50)).await;
            }
        } else {
            Timer::after(Duration::from_millis(50)).await;
        }
    }
}
