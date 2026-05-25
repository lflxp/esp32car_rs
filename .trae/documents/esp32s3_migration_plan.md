# ESP32-S3 UNO板迁移计划

## 目标
将项目从ESP32-C3架构迁移到ESP32-S3 UNO板，保持所有功能不变。

## ESP32-C3 vs ESP32-S3 主要差异

### 1. CPU架构
- **ESP32-C3**: RISC-V 32位单核
- **ESP32-S3**: Xtensa LX7 32位双核

### 2. 编译目标
- **ESP32-C3**: `riscv32imc-unknown-none-elf`
- **ESP32-S3**: `xtensa-esp32s3-none-elf`

### 3. 内存
- **ESP32-C3**: 400KB SRAM
- **ESP32-S3**: 512KB SRAM (更大)

### 4. GPIO差异
- **ESP32-C3**: 22个GPIO
- **ESP32-S3**: 45个GPIO (更多引脚)

### 5. 外设差异
- **ESP32-S3**有更多的高级外设（USB OTG、LCD接口等）
- **ESP32-S3**支持双核处理

## 迁移步骤

### 第一步：修改Cargo.toml配置

需要修改所有依赖的target feature从`esp32c3`改为`esp32s3`：

```toml
[package]
edition      = "2024"
name         = "rustdemo1"
rust-version = "1.88"
version      = "0.1.0"

[[bin]]
name = "rustdemo1"
path = "./src/bin/main.rs"

[dependencies]
# 修改所有 esp32c3 为 esp32s3
esp-hal = { version = "1.0.0", features = ["defmt", "esp32s3", "unstable"] }

esp-rtos = { version = "0.2.0", features = [
  "embassy",
  "esp-alloc",
  "esp-radio",
  "esp32s3",  # 修改这里
] }

esp-bootloader-esp-idf = { version = "0.4.0", features = ["defmt", "esp32s3"] }  # 修改这里

embedded-io = "0.6.1"
embedded-io-async = "0.6.1"
esp-alloc = { version = "0.9.0", features = ["defmt"] }
esp-backtrace = { version = "0.18.1", features = [
  "esp32s3",  # 修改这里
  "panic-handler",
  "println",
] }
esp-println = { version = "0.16.1", features = ["defmt-espflash", "esp32s3"] }  # 修改这里

embassy-executor = { version = "0.9.1", features = ["defmt"] }
embassy-time = { version = "0.5.0", features = ["defmt"] }
esp-radio = { version = "0.17.0", default-features = false, features = [
  "esp-alloc",
  "esp-now",
  "ble",
  "esp32s3",  # 修改这里
  "unstable",
  "wifi",
] }

bleps = { git = "https://github.com/bjoernQ/bleps", package = "bleps", branch = "main", features = [
    "macros",
    "async",
] }

critical-section = "1.2.0"
static_cell      = "2.1.1"

ssd1306 = "0.10.0"
display-interface = "0.5"
embedded-graphics = "0.8.1"
embedded-hal = "1.0"

embassy-sync = "0.7.2"

[profile.dev]
opt-level = "s"

[profile.release]
codegen-units    = 1
debug            = 2
debug-assertions = false
incremental      = false
lto              = 'fat'
opt-level        = 's'
overflow-checks  = false

[features]
espnow = []
ble = []
```

### 第二步：修改.cargo/config.toml

修改编译目标和runner：

```toml
[target.xtensa-esp32s3-none-elf]
runner = "espflash flash --monitor"

[env]
ESP_LOG = "info"

[build]
target = "xtensa-esp32s3-none-elf"

[target.'cfg(target_arch = "xtensa")']
rustflags = ["-C", "link-arg=-Tlinkall.x"]
```

### 第三步：修改rust-toolchain.toml

修改工具链目标：

```toml
[toolchain]
channel = "esp"  # ESP32-S3需要使用esp工具链
targets = ["xtensa-esp32s3-none-elf"]
```

### 第四步：检查GPIO引脚映射

ESP32-S3 UNO板的引脚可能不同，需要检查并修改：

#### 当前ESP32-C3引脚配置：
- **I2C**: GPIO10(SDA), GPIO7(SCL)
- **DRV8833电机驱动**: GPIO0-4
- **蜂鸣器**: GPIO5

