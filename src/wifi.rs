use esp_hal::{
    rng::Rng,
    time::{self,Duration as HalDuration}
};
use esp_println::{println};
// use esp_radio::ble::controller::BleConnector;
// use blocking_network_stack::Stack;
use esp_radio::wifi::{ClientConfig, ModeConfig, ScanConfig};

use crate::display_manager;

use esp_radio::ble::controller::BleConnector;
use {esp_backtrace as _, esp_println as _};
use smoltcp::{
    iface::{SocketSet, SocketStorage},
    wire::{DhcpOption, IpAddress},
};
use blocking_network_stack::Stack;
use core::net::Ipv4Addr;
use embedded_io::{Write, Read};
use trouble_host::prelude::*;
extern crate alloc;
use alloc::format;
use crate::ble::ble_bas_peripheral_run;

#[embassy_executor::task]
pub async fn wifi_and_ble_connect(ssid: &'static str, password: &'static str, wifi_peripheral: esp_hal::peripherals::WIFI<'static>, bt_peripheral: esp_hal::peripherals::BT<'static>) {
    let radio_init = esp_radio::init().expect("Failed to initialize Wi-Fi/BLE controller");
    let (mut _wifi_controller, _interfaces) =
        esp_radio::wifi::new(&radio_init, wifi_peripheral, Default::default())
            .expect("Failed to initialize Wi-Fi controller");
    let mut device = _interfaces.sta;
    let iface = create_interface(&mut device);
    // 蓝牙连接
    let _connector = match BleConnector::new(&radio_init, bt_peripheral, Default::default()) {
        Ok(connector) => connector,
        Err(e) => {
            println!("Failed to initialize BLE connector: {:?}", e);
            return;
        }
    };
    let controller: ExternalController<_, 1> = ExternalController::new(_connector);

    
    println!("Starting Wi-Fi");
    // ANCHOR_END: wifi_config
    let mut socket_set_entries: [SocketStorage; 3] = Default::default();
    let mut socket_set = SocketSet::new(&mut socket_set_entries[..]);
    let mut dhcp_socket = smoltcp::socket::dhcpv4::Socket::new();
    // we can set a hostname here (or add other DHCP options)
    dhcp_socket.set_outgoing_options(&[DhcpOption {
        kind: 12,
        data: b"esp-radio",
    }]);
    socket_set.add(dhcp_socket);

    // Wait for getting an ip address
    let rng = Rng::new();
    let now = || time::Instant::now().duration_since_epoch().as_millis();
    let stack = Stack::new(iface, device, socket_set, now, rng.random());

    _wifi_controller
        .set_power_saving(esp_radio::wifi::PowerSaveMode::None)
        .unwrap();

    // ANCHOR: client_config_start
    let client_config = ModeConfig::Client(
        ClientConfig::default()
            .with_ssid(ssid.into())
            .with_password(password.into()),
    );
    let res = _wifi_controller.set_config(&client_config);
    println!("wifi_set_configuration returned {:?}", res);
    // ANCHOR_END: client_config_end

    // ANCHOR: wifi_connect
    _wifi_controller.start().unwrap();
    println!("Is wifi started: {:?}", _wifi_controller.is_started());

    println!("Start Wifi Scan");
    let scan_config = ScanConfig::default().with_max(10);
    let res = _wifi_controller.scan_with_config(scan_config).unwrap();
    for ap in res {
        println!("{:?}", ap);
    }

    println!("{:?}", _wifi_controller.capabilities());
    println!("wifi_connect {:?}", _wifi_controller.connect());

    // Wait to get connected
    println!("Wait to get connected");
    loop {
        match _wifi_controller.is_connected() {
            Ok(true) => break,
            Ok(false) => {}
            Err(err) => {
                println!("Connect Wifi Error {:?}", err);
                loop {}
            }
        }
    }
    println!("Wifi Connected Status: {:?}", _wifi_controller.is_connected());
    // ANCHOR_END: wifi_connect

    // ANCHOR: ip
    // wait for getting an ip address
    // println!("Wait to get an ip address");
    loop {
        stack.work();

        if stack.is_iface_up() {
            match stack.get_ip_info() {
                Err(e) => {
                    // println!("No IP info yet");
                    println!("Error getting IP info: {:?}", e);
                }
                Ok(ip_info) => {
                    println!("Got IP {:?}!", ip_info.ip);
                    display_manager::update_display_content(&format!("IP: {}", ip_info.ip), 3, 0);
                    break;
                }
            }
            println!("got ip {:?}", stack.get_ip_info());
            
            break;
        }
    }

    println!("Start busy loop on main");

    let mut rx_buffer = [0u8; 1536];
    let mut tx_buffer = [0u8; 1536];
    let mut socket = stack.get_socket(&mut rx_buffer, &mut tx_buffer);

    loop {
        println!("Making HTTP request");
        socket.work();

        socket
            .open(IpAddress::Ipv4(Ipv4Addr::new(142, 250, 185, 115)), 80)
            .unwrap();

        socket.write(b"GET / HTTP/1.0\r\nHost: www.mobile-j.de\r\n\r\n").unwrap();
        socket.flush().unwrap();

        // ANCHOR: reponse
        let deadline = time::Instant::now() + HalDuration::from_secs(20);
        let mut buffer = [0u8; 512];
        // while let Ok(len) = socket.read(&mut buffer) {
        //     let to_print = unsafe { core::str::from_utf8_unchecked(&buffer[..len]) };
        //     println!("{}", to_print);

        //     if time::Instant::now() > deadline {
        //         println!("Timeout");
        //         break;
        //     }
        // }
        match socket.read(&mut buffer) {
            Err(e) => {
                println!("Read error: {:?}", e);
                break;
            },
            Ok(0) => println!("Connection closed by remote"),
            Ok(n) => {
                let to_print = unsafe { core::str::from_utf8_unchecked(&buffer[..n]) };
                println!("{}", to_print);

                if time::Instant::now() > deadline {
                    println!("Timeout");
                    break;
                }
            }
        }

        println!();
        // ANCHOR_END: reponse

        // ANCHOR: socket_close
        socket.disconnect();

        let deadline = time::Instant::now() + HalDuration::from_secs(5);
        while time::Instant::now() < deadline {
            socket.work();
        }
        // ANCHOR_END: socket_close
        socket.close();
        break;
    }
    // ANCHOR_END: ip
    println!("Starting BLE");
    // 由于 ble_bas_peripheral_run 是异步函数，需要等待其完成
    match ble_bas_peripheral_run(controller).await {
        // 由于函数返回 ()，这里只会执行默认分支
        _ => println!("BLE connected"),
    }
}


// some smoltcp boilerplate
fn timestamp() -> smoltcp::time::Instant {
    smoltcp::time::Instant::from_micros(
        esp_hal::time::Instant::now()
            .duration_since_epoch()
            .as_micros() as i64,
    )
}

pub fn create_interface(device: &mut esp_radio::wifi::WifiDevice) -> smoltcp::iface::Interface {
    // users could create multiple instances but since they only have one WifiDevice
    // they probably can't do anything bad with that
    smoltcp::iface::Interface::new(
        smoltcp::iface::Config::new(smoltcp::wire::HardwareAddress::Ethernet(
            smoltcp::wire::EthernetAddress::from_bytes(&device.mac_address()),
        )),
        device,
        timestamp(),
    )
}