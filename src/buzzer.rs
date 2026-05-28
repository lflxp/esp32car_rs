use embassy_sync::signal::Signal;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use esp_hal::gpio::Output;
use embassy_time::{Duration, Timer};

pub static BUZZER_SIGNAL: Signal<CriticalSectionRawMutex, bool> = Signal::new();

#[embassy_executor::task]
pub async fn buzzer_task(mut buzzer_pin: Output<'static>) {
    loop {
        let beep = BUZZER_SIGNAL.wait().await;
        if beep {
            buzzer_pin.set_low();
            Timer::after(Duration::from_millis(50)).await;
            buzzer_pin.set_high();
        }
    }
}

pub fn beep() {
    BUZZER_SIGNAL.signal(true);
}