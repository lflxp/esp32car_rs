use bleps::{
    ad_structure::{
        AdStructure, BR_EDR_NOT_SUPPORTED, LE_GENERAL_DISCOVERABLE,
        create_advertising_data,
    },
    asynch::Ble,
    async_attribute_server::AttributeServer,
    attribute_server::WorkResult,
    gatt,
};
use esp_println::println;
use esp_radio::ble::controller::BleConnector;
use core::ptr::{addr_of, addr_of_mut};

extern crate alloc;

pub const DEVICE_NAME: &str = "ESP32-C3-Car";

pub const MOTOR_ACTION_STOP: u8 = 0x00;
pub const MOTOR_ACTION_FORWARD: u8 = 0x01;
pub const MOTOR_ACTION_BACKWARD: u8 = 0x02;
pub const MOTOR_ACTION_TURN_LEFT: u8 = 0x03;
pub const MOTOR_ACTION_TURN_RIGHT: u8 = 0x04;
pub const MOTOR_ACTION_SLOW_FORWARD: u8 = 0x05;
pub const MOTOR_ACTION_SLOW_BACKWARD: u8 = 0x06;

pub static mut MOTOR_ACTION: u8 = 0x00;
pub static mut MOTOR_STATUS: u8 = 0x00;

static mut MOTOR_CONTROL_DATA: [u8; 1] = [0x00];
static mut MOTOR_STATUS_DATA: [u8; 1] = [0x00];

fn motor_control_read(offset: usize, data: &mut [u8]) -> usize {
    let off = offset as usize;
    unsafe {
        let control_data = &*addr_of!(MOTOR_CONTROL_DATA);
        if off < control_data.len() {
            let len = control_data.len() - off;
            let len = len.min(data.len());
            if len > 0 {
                data[..len].copy_from_slice(&control_data[off..off + len]);
                return len;
            }
        }
    }
    0
}

fn motor_control_write(_offset: usize, data: &[u8]) {
    if data.is_empty() {
        return;
    }
    
    let action = data[0];
    println!("BLE: Received motor action 0x{:02X}", action);
    
    let valid_action = match action {
        MOTOR_ACTION_STOP => true,
        MOTOR_ACTION_FORWARD => true,
        MOTOR_ACTION_BACKWARD => true,
        MOTOR_ACTION_TURN_LEFT => true,
        MOTOR_ACTION_TURN_RIGHT => true,
        MOTOR_ACTION_SLOW_FORWARD => true,
        MOTOR_ACTION_SLOW_BACKWARD => true,
        _ => {
            println!("BLE: Invalid action 0x{:02X}", action);
            false
        }
    };
    
    if valid_action {
        unsafe { 
            MOTOR_ACTION = action;
            *addr_of_mut!(MOTOR_CONTROL_DATA) = [action];
        }
        crate::drv8833::set_motor_command(
            crate::drv8833::MotorCommand::from_action(action)
        );
        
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
        
        crate::display_manager::update_display_content(
            &alloc::format!("BLE: {}", action_name),
            0, 0
        );
    }
}

fn motor_status_read(offset: usize, data: &mut [u8]) -> usize {
    let off = offset as usize;
    unsafe {
        let status_data = &*addr_of!(MOTOR_STATUS_DATA);
        if off < status_data.len() {
            let len = status_data.len() - off;
            let len = len.min(data.len());
            if len > 0 {
                data[..len].copy_from_slice(&status_data[off..off + len]);
                return len;
            }
        }
    }
    0
}

async fn run_ble_connection(ble: &mut Ble<BleConnector<'static>>) {
    gatt!([
        service {
            uuid: "937312e0-2354-11eb-9f10-fbc30a62cf38",
            characteristics: [
                characteristic {
                    uuid: "937312e1-2354-11eb-9f10-fbc30a62cf38",
                    read: motor_control_read,
                    write: motor_control_write,
                },
                characteristic {
                    uuid: "937312e2-2354-11eb-9f10-fbc30a62cf38",
                    read: motor_status_read,
                    notify: true,
                },
            ],
        },
    ]);
    
    let mut rng = bleps::no_rng::NoRng;
    let mut attr_server = AttributeServer::new(ble, &mut gatt_attributes, &mut rng);
    
    println!("BLE: Waiting for connection...");
    println!("BLE: Use nRF Connect or LightBlue to connect");
    
    loop {
        match attr_server.do_work().await {
            Ok(WorkResult::DidWork) => {}
            Ok(WorkResult::GotDisconnected) => {
                println!("BLE: Device disconnected");
                break;
            }
            Err(e) => {
                println!("BLE: Error: {:?}", e);
                break;
            }
        }
    }
}

#[embassy_executor::task]
pub async fn ble_task(connector: BleConnector<'static>) {
    println!("BLE: Starting task...");
    
    let get_millis = || esp_hal::time::Instant::now().duration_since_epoch().as_millis() as u64;
    let mut ble = Ble::new(connector, get_millis);
    
    loop {
        println!("BLE: Initializing...");
        
        ble.init().await.expect("BLE init failed");
        println!("BLE: Initialized successfully");
        
        ble.cmd_set_le_advertising_parameters()
            .await.expect("Failed to set advertising parameters");
        println!("BLE: Advertising parameters set");
        
        let adv_data = create_advertising_data(&[
            AdStructure::Flags(LE_GENERAL_DISCOVERABLE | BR_EDR_NOT_SUPPORTED),
            AdStructure::CompleteLocalName(DEVICE_NAME),
        ]).expect("Failed to create advertising data");
        
        ble.cmd_set_le_advertising_data(adv_data)
            .await.expect("Failed to set advertising data");
        println!("BLE: Advertising data set");
        
        ble.cmd_set_le_advertise_enable(true)
            .await.expect("Failed to start advertising");
        println!("BLE: Advertising started as '{}'", DEVICE_NAME);
        
        run_ble_connection(&mut ble).await;
        
        println!("BLE: Connection lost, restarting advertising...");
    }
}
