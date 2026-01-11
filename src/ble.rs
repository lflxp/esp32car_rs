#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]
#![deny(clippy::large_stack_frames)]

use core::str;
use embassy_executor::Spawner;
use embassy_futures::join::join;
use embassy_sync::{blocking_mutex::raw::NoopRawMutex, mutex::Mutex};
use embassy_time::{Duration, Timer};
use esp_hal::{
    clock::CpuClock,
    interrupt::{self, InterruptHandler},
    peripherals::Interrupt,
    timer::timg::TimerGroup,
};
use esp_radio::ble::controller::BleConnector;
use rtt_target::rprintln;

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    rprintln!("Panic: {:?}", info);
    loop {}
}

extern crate alloc;

// This creates a default app-descriptor required by the esp-idf bootloader.
// For more information see: <https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/system/app_image_format.html#application-description>
esp_bootloader_esp_idf::esp_app_desc!();

// 共享数据
static COUNTER: Mutex<NoopRawMutex, u32> = Mutex::new(0);
static CONNECTION_STATUS: Mutex<NoopRawMutex, bool> = Mutex::new(false);

#[allow(
    clippy::large_stack_frames,
    reason = "it's not unusual to allocate larger buffers etc. in main"
)]
#[esp_rtos::main]
async fn main(spawner: Spawner) -> ! {
    // generator version: 1.1.0

    rtt_target::rtt_init_print!();

    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

    esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: 73744);
    // COEX needs more RAM - so we've added some more
    esp_alloc::heap_allocator!(size: 64 * 1024);

    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0);

    rprintln!("Embassy initialized!");

    // 初始化BLE
    let radio_init = esp_radio::init().expect("Failed to initialize Wi-Fi/BLE controller");
    let (mut _wifi_controller, _interfaces) =
        esp_radio::wifi::new(&radio_init, peripherals.WIFI, Default::default())
            .expect("Failed to initialize Wi-Fi controller");
    let connector = BleConnector::new(&radio_init, peripherals.BT, Default::default());

    // 设置中断处理
    unsafe {
        interrupt::bind_interrupt(Interrupt::BT, InterruptHandler::new(|_| {
            // BLE中断处理
        }));
        interrupt::enable(Interrupt::BT);
    }

    // 启动蓝牙任务
    spawner.must_spawn(ble_server_task(connector));
    spawner.must_spawn(counter_task());
    spawner.must_spawn(advertisement_task());

    loop {
        Timer::after(Duration::from_secs(5)).await;
        rprintln!("Main loop running...");
    }
}

#[embassy_executor::task]
async fn ble_server_task(connector: BleConnector) {
    rprintln!("Starting BLE server...");

    // 创建GATT服务
    let mut gatt_service = esp_radio::ble::gatt::GattService::new(
        esp_radio::ble::Uuid::from_u16(0x1800), // Generic Access Service
    );

    // 添加设备名称特征
    let device_name = "ESP32-BLE-Device";
    let mut device_name_char = esp_radio::ble::gatt::GattCharacteristic::new(
        esp_radio::ble::Uuid::from_u16(0x2A00), // Device Name
        esp_radio::ble::gatt::CharacteristicProperties::READ,
        device_name.as_bytes(),
    );
    gatt_service.add_characteristic(&mut device_name_char);

    // 添加自定义服务
    let mut custom_service = esp_radio::ble::gatt::GattService::new(
        esp_radio::ble::Uuid::from_u128(0x12345678_1234_1234_1234_123456789ABC),
    );

    // 添加可读写的特征
    let mut data_char = esp_radio::ble::gatt::GattCharacteristic::new(
        esp_radio::ble::Uuid::from_u128(0xABCD1234_5678_9ABC_DEF0_123456789ABC),
        esp_radio::ble::gatt::CharacteristicProperties::READ | 
        esp_radio::ble::gatt::CharacteristicProperties::WRITE,
        &[0; 20], // 初始数据
    );

    // 设置特征值回调
    data_char.on_write(|data| {
        rprintln!("Received data: {:?}", data);
        // 处理写入的数据
        Ok(())
    });

    custom_service.add_characteristic(&mut data_char);

    // 添加通知特征
    let mut notify_char = esp_radio::ble::gatt::GattCharacteristic::new(
        esp_radio::ble::Uuid::from_u128(0xABCD5678_1234_9ABC_DEF0_123456789ABC),
        esp_radio::ble::gatt::CharacteristicProperties::READ | 
        esp_radio::ble::gatt::CharacteristicProperties::NOTIFY,
        &[0; 10],
    );
    custom_service.add_characteristic(&mut notify_char);

    // 注册服务
    let gatt_server = esp_radio::ble::gatt::GattServer::new(&connector);
    gatt_server.add_service(gatt_service).await;
    gatt_server.add_service(custom_service).await;

    // 启动GATT服务器
    gatt_server.start().await;

    rprintln!("BLE server started successfully!");

    // 处理连接事件
    let mut connection_manager = esp_radio::ble::connection::ConnectionManager::new(&connector);
    
    loop {
        match connection_manager.accept().await {
            Ok(connection) => {
                rprintln!("Device connected!");
                *CONNECTION_STATUS.lock().await = true;
                
                // 处理连接
                spawn_connection_handler(connection, notify_char.clone()).await;
            }
            Err(e) => {
                rprintln!("Connection error: {:?}", e);
                Timer::after(Duration::from_millis(100)).await;
            }
        }
    }
}

