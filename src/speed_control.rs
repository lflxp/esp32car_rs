use core::sync::atomic::{AtomicU8, Ordering};

extern crate alloc;

pub const SPEED_MIN: u8 = 20;
pub const SPEED_MAX: u8 = 255;
pub const SPEED_DEFAULT: u8 = 100;
pub const SPEED_STEP: u8 = 20;

pub const MODE_MICRO: u8 = 0x00;
pub const MODE_CONTINUOUS: u8 = 0x01;

static CURRENT_SPEED: AtomicU8 = AtomicU8::new(SPEED_DEFAULT);
static CURRENT_MODE: AtomicU8 = AtomicU8::new(MODE_CONTINUOUS);

fn update_speed_display() {
    let speed = get_speed();
    let mode = mode_name();
    crate::display_manager::update_display_content(
        &alloc::format!("Spd:{} M:{}", speed, mode),
        2, 0
    );
}

pub fn get_speed() -> u8 {
    CURRENT_SPEED.load(Ordering::SeqCst)
}

pub fn set_speed(speed: u8) {
    let speed = speed.clamp(SPEED_MIN, SPEED_MAX);
    CURRENT_SPEED.store(speed, Ordering::SeqCst);
    update_speed_display();
}

pub fn speed_up() -> u8 {
    let current = get_speed();
    let new_speed = if current >= SPEED_MAX - SPEED_STEP {
        SPEED_MAX
    } else {
        current + SPEED_STEP
    };
    set_speed(new_speed);
    new_speed
}

pub fn speed_down() -> u8 {
    let current = get_speed();
    let new_speed = if current <= SPEED_MIN + SPEED_STEP {
        SPEED_MIN
    } else {
        current - SPEED_STEP
    };
    set_speed(new_speed);
    new_speed
}

pub fn speed_reset() -> u8 {
    set_speed(SPEED_DEFAULT);
    SPEED_DEFAULT
}

pub fn get_mode() -> u8 {
    CURRENT_MODE.load(Ordering::SeqCst)
}

pub fn set_mode(mode: u8) {
    CURRENT_MODE.store(mode, Ordering::SeqCst);
    update_speed_display();
}

pub fn is_continuous_mode() -> bool {
    get_mode() == MODE_CONTINUOUS
}

pub fn is_micro_mode() -> bool {
    get_mode() == MODE_MICRO
}

pub fn mode_name() -> &'static str {
    if is_continuous_mode() {
        "C"
    } else {
        "M"
    }
}
