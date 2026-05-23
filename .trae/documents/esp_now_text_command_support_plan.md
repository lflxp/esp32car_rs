# ESP-NOW文本命令支持计划

## 目标
在被控端ESP-NOW接收处理中新增对文本格式命令的支持，兼容主控端新增的加速、减速、重置速度、微操模式和连续模式命令。

## 当前ESP-NOW支持的命令格式

### 已有格式
1. **4字节格式**：EspNowMessage (msg_type, device, action, reserved)
2. **2字节格式**：MotorCmd (cmd, speed)
3. **1字节格式**：直接发送action

### 已有命令
- 前进：cmd=0x01
- 后退：cmd=0x02
- 左转：cmd=0x03
- 右转：cmd=0x04
- 停止：cmd=0x05

## 主控端新增命令格式

| 命令 | WS接收 | ESP-NOW发送 | 说明 |
|------|--------|------------|------|
| 前进 | F | [1, speed] | 二进制格式，speed跟踪当前速度 |
| 后退 | B | [2, speed] | 二进制格式 |
| 左转 | L | [3, speed] | 二进制格式 |
| 右转 | R | [4, speed] | 二进制格式 |
| 停止 | S | [5, 0] | 二进制格式 |
| 加速 | su / + | "su" (text) | 速度+20，上限255 |
| 减速 | sd / - | "sd" (text) | 速度-20，下限20 |
| 重置速度 | sr | "sr" (text) | 重置为100 |
| 微操模式 | mm | "mm" (text) | 显示 M:M |
| 连续模式 | mc | "mc" (text) | 显示 M:C |

## 实现步骤

### 1. 分析当前代码
- 查看 `src/esp_now.rs` 中的 `process_esp_now_message` 函数
- 确认当前支持的命令格式和解析逻辑

### 2. 添加文本格式解析
在 `process_esp_now_message` 函数中添加文本格式判断和解析：
- 判断数据是否为文本格式（ASCII字符）
- 解析文本命令："su", "sd", "sr", "mm", "mc"
- 调用相应的速度控制和模式切换功能

### 3. 保持兼容性
- 保持原有的二进制格式支持
- 保持BLE功能不变
- 确保新旧命令格式都能正常工作

### 4. 具体修改内容

#### 修改 `src/esp_now.rs` 文件

**修改 `process_esp_now_message` 函数：**

```rust
pub fn process_esp_now_message(data: &[u8]) {
    unsafe {
        LAST_ESP_NOW_TIME = Some(Instant::now());
        ESP_NOW_MSG_COUNT += 1;
    }
    
    // 优先尝试解析为文本格式
    if is_text_format(data) {
        process_text_command(data);
        return;
    }
    
    // 原有的二进制格式处理
    if data.len() >= 4 {
        if let Some(msg) = EspNowMessage::from_bytes(data) {
            match msg.msg_type {
                MSG_TYPE_MOTOR_CONTROL => {
                    if msg.device == DEVICE_MOTOR {
                        crate::drv8833::set_motor_action(msg.action);
                        update_espnow_display(&alloc::format!("ESP-NOW: #{:04}", unsafe { ESP_NOW_MSG_COUNT }));
                    }
                }
                _ => {}
            }
        }
    } else if data.len() >= 2 {
        if let Some(motor_cmd) = MotorCmd::from_bytes(data) {
            let action = motor_cmd.to_action();
            
            let action_name = match motor_cmd.cmd {
                MOTOR_CMD_FORWARD => "Fwd",
                MOTOR_CMD_BACKWARD => "Bwd",
                MOTOR_CMD_TURN_LEFT => "Left",
                MOTOR_CMD_TURN_RIGHT => "Right",
                MOTOR_CMD_STOP => "Stop",
                _ => "???",
            };
            
            crate::drv8833::set_motor_action(action);
            let speed = crate::speed_control::get_speed();
            update_espnow_display(&alloc::format!("ESP-NOW: {} S{}", action_name, speed));
        }
    } else if data.len() >= 1 {
        crate::drv8833::set_motor_action(data[0]);
        update_espnow_display(&alloc::format!("ESP-NOW: #{:04}", unsafe { ESP_NOW_MSG_COUNT }));
    }
}

fn is_text_format(data: &[u8]) -> bool {
    if data.is_empty() {
        return false;
    }
    
    // 检查是否所有字节都是ASCII可打印字符
    data.iter().all(|&b| b >= 0x20 && b <= 0x7E)
}

fn process_text_command(data: &[u8]) {
    let text = core::str::from_utf8(data).unwrap_or("");
    println!("ESP-NOW text command: '{}'", text);
    
    match text {
        "su" | "+" => {
            let new_speed = crate::speed_control::speed_up();
            println!("Speed up: {}", new_speed);
            update_espnow_display(&alloc::format!("ESP-NOW: Spd+={}", new_speed));
        }
        "sd" | "-" => {
            let new_speed = crate::speed_control::speed_down();
            println!("Speed down: {}", new_speed);
            update_espnow_display(&alloc::format!("ESP-NOW: Spd-={}", new_speed));
        }
        "sr" => {
            let new_speed = crate::speed_control::speed_reset();
            println!("Speed reset: {}", new_speed);
            update_espnow_display(&alloc::format!("ESP-NOW: Spd={}", new_speed));
        }
        "mm" => {
            crate::speed_control::set_mode(crate::speed_control::MODE_MICRO);
            println!("Mode: Micro");
            update_espnow_display("ESP-NOW: Mode=M");
        }
        "mc" => {
            crate::speed_control::set_mode(crate::speed_control::MODE_CONTINUOUS);
            println!("Mode: Continuous");
            update_espnow_display("ESP-NOW: Mode=C");
        }
        _ => {
            println!("ESP-NOW: Unknown text command '{}'", text);
        }
    }
}
```

### 5. 测试验证
- 编译验证修改
- 测试文本格式命令："su", "sd", "sr", "mm", "mc"
- 测试二进制格式命令：[1, speed], [2, speed], [3, speed], [4, speed], [5, 0]
- 验证BLE功能不受影响

## 注意事项
1. 文本格式判断优先级高于二进制格式
2. 保持BLE的功能和格式不变
3. 确保速度和模式变化时LCD显示正确更新
4. 添加详细的日志输出便于调试
