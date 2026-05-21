# 电机控制优化计划 - 支持连续和微操

## 问题分析

### 当前问题

1. **固定 1 秒自动停止**：`DEFAULT_ACTION_DURATION_MS = 1000`，每次动作执行 1 秒后自动停止
2. **不支持连续控制**：按一下跑很远，无法实现"按住持续运行，松开停止"
3. **无法微操**：没有心跳机制，无法实现精细控制

### 当前代码流程

```
控制端发送指令 → ESP-NOW 接收 → 设置 MotorCommand → 电机运行 1 秒 → 自动停止
```

### 期望行为

```
控制端持续发送指令 → ESP-NOW 接收 → 电机持续运行
控制端停止发送 → 超时自动停止（200-300ms）
```

## 优化方案

### 方案：心跳超时模式

**核心思想**：

* 移除固定 1 秒执行时间

* 添加"心跳超时"机制（如 300ms）

* 持续收到指令 → 持续运行

* 超时未收到指令 → 自动停止

**优点**：

* 支持连续控制：按住按钮持续发送指令，小车持续运行

* 支持微操：松开按钮停止发送，小车快速停止

* 安全：超时自动停止，防止失控

## 实现步骤

### 步骤 1：修改 drv8833.rs

1. **移除固定执行时间**

   * 删除 `DEFAULT_ACTION_DURATION_MS` 常量

   * 删除 `action_end_time` 变量

2. **添加心跳超时机制**

   ```rust
   const COMMAND_TIMEOUT_MS: u64 = 300;  // 300ms 超时

   let mut last_command_time: Option<Instant> = None;
   let mut current_direction: (MotorDirection, MotorDirection) = (MotorDirection::Coast, MotorDirection::Coast);
   ```

3. **修改控制逻辑**

   * 收到指令 → 更新 `last_command_time` 和电机方向

   * 循环检查 → 超时则停止电机

### 步骤 2：优化循环周期

* 当前：50ms

* 优化：20ms（更快的响应速度）

### 步骤 3：添加调试日志

* 添加超时停止日志

* 添加心跳续期日志

## 代码修改预览

### drv8833.rs 核心修改

```rust
const COMMAND_TIMEOUT_MS: u64 = 300;  // 心跳超时时间

#[embassy_executor::task]
pub async fn drv8833_motor_control_task(...) {
    // ... 初始化代码 ...
    
    let mut last_command_time: Option<Instant> = None;
    
    loop {
        // 处理新指令
        if let Some(cmd) = ESP_NOW_MOTOR_COMMAND.try_take() {
            if cmd.is_stop() {
                stop_motors(&mut ain1, &mut ain2, &mut bin1, &mut bin2);
                last_command_time = None;
                println!("Motor: Stopped");
            } else {
                // 设置电机方向
                set_motor_direction(&mut ain1, &mut ain2, left_direction);
                set_motor_direction(&mut bin1, &mut bin2, right_direction);
                
                // 更新心跳时间
                last_command_time = Some(Instant::now());
                println!("Motor: Running (heartbeat updated)");
            }
        }
        
        // 检查超时
        if let Some(last_time) = last_command_time {
            if Instant::now().duration_since(last_time) > Duration::from_millis(COMMAND_TIMEOUT_MS) {
                stop_motors(&mut ain1, &mut ain2, &mut bin1, &mut bin2);
                last_command_time = None;
                println!("Motor: Timeout stopped (no command for {}ms)", COMMAND_TIMEOUT_MS);
            }
        }
        
        Timer::after(Duration::from_millis(20)).await;  // 20ms 循环周期
    }
}
```

## 控制端要求

### ESP32-CAM 端需要修改

**发送频率**：建议 50-100ms 发送一次指令

* 按住按钮：持续发送

* 松开按钮：停止发送

**示例代码**：

```c
// 按住按钮时，每 50ms 发送一次
while (button_pressed) {
    motor_cmd_t cmd = {MOTOR_CMD_FORWARD, 100};
    esp_now_send(peer_mac, (uint8_t*)&cmd, sizeof(cmd));
    vTaskDelay(pdMS_TO_TICKS(50));
}

// 松开按钮后，发送停止指令
motor_cmd_t cmd = {MOTOR_CMD_STOP, 0};
esp_now_send(peer_mac, (uint8_t*)&cmd, sizeof(cmd));
```

## 预期效果

| 场景     | 行为          |
| ------ | ----------- |
| 按住前进按钮 | 小车持续前进      |
| 松开前进按钮 | 300ms 后自动停止 |
| 快速点击   | 短暂移动后停止     |
| 持续按住   | 持续运行，可实现微操  |

## 文件修改清单

| 文件                          | 修改内容              |
| --------------------------- | ----------------- |
| `src/drv8833.rs`            | 移除固定执行时间，添加心跳超时机制 |
| `docs/BLE_CONTROL_GUIDE.md` | 更新文档说明新的控制方式      |

## 测试验证

1. 烧录固件
2. 使用控制端持续发送指令
3. 验证：

   * 持续发送 → 持续运行

   * 停止发送 → 300ms 后自动停止

   * 快速点击 → 短暂移动

