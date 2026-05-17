#![no_std]
#![no_main]
#![deny(clippy::mem_forget)]
#![deny(clippy::large_stack_frames)]

use embassy_executor::Spawner;
use embassy_time::{Duration, Timer};
use esp_hal::clock::CpuClock;
use esp_hal::timer::timg::TimerGroup;
use esp_hal::gpio::{Level, Output, OutputConfig};
use esp_hal::i2c::master::{Config, I2c};
use esp_hal::interrupt::software::SoftwareInterruptControl;

use esp_println::println;
use {esp_backtrace as _, esp_println as _};

esp_bootloader_esp_idf::esp_app_desc!();

#[esp_rtos::main]
async fn main(spawner: Spawner) -> ! {
    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

    esp_alloc::heap_allocator!(size: 32 * 1024);

    let timg0 = TimerGroup::new(peripherals.TIMG0);
    let sw_int = SoftwareInterruptControl::new(peripherals.SW_INTERRUPT);
    esp_rtos::start(timg0.timer0, sw_int.software_interrupt0);

    println!("ESP32-C3 initialized!");

    // I2C for SSD1306 OLED (100kHz)
    // GPIO10 = SDA, GPIO7 = SCL (避免使用 Strapping Pins GPIO8/GPIO9)
    let i2c: I2c<'_, esp_hal::Async> = I2c::new(peripherals.I2C0, Config::default())
        .expect("Failed to initialize I2C")
        .with_sda(peripherals.GPIO10)
        .with_scl(peripherals.GPIO7)
        .into_async();
    
    println!("I2C initialized on GPIO10(SDA) and GPIO7(SCL)");
    
    // Start display task
    spawner.spawn(display_task(i2c)).unwrap();

    // TB6612 Motor Driver
    // GPIO0 -> AIN1 (Motor A direction 1)
    // GPIO1 -> AIN2 (Motor A direction 2)
    // GPIO2 -> PWMA (Motor A PWM)
    // GPIO3 -> BIN1 (Motor B direction 1)
    // GPIO4 -> BIN2 (Motor B direction 2)
    // GPIO5 -> PWMB (Motor B PWM)
    // GPIO6 -> STBY (Standby control)
    let motor_ain1 = Output::new(peripherals.GPIO0, Level::Low, OutputConfig::default());
    let motor_ain2 = Output::new(peripherals.GPIO1, Level::Low, OutputConfig::default());
    let motor_pwma = Output::new(peripherals.GPIO2, Level::Low, OutputConfig::default());
    let motor_bin1 = Output::new(peripherals.GPIO3, Level::Low, OutputConfig::default());
    let motor_bin2 = Output::new(peripherals.GPIO4, Level::Low, OutputConfig::default());
    let motor_pwmb = Output::new(peripherals.GPIO5, Level::Low, OutputConfig::default());
    let motor_stby = Some(Output::new(peripherals.GPIO6, Level::Low, OutputConfig::default()));
    
    spawner.spawn(rustdemo1::tb6612::tb6612_motor_control_task(
        motor_ain1, motor_ain2, motor_pwma,
        motor_bin1, motor_bin2, motor_pwmb,
        motor_stby
    )).unwrap();
    println!("TB6612 Motor control task started (GPIO0-6)");

    // Demo: Motor control sequence
    loop {
        println!("Motor: Forward");
        rustdemo1::tb6612::set_motor_command(rustdemo1::tb6612::MotorCommand::new(100, 100));
        rustdemo1::display_manager::update_display_content("Motor: Forward", 0, 0);
        Timer::after(Duration::from_millis(2000)).await;

        println!("Motor: Stop");
        rustdemo1::tb6612::set_motor_command(rustdemo1::tb6612::MotorCommand::new(0, 0));
        rustdemo1::display_manager::update_display_content("Motor: Stop", 0, 0);
        Timer::after(Duration::from_millis(1000)).await;

        println!("Motor: Backward");
        rustdemo1::tb6612::set_motor_command(rustdemo1::tb6612::MotorCommand::new(-100, -100));
        rustdemo1::display_manager::update_display_content("Motor: Backward", 0, 0);
        Timer::after(Duration::from_millis(2000)).await;

        println!("Motor: Stop");
        rustdemo1::tb6612::set_motor_command(rustdemo1::tb6612::MotorCommand::new(0, 0));
        rustdemo1::display_manager::update_display_content("Motor: Stop", 0, 0);
        Timer::after(Duration::from_millis(1000)).await;

        println!("Motor: Turn Left");
        rustdemo1::tb6612::set_motor_command(rustdemo1::tb6612::MotorCommand::new(-80, 80));
        rustdemo1::display_manager::update_display_content("Motor: Turn Left", 0, 0);
        Timer::after(Duration::from_millis(1500)).await;

        println!("Motor: Turn Right");
        rustdemo1::tb6612::set_motor_command(rustdemo1::tb6612::MotorCommand::new(80, -80));
        rustdemo1::display_manager::update_display_content("Motor: Turn Right", 0, 0);
        Timer::after(Duration::from_millis(1500)).await;

        println!("Motor: Stop");
        rustdemo1::tb6612::set_motor_command(rustdemo1::tb6612::MotorCommand::new(0, 0));
        rustdemo1::display_manager::update_display_content("Motor: Stop", 0, 0);
        Timer::after(Duration::from_millis(2000)).await;
    }
}

