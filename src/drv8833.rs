use embassy_sync::signal::Signal;
use embassy_time::{Duration, Timer, Instant};
use esp_hal::gpio::Output;
use esp_println::println;

extern crate alloc;

pub static ESP_NOW_MOTOR_COMMAND: Signal<embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex, MotorCommand> = Signal::new();

const DEFAULT_ACTION_DURATION_MS: u64 = 1000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotorCommand {
    pub left_speed: i16,
    pub right_speed: i16,
}

impl MotorCommand {
    pub fn new(left_speed: i16, right_speed: i16) -> Self {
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
    
    pub fn from_action_with_speed(action: u8, speed: u8) -> Self {
        let speed_val = speed as i16;
        match action {
            0x01 => MotorCommand::new(speed_val, speed_val),
            0x02 => MotorCommand::new(-speed_val, -speed_val),
            0x03 => MotorCommand::new(-speed_val, speed_val),
            0x04 => MotorCommand::new(speed_val, -speed_val),
            0x05 => MotorCommand::new(speed_val / 2, speed_val / 2),
            0x06 => MotorCommand::new(-speed_val / 2, -speed_val / 2),
            0x00 => MotorCommand::new(0, 0),
            _ => MotorCommand::new(0, 0),
        }
    }
    
    pub fn is_stop(&self) -> bool {
        self.left_speed == 0 && self.right_speed == 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MotorDirection {
    Forward,
    Backward,
    Coast,
    Brake,
}

fn set_motor_direction(
    in1: &mut Output<'_>,
    in2: &mut Output<'_>,
    direction: MotorDirection,
) {
    match direction {
        MotorDirection::Forward => {
            in1.set_high();
            in2.set_low();
        }
        MotorDirection::Backward => {
            in1.set_low();
            in2.set_high();
        }
        MotorDirection::Coast => {
            in1.set_low();
            in2.set_low();
        }
        MotorDirection::Brake => {
            in1.set_high();
            in2.set_high();
        }
    }
}

fn stop_motors(
    ain1: &mut Output<'_>,
    ain2: &mut Output<'_>,
    bin1: &mut Output<'_>,
    bin2: &mut Output<'_>,
) {
    set_motor_direction(ain1, ain2, MotorDirection::Coast);
    set_motor_direction(bin1, bin2, MotorDirection::Coast);
}

#[embassy_executor::task]
pub async fn drv8833_motor_control_task(
    mut ain1: Output<'static>,
    mut ain2: Output<'static>,
    mut bin1: Output<'static>,
    mut bin2: Output<'static>,
    mut nsleep: Option<Output<'static>>,
) {
    println!("DRV8833 Motor control task started");
    println!("Motor action duration: {}ms", DEFAULT_ACTION_DURATION_MS);
    
    if let Some(ref mut nsleep_pin) = nsleep {
        nsleep_pin.set_high();
        println!("DRV8833 nSLEEP enabled (chip awake)");
    }
    
    println!("DRV8833 Motor ready (no separate PWM pins needed)");
    
    let mut action_end_time: Option<Instant> = None;
    
    loop {
        if let Some(cmd) = ESP_NOW_MOTOR_COMMAND.try_take() {
            println!("Motor command: left={}, right={}", cmd.left_speed, cmd.right_speed);
            
            if cmd.is_stop() {
                stop_motors(&mut ain1, &mut ain2, &mut bin1, &mut bin2);
                action_end_time = None;
                println!("Motor: Stopped");
            } else {
                let left_direction = if cmd.left_speed > 0 {
                    MotorDirection::Forward
                } else if cmd.left_speed < 0 {
                    MotorDirection::Backward
                } else {
                    MotorDirection::Coast
                };
                
                let right_direction = if cmd.right_speed > 0 {
                    MotorDirection::Forward
                } else if cmd.right_speed < 0 {
                    MotorDirection::Backward
                } else {
                    MotorDirection::Coast
                };
                
                set_motor_direction(&mut ain1, &mut ain2, left_direction);
                set_motor_direction(&mut bin1, &mut bin2, right_direction);
                
                action_end_time = Some(Instant::now() + Duration::from_millis(DEFAULT_ACTION_DURATION_MS));
                println!("Motor: L={:?} R={:?} (auto-stop in {}ms)", 
                         left_direction, right_direction, DEFAULT_ACTION_DURATION_MS);
            }
        }
        
        if let Some(end_time) = action_end_time {
            if Instant::now() >= end_time {
                stop_motors(&mut ain1, &mut ain2, &mut bin1, &mut bin2);
                action_end_time = None;
                println!("Motor: Auto-stopped after {}ms", DEFAULT_ACTION_DURATION_MS);
            }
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