#### ESP32-S3 UNO板建议引脚配置：
需要根据ESP32-S3 UNO板的实际引脚定义进行调整：
- **I2C**: 需要确认SDA/SCL引脚
- **DRV8833电机驱动**: 需要确认可用GPIO
- **蜂鸣器**: 需要确认可用GPIO

### 第五步：修改main.rs中的初始化代码

修改初始化日志和引脚配置：

```rust
println!("ESP32-S3 UNO initialized!");

// I2C引脚需要根据ESP32-S3 UNO板重新配置
let i2c: I2c<'_, esp_hal::Async> = I2c::new(peripherals.I2C0, Config::default())
    .expect("Failed to initialize I2C")
    .with_sda(peripherals.GPIOXX)  // 需要确认引脚
    .with_scl(peripherals.GPIOXX)  // 需要确认引脚
    .into_async();
```

### 第六步：安装ESP32-S3工具链

需要安装Xtensa架构的Rust工具链：

```bash
# 安装espup工具
cargo install espup

# 安装ESP32-S3工具链
espup install esp32s3

# 或者安装所有ESP工具链
espup install esp32 esp32s2 esp32s3
```

### 第七步：更新内存配置

ESP32-S3有更大的SRAM，可以增加堆大小：

```rust
// ESP32-S3有512KB SRAM，可以分配更大的堆
esp_alloc::heap_allocator!(size: 120 * 1024);  // 从80KB增加到120KB
```

### 第八步：编译验证

```bash
# 清理之前的编译产物
cargo clean

# 编译项目
cargo build --release
```

### 第九步：烧录测试

```bash
# 烧录固件
cargo run --release

# 或使用espflash
espflash flash --monitor target/xtensa-esp32s3-none-elf/release/rustdemo1
```

## 需要特别注意的问题

### 1. Strapping Pins
ESP32-S3的Strapping Pins与ESP32-C3不同，需要避免使用：
- GPIO0, GPIO45, GPIO46, GPIO3等

### 2. USB串口
ESP32-S3 UNO板可能有内置USB-Serial，需要确认串口配置。

### 3. 双核处理
ESP32-S3支持双核，但当前代码是单核设计，可以后续优化。

### 4. 电源管理
ESP32-S3的功耗特性可能不同，需要测试。

## 测试计划

### 1. 基础功能测试
- [ ] 编译成功
- [ ] 烧录成功
- [ ] 串口输出正常
- [ ] LCD显示正常

### 2. 外设功能测试
- [ ] I2C通信正常
- [ ] SSD1306 OLED显示正常
- [ ] DRV8833电机驱动正常
- [ ] PWM速度控制正常

### 3. 无线功能测试
- [ ] ESP-NOW通信正常
- [ ] BLE蓝牙通信正常

### 4. 综合功能测试
- [ ] 速度控制功能正常
- [ ] 模式切换功能正常
- [ ] LCD实时显示正常

## 风险评估

### 高风险项
1. **工具链兼容性**：Xtensa工具链可能不稳定
2. **外设驱动兼容性**：某些外设可能有差异
3. **GPIO引脚冲突**：可能需要重新规划引脚

### 中风险项
1. **内存配置**：需要调整堆大小
2. **功耗管理**：可能需要优化功耗
3. **性能差异**：双核优势需要后续利用

### 低风险项
1. **代码逻辑**：大部分代码无需修改
2. **功能实现**：功能保持不变
3. **通信协议**：ESP-NOW和BLE协议兼容

## 预计工作量

- **配置文件修改**: 30分钟
- **工具链安装**: 15分钟
- **引脚重新规划**: 1小时
- **编译调试**: 1-2小时
- **功能测试**: 2-3小时
- **问题修复**: 1-2小时

**总计**: 6-9小时

## 回滚方案

如果迁移失败，可以：
1. 恢复所有配置文件到ESP32-C3版本
2. 使用git回退到迁移前的commit
3. 继续使用ESP32-C3开发板

## 后续优化建议

迁移成功后，可以考虑：
1. 利用ESP32-S3的双核优势，优化任务调度
2. 增加更多外设功能（如USB、LCD接口等）
3. 优化功耗管理
4. 增加OTA升级功能