#[embassy_executor::task]
pub async fn display_task(i2c: esp_hal::i2c::master::I2c<'static, esp_hal::Async>) {
    use ssd1306::{prelude::*, I2CDisplayInterface, Ssd1306};
    use embedded_graphics::{mono_font::ascii::FONT_6X10, pixelcolor::BinaryColor, prelude::*, text::Text, mono_font::MonoTextStyle};

    println!("Display task: Initializing SSD1306...");
    println!("Note: Make sure SDA/SCL have external pull-up resistors (4.7k-10k)");
    
    let interface = I2CDisplayInterface::new(i2c);
    let mut display = Ssd1306::new(interface, DisplaySize128x32, DisplayRotation::Rotate0)
        .into_buffered_graphics_mode();
    
    match display.init() {
        Ok(_) => {
            println!("Display task: Display initialized successfully");
            
            let _ = display.clear(BinaryColor::Off);
            let style = MonoTextStyle::new(&FONT_6X10, BinaryColor::On);
            let _ = Text::new("ESP32-C3", Point::new(0, 6), style).draw(&mut display);
            let _ = Text::new("TB6612 Ready", Point::new(0, 18), style).draw(&mut display);
            let _ = display.flush();
            
            println!("Display task: Initial content displayed");
        }
        Err(_) => {
            println!("ERROR: Failed to initialize display");
            println!("Possible causes:");
            println!("  1. Check wiring: SDA->GPIO10, SCL->GPIO7");
            println!("  2. Add pull-up resistors (4.7k-10k) on SDA/SCL");
            println!("  3. Check SSD1306 I2C address (0x3C or 0x3D)");
            println!("  4. Verify SSD1306 power supply (3.3V or 5V)");
            return;
        }
    }
    
    loop {
        Timer::after(Duration::from_millis(200)).await;
        
        let content = rustdemo1::display_manager::get_display_content();
        
        let _ = display.clear(BinaryColor::Off);
        let style = MonoTextStyle::new(&FONT_6X10, BinaryColor::On);
        
        for line_idx in 0..3 {
            let text = content.line_str(line_idx);
            if !text.is_empty() {
                let x_pos = content.get_x_position(line_idx) as i32;
                let y_pos = 6 + (line_idx as i32) * 10;
                let _ = Text::new(text, Point::new(x_pos, y_pos), style).draw(&mut display);
            }
        }
        
        let _ = display.flush();
    }
}