#[embassy_executor::task]
async fn spawn_connection_handler(
    connection: esp_radio::ble::connection::Connection,
    notify_char: esp_radio::ble::gatt::GattCharacteristic,
) {
    rprintln!("Handling new connection");
    
    // 这里可以处理具体的连接逻辑
    // 例如：发送欢迎消息、处理数据交换等
    
    loop {
        // 检查连接状态
        if !connection.is_connected() {
            rprintln!("Device disconnected!");
            *CONNECTION_STATUS.lock().await = false;
            break;
        }
        
        // 定期发送通知
        let counter = *COUNTER.lock().await;
        let data = counter.to_le_bytes();
        
        if let Err(e) = notify_char.notify(&data).await {
            rprintln!("Failed to send notification: {:?}", e);
        }
        
        Timer::after(Duration::from_secs(1)).await;
    }
}

#[embassy_executor::task]
async fn advertisement_task() {
    rprintln!("Starting advertisement...");

    // 创建广告数据
    let mut adv_data = esp_radio::ble::advertisement::AdvertisementData::new();
    
    // 设置设备名称
    adv_data.set_complete_name("ESP32-BLE");
    
    // 设置服务UUID
    adv_data.add_service_uuid(esp_radio::ble::Uuid::from_u128(
        0x12345678_1234_1234_1234_123456789ABC,
    ));
    
    // 设置制造商特定数据
    let manufacturer_data = [0xE5, 0x02, 0x01, 0x02, 0x03]; // 示例数据
    adv_data.set_manufacturer_data(0x02E5, &manufacturer_data);

    // 创建扫描响应数据
    let mut scan_rsp = esp_radio::ble::advertisement::ScanResponseData::new();
    scan_rsp.add_service_uuid(esp_radio::ble::Uuid::from_u16(0x1800));
    scan_rsp.set_tx_power(3); // +3 dBm

    // 配置广告参数
    let adv_params = esp_radio::ble::advertisement::AdvertisementParameters {
        interval_min: Duration::from_millis(100),
        interval_max: Duration::from_millis(250),
        advertisement_type: esp_radio::ble::advertisement::AdvertisementType::ConnectableUndirected,
        own_address_type: esp_radio::ble::advertisement::OwnAddressType::Random,
        peer_address: None,
        channel_map: esp_radio::ble::advertisement::ChannelMap::ALL_CHANNELS,
        filter_policy: esp_radio::ble::advertisement::FilterPolicy::Any,
    };

    // 创建广告器
    let advertiser = esp_radio::ble::advertisement::Advertiser::new();

    loop {
        match advertiser.start(&adv_data, Some(&scan_rsp), &adv_params).await {
            Ok(_) => {
                rprintln!("Advertisement started successfully");
                
                // 广告30秒
                Timer::after(Duration::from_secs(30)).await;
                
                // 停止广告
                advertiser.stop().await;
                rprintln!("Advertisement stopped, restarting in 5 seconds...");
                Timer::after(Duration::from_secs(5)).await;
            }
            Err(e) => {
                rprintln!("Failed to start advertisement: {:?}", e);
                Timer::after(Duration::from_secs(1)).await;
            }
        }
    }
}

#[embassy_executor::task]
async fn counter_task() {
    loop {
        Timer::after(Duration::from_secs(1)).await;
        
        let mut counter = COUNTER.lock().await;
        *counter = counter.wrapping_add(1);
        
        rprintln!("Counter: {}", *counter);
    }
}

// 可选的扫描功能（作为客户端）
#[embassy_executor::task]
async fn ble_scan_task(connector: BleConnector) {
    rprintln!("Starting BLE scan...");
    
    let scanner = esp_radio::ble::scan::Scanner::new(&connector);
    
    // 配置扫描参数
    let scan_params = esp_radio::ble::scan::ScanParameters {
        scan_type: esp_radio::ble::scan::ScanType::Active,
        interval: Duration::from_millis(100),
        window: Duration::from_millis(50),
        own_address_type: esp_radio::ble::advertisement::OwnAddressType::Random,
        filter_policy: esp_radio::ble::scan::FilterPolicy::Any,
    };
    
    loop {
        match scanner.start(&scan_params).await {
            Ok(mut scan_results) => {
                rprintln!("Scan started, waiting for devices...");
                
                // 扫描10秒
                let timeout = Timer::after(Duration::from_secs(10));
                
                let _ = join(timeout, async {
                    while let Some(device) = scan_results.next().await {
                        rprintln!("Found device: {:?}", device.addr);
                        rprintln!("  RSSI: {}", device.rssi);
                        if let Some(name) = device.name {
                            rprintln!("  Name: {}", name);
                        }
                    }
                }).await;
                
                scanner.stop().await;
                rprintln!("Scan stopped, restarting in 5 seconds...");
                Timer::after(Duration::from_secs(5)).await;
            }
            Err(e) => {
                rprintln!("Failed to start scan: {:?}", e);
                Timer::after(Duration::from_secs(1)).await;
            }
        }
    }
}