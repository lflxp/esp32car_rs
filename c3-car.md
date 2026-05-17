我来帮你将项目改造为 ESP32-C3 版本，只保留 TB6612 和 SSD1306 LCD 功能。

<br />

ESP32-C3 版本改造完成！编译成功 ✅

## 完成的改造

### 1. 修改的文件

| 文件                                                                                                           | 修改内容                             |
| ------------------------------------------------------------------------------------------------------------ | -------------------------------- |
| [Cargo.toml](file:///Users/lixueping/gopath/src/gitee.com/lflxp/embedhal-study/Cargo.toml)                   | 目标芯片 `esp32s3` → `esp32c3`，精简依赖  |
| [main.rs](file:///Users/lixueping/gopath/src/gitee.com/lflxp/embedhal-study/src/bin/main.rs)                 | 只保留 TB6612 + SSD1306 功能          |
| [lib.rs](file:///Users/lixueping/gopath/src/gitee.com/lflxp/embedhal-study/src/lib.rs)                       | 只保留 display\_manager + tb6612 模块 |
| [tb6612.rs](file:///Users/lixueping/gopath/src/gitee.com/lflxp/embedhal-study/src/tb6612.rs)                 | 简化，移除外部依赖                        |
| [rust-toolchain.toml](file:///Users/lixueping/gopath/src/gitee.com/lflxp/embedhal-study/rust-toolchain.toml) | 使用 stable 工具链 + RISC-V 目标        |
| [.cargo/config.toml](file:///Users/lixueping/gopath/src/gitee.com/lflxp/embedhal-study/.cargo/config.toml)   | RISC-V 编译配置                      |
| [build.rs](file:///Users/lixueping/gopath/src/gitee.com/lflxp/embedhal-study/build.rs)                       | 简化链接脚本配置                         |

### 2. 删除的文件

- `wifi.rs`, `haldemo.rs`, `mqtt.rs`, `ble.rs`, `esp_now.rs`

### 3. GPIO 分配 (ESP32-C3)

| GPIO  | 功能                |
| ----- | ----------------- |
| GPIO0 | TB6612 AIN1       |
| GPIO1 | TB6612 AIN2       |
| GPIO2 | TB6612 PWMA       |
| GPIO3 | TB6612 BIN1       |
| GPIO4 | TB6612 BIN2       |
| GPIO5 | TB6612 PWMB       |
| GPIO6 | TB6612 STBY       |
| GPIO8 | I2C SDA (SSD1306) |
| GPIO9 | I2C SCL (SSD1306) |

### 4. 功能演示

程序启动后会循环演示电机控制：

- 前进 2秒 → 停止 1秒
- 后退 2秒 → 停止 1秒
- 左转 1.5秒 → 右转 1.5秒
- 停止 2秒

OLED 显示当前电机状态。

### 5. 烧录命令

```bash
cargo espflash flash --release --monitor
```

