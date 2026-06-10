# embedhal-study — ESP32-C3 Rust Firmware

ESP32-C3 嵌入式 Rust 固件项目，使用 esp-hal + Embassy 异步运行时。

## Build

```bash
cargo build --release
```

## Flash & Monitor

```bash
cargo run
```

## Check

```bash
cargo check
```

## Lint

```bash
cargo clippy --all-targets
```

## Test

```bash
# 单元测试
cargo test

# 注意：集成测试需要硬件或 QEMU 环境
```

## Format

```bash
cargo fmt
```

## Target Architecture

- **CPU:** RISC-V (riscv32imc-unknown-none-elf)
- **SoC:** ESP32-C3
- **Toolchain:** stable + riscv32imc-unknown-none-elf target

## Key Dependencies

| Crate | Purpose |
|-------|---------|
| esp-hal | ESP32-C3 HAL (硬件抽象层) |
| embassy-executor | 异步运行时 |
| embassy-time | 异步定时器 |
| esp-radio | WiFi / BLE / ESP-NOW |
| esp-println | defmt 日志输出 |
| ssd1306 | OLED 显示屏驱动 |
| embedded-graphics | 图形绘制库 |
| bleps | BLE GATT 协议栈 |
| drv8833 / tb6612 | 电机驱动 |

## Project Structure

```
src/
├── bin/main.rs         # 主入口
├── lib.rs              # 库入口（模块声明）
├── ble.rs              # BLE 功能
├── buzzer.rs           # 蜂鸣器
├── display_manager.rs  # OLED 显示管理（线程安全）
├── drv8833.rs          # DRV8833 电机驱动
├── esp_now.rs          # ESP-NOW 通信
├── speed_control.rs    # 速度控制
└── tb6612.rs           # TB6612 电机驱动
```
