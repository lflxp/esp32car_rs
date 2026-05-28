use embassy_sync::signal::Signal;
use embassy_time::{Duration, Timer, Instant};
use esp_hal::gpio::Output;
use esp_println::println;

extern crate alloc;

pub static MOTOR_COMMAND_SIGNAL: Signal<embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex, MotorCommand> = Signal::new();

const COMMAND_TIMEOUT_MS: u64 = 200;

pub const MOTOR_ACTION_SPEED_UP: u8 = 0x10;
pub const MOTOR_ACTION_SPEED_DOWN: u8 = 0x11;
pub const MOTOR_ACTION_SPEED_RESET: u8 = 0x12;
pub const MOTOR_ACTION_MODE_MICRO: u8 = 0x20;
pub const MOTOR_ACTION_MODE_CONTINUOUS: u8 = 0x21;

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
        let speed = crate::speed_control::get_speed() as i16;
        match action {
            0x01 => MotorCommand::new(-speed, -speed),
            0x02 => MotorCommand::new(speed, speed),
            0x03 => MotorCommand::new(-speed, speed),
            0x04 => MotorCommand::new(speed, -speed),
            0x05 => MotorCommand::new(-speed / 2, -speed / 2),
            0x06 => MotorCommand::new(speed / 2, speed / 2),
            0x00 => MotorCommand::new(0, 0),
            _ => MotorCommand::new(0, 0),
        }
    }
    
    pub fn from_action_with_speed(action: u8, speed: u8) -> Self {
        let speed_val = speed as i16;
        match action {
            0x01 => MotorCommand::new(-speed_val, -speed_val),
            0x02 => MotorCommand::new(speed_val, speed_val),
            0x03 => MotorCommand::new(-speed_val, speed_val),
            0x04 => MotorCommand::new(speed_val, -speed_val),
            0x05 => MotorCommand::new(-speed_val / 2, -speed_val / 2),
            0x06 => MotorCommand::new(speed_val / 2, speed_val / 2),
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

fn set_motor_with_pwm(
    in1: &mut Output<'_>,
    in2: &mut Output<'_>,
    direction: MotorDirection,
    speed: u8,
    pwm_counter: u8,
) {
    if speed == 0 {
        set_motor_direction(in1, in2, MotorDirection::Coast);
        return;
    }
    
    let is_on = pwm_counter < speed;
    
    match direction {
        MotorDirection::Forward => {
            if is_on {
                in1.set_high();
                in2.set_low();
            } else {
                in1.set_low();
                in2.set_low();
            }
        }
        MotorDirection::Backward => {
            if is_on {
                in1.set_low();
                in2.set_high();
            } else {
                in1.set_low();
                in2.set_low();
            }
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
    println!("Motor heartbeat timeout: {}ms (micro mode)", COMMAND_TIMEOUT_MS);
    
    if let Some(ref mut nsleep_pin) = nsleep {
        nsleep_pin.set_high();
        println!("DRV8833 nSLEEP enabled (chip awake)");
    }
    
    println!("DRV8833 Motor ready (PWM speed control)");
    
    update_motor_display("Motor: Ready");
    
    let mut last_command_time: Option<Instant> = None;
    let mut last_status: &'static str = "Ready";
    
    let mut pwm_counter: u8 = 0;
    let mut current_speed: u8 = 0;
    let mut current_left_direction = MotorDirection::Coast;
    let mut current_right_direction = MotorDirection::Coast;
    
    loop {
        pwm_counter = pwm_counter.wrapping_add(1);
        
        if let Some(cmd) = MOTOR_COMMAND_SIGNAL.try_take() {
            let status = cmd.status_name();
            
            if cmd.is_stop() {
                current_speed = 0;
                current_left_direction = MotorDirection::Coast;
                current_right_direction = MotorDirection::Coast;
                last_command_time = None;
            } else {
                current_speed = crate::speed_control::get_speed();
                
                current_left_direction = if cmd.left_speed > 0 {
                    MotorDirection::Forward
                } else if cmd.left_speed < 0 {
                    MotorDirection::Backward
                } else {
                    MotorDirection::Coast
                };
                
                current_right_direction = if cmd.right_speed > 0 {
                    MotorDirection::Forward
                } else if cmd.right_speed < 0 {
                    MotorDirection::Backward
                } else {
                    MotorDirection::Coast
                };
                
                if crate::speed_control::is_micro_mode() {
                    last_command_time = Some(Instant::now());
                } else {
                    last_command_time = None;
                }
            }
            
            if status != last_status {
                println!("Motor: {} (speed={})", status, current_speed);
                update_motor_display(&alloc::format!("Motor: {}", status));
                last_status = status;
            }
        }
        
        if current_speed > 0 {
            set_motor_with_pwm(&mut ain1, &mut ain2, current_left_direction, current_speed, pwm_counter);
            set_motor_with_pwm(&mut bin1, &mut bin2, current_right_direction, current_speed, pwm_counter);
        } else {
            set_motor_direction(&mut ain1, &mut ain2, MotorDirection::Coast);
            set_motor_direction(&mut bin1, &mut bin2, MotorDirection::Coast);
        }
        
        if let Some(last_time) = last_command_time {
            let elapsed = Instant::now().duration_since(last_time);
            if elapsed > Duration::from_millis(COMMAND_TIMEOUT_MS) {
                current_speed = 0;
                current_left_direction = MotorDirection::Coast;
                current_right_direction = MotorDirection::Coast;
                last_command_time = None;
                
                if last_status != "Stop" {
                    println!("Motor: Timeout Stop");
                    update_motor_display("Motor: Stop");
                    last_status = "Stop";
                }
            }
        }
        
        Timer::after(Duration::from_micros(100)).await;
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
pub const MOTOR_ACTION_BUZZER_TEST: u8 = 0x30;

pub fn set_motor_action(action: u8) {
    match action {
        MOTOR_ACTION_SPEED_UP => {
            let new_speed = crate::speed_control::speed_up();
            println!("Speed up: {}", new_speed);
        }
        MOTOR_ACTION_SPEED_DOWN => {
            let new_speed = crate::speed_control::speed_down();
            println!("Speed down: {}", new_speed);
        }
        MOTOR_ACTION_SPEED_RESET => {
            let new_speed = crate::speed_control::speed_reset();
            println!("Speed reset: {}", new_speed);
        }
        MOTOR_ACTION_MODE_MICRO => {
            crate::speed_control::set_mode(crate::speed_control::MODE_MICRO);
            println!("Mode: Micro (heartbeat timeout)");
        }
        MOTOR_ACTION_MODE_CONTINUOUS => {
            crate::speed_control::set_mode(crate::speed_control::MODE_CONTINUOUS);
            println!("Mode: Continuous (no timeout)");
        }
        MOTOR_ACTION_BUZZER_TEST => {
            crate::buzzer::beep();
            println!("Buzzer test: beep!");
        }
        MOTOR_ACTION_FORWARD | MOTOR_ACTION_BACKWARD | MOTOR_ACTION_TURN_LEFT | 
        MOTOR_ACTION_TURN_RIGHT | MOTOR_ACTION_SLOW_FORWARD | MOTOR_ACTION_SLOW_BACKWARD | 
        MOTOR_ACTION_STOP => {
            crate::buzzer::beep();
            let cmd = MotorCommand::from_action(action);
            set_motor_command(cmd);
        }
        _ => {
            let cmd = MotorCommand::from_action(action);
            set_motor_command(cmd);
        }
    }
}

pub fn process_motor_message(action: u8) {
    let cmd = MotorCommand::from_action(action);
    set_motor_command(cmd);
}
