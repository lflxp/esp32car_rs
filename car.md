我来帮你新增 TB6612 电机驱动模块用于 ESP-NOW 远程小车控制。

已完成 TB6612 电机驱动模块的 ESP-NOW 远程小车控制功能！

## 完成的功能

### TB6612 电机驱动模块

| GPIO   | 功能   | 说明          |
| ------ | ---- | ----------- |
| GPIO5  | AIN1 | 电机A方向控制1    |
| GPIO6  | AIN2 | 电机A方向控制2    |
| GPIO7  | PWMA | 电机A PWM速度控制 |
| GPIO8  | BIN1 | 电机B方向控制1    |
| GPIO10 | BIN2 | 电机B方向控制2    |
| GPIO11 | PWMB | 电机B PWM速度控制 |
| GPIO12 | STBY | 待机控制        |

### ESP-NOW 电机控制命令

| action | 功能   | 左电机  | 右电机  |
| ------ | ---- | ---- | ---- |
| 0x00   | 停止   | 0    | 0    |
| 0x01   | 前进   | 100  | 100  |
| 0x02   | 后退   | -100 | -100 |
| 0x03   | 左转   | -80  | 80   |
| 0x04   | 右转   | 80   | -80  |
| 0x05   | 慢速前进 | 50   | 50   |
| 0x06   | 慢速后退 | -50  | -50  |

### ESP-NOW 消息格式

```
msg_type: 0x05 (MSG_TYPE_MOTOR_CONTROL)
device: 0x00
action: 0x00-0x06 (控制命令)
reserved: 0x00
```

### 控制逻辑

| 方向 | IN1  | IN2  |
| -- | ---- | ---- |
| 正转 | LOW  | HIGH |
| 反转 | HIGH | LOW  |
| 停止 | LOW  | LOW  |
| 刹车 | HIGH | HIGH |

修改的文件：

- [tb6612.rs](file:///Users/lixueping/gopath/src/gitee.com/lflxp/embedhal-study/src/tb6612.rs) - 新增 TB6612 电机驱动模块
- [esp\_now.rs](file:///Users/lixueping/gopath/src/gitee.com/lflxp/embedhal-study/src/esp_now.rs) - 添加电机控制消息类型
- [main.rs](file:///Users/lixueping/gopath/src/gitee.com/lflxp/embedhal-study/src/bin/main.rs) - 启动电机控制任务

