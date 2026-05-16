use embassy_sync::signal::Signal;
use embassy_time::{Duration, Timer};
use esp_hal::gpio::Output;
use esp_println::println;

use crate::display_manager;

extern crate alloc;

pub static ESP_NOW_MOTOR_COMMAND: Signal<embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex, MotorCommand> = Signal::new();

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotorCommand {
    pub left_speed: i8,
    pub right_speed: i8,
}

impl MotorCommand {
    pub fn new(left_speed: i8, right_speed: i8) -> Self {
        MotorCommand { left_speed, right_speed }
    }
    
    pub fn from_action(action: u8) -> Self {
        match action {
            0x01 => MotorCommand::new(100, 100),
            0x02 => MotorCommand::new(-100, -100),
            0x03 => MotorCommand::new(-80, 80),
            0x04 => MotorCommand::new(80, -80),
            0x05 => MotorCommand::new(50, 50),
            0x06 => MotorCommand::new(-50, -50),
            0x00 => MotorCommand::new(0, 0),
            _ => MotorCommand::new(0, 0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MotorDirection {
    Forward,
    Backward,
    Stop,
    Brake,
}

fn set_motor_direction(
    in1: &mut Output<'_>,
    in2: &mut Output<'_>,
    direction: MotorDirection,
) {
    match direction {
        MotorDirection::Forward => {
            in1.set_low();
            in2.set_high();
        }
        MotorDirection::Backward => {
            in1.set_high();
            in2.set_low();
        }
        MotorDirection::Stop => {
            in1.set_low();
            in2.set_low();
        }
        MotorDirection::Brake => {
            in1.set_high();
            in2.set_high();
        }
    }
}

#[embassy_executor::task]
pub async fn tb6612_motor_control_task(
    mut ain1: Output<'static>,
    mut ain2: Output<'static>,
    mut pwma: Output<'static>,
    mut bin1: Output<'static>,
    mut bin2: Output<'static>,
    mut pwmb: Output<'static>,
    mut stby: Option<Output<'static>>,
) {
    println!("TB6612 Motor control task started");
    
    if let Some(ref mut stby_pin) = stby {
        stby_pin.set_high();
        println!("TB6612 STBY enabled");
    }
    
    pwma.set_high();
    pwmb.set_high();
    println!("Motor PWM pins set to high (full speed without LEDC)");
    
    let mut left_speed: i8 = 0;
    let mut right_speed: i8 = 0;
    let mut left_direction = MotorDirection::Stop;
    let mut right_direction = MotorDirection::Stop;
    
    loop {
        if let Some(cmd) = ESP_NOW_MOTOR_COMMAND.try_take() {
            println!("Motor command: left={}, right={}", cmd.left_speed, cmd.right_speed);
            
            left_speed = cmd.left_speed;
            right_speed = cmd.right_speed;
            
            left_direction = if left_speed > 0 {
                MotorDirection::Forward
            } else if left_speed < 0 {
                MotorDirection::Backward
            } else {
                MotorDirection::Stop
            };
            
            right_direction = if right_speed > 0 {
                MotorDirection::Forward
            } else if right_speed < 0 {
                MotorDirection::Backward
            } else {
                MotorDirection::Stop
            };
            
            set_motor_direction(&mut ain1, &mut ain2, left_direction);
            set_motor_direction(&mut bin1, &mut bin2, right_direction);
            
            let left_dir = match left_direction {
                MotorDirection::Forward => "F",
                MotorDirection::Backward => "B",
                MotorDirection::Stop => "S",
                MotorDirection::Brake => "X",
            };
            let right_dir = match right_direction {
                MotorDirection::Forward => "F",
                MotorDirection::Backward => "B",
                MotorDirection::Stop => "S",
                MotorDirection::Brake => "X",
            };
            
            display_manager::update_display_content(
                &alloc::format!("M:L{}{} R{}{}", left_dir, left_speed.abs(), right_dir, right_speed.abs()),
                1, 0
            );
        }
        
        Timer::after(Duration::from_millis(50)).await;
    }
}

pub fn set_motor_command(cmd: MotorCommand) {
    ESP_NOW_MOTOR_COMMAND.signal(cmd);
}

pub const MSG_TYPE_MOTOR_CONTROL: u8 = 0x05;

pub const MOTOR_ACTION_FORWARD: u8 = 0x01;
pub const MOTOR_ACTION_BACKWARD: u8 = 0x02;
pub const MOTOR_ACTION_TURN_LEFT: u8 = 0x03;
pub const MOTOR_ACTION_TURN_RIGHT: u8 = 0x04;
pub const MOTOR_ACTION_SLOW_FORWARD: u8 = 0x05;
pub const MOTOR_ACTION_SLOW_BACKWARD: u8 = 0x06;
pub const MOTOR_ACTION_STOP: u8 = 0x00;

pub fn process_motor_message(action: u8) {
    let cmd = MotorCommand::from_action(action);
    println!("Motor control: left={}, right={} (action=0x{:02X})", cmd.left_speed, cmd.right_speed, action);
    set_motor_command(cmd);
}
