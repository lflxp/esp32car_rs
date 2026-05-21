use embassy_sync::signal::Signal;
use embassy_time::{Duration, Timer, Instant};
use esp_hal::gpio::Output;
use esp_println::println;

extern crate alloc;

pub static MOTOR_COMMAND_SIGNAL: Signal<embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex, MotorCommand> = Signal::new();

const COMMAND_TIMEOUT_MS: u64 = 300;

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
    
    pub fn status_name(&self) -> &'static str {
        if self.is_stop() {
            "Stop"
        } else if self.left_speed > 0 && self.right_speed > 0 {
            if self.left_speed > 80 { "Forward" } else { "Slow Fwd" }
        } else if self.left_speed < 0 && self.right_speed < 0 {
            if self.left_speed < -80 { "Backward" } else { "Slow Bwd" }
        } else if self.left_speed < 0 && self.right_speed > 0 {
            "Turn Left"
        } else if self.left_speed > 0 && self.right_speed < 0 {
            "Turn Right"
        } else if self.left_speed == 0 && self.right_speed != 0 {
            if self.right_speed > 0 { "Spin R" } else { "Spin L" }
        } else if self.left_speed != 0 && self.right_speed == 0 {
            if self.left_speed > 0 { "Spin L" } else { "Spin R" }
        } else {
            "Unknown"
        }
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

fn update_motor_display(status: &str) {
    crate::display_manager::update_display_content(status, 1, 0);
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
    println!("Motor heartbeat timeout: {}ms", COMMAND_TIMEOUT_MS);
    
    if let Some(ref mut nsleep_pin) = nsleep {
        nsleep_pin.set_high();
        println!("DRV8833 nSLEEP enabled (chip awake)");
    }
    
    println!("DRV8833 Motor ready (heartbeat mode)");
    
    update_motor_display("Motor: Ready");
    
    let mut last_command_time: Option<Instant> = None;
    let mut last_status: &'static str = "Ready";
    
    loop {
        if let Some(cmd) = MOTOR_COMMAND_SIGNAL.try_take() {
            let status = cmd.status_name();
            
            if cmd.is_stop() {
                stop_motors(&mut ain1, &mut ain2, &mut bin1, &mut bin2);
                last_command_time = None;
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
                
                last_command_time = Some(Instant::now());
            }
            
            if status != last_status {
                println!("Motor: {}", status);
                update_motor_display(&alloc::format!("Motor: {}", status));
                last_status = status;
            }
        }
        
        if let Some(last_time) = last_command_time {
            let elapsed = Instant::now().duration_since(last_time);
            if elapsed > Duration::from_millis(COMMAND_TIMEOUT_MS) {
                stop_motors(&mut ain1, &mut ain2, &mut bin1, &mut bin2);
                last_command_time = None;
                
                if last_status != "Stop" {
                    println!("Motor: Timeout Stop");
                    update_motor_display("Motor: Stop");
                    last_status = "Stop";
                }
            }
        }
        
        Timer::after(Duration::from_millis(5)).await;
    }
}

pub fn set_motor_command(cmd: MotorCommand) {
    MOTOR_COMMAND_SIGNAL.signal(cmd);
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
    set_motor_command(cmd);
}
