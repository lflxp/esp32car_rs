# 显示管理模块 - 快速参考

## 📍 文件位置

```
src/
├─ lib.rs                    # 模块声明
├─ display_manager.rs        # 显示管理模块 ⭐
└─ bin/main.rs              # 应用主程序
```

---

## 🚀 快速开始

### 1. 导入模块

```rust
use rustdemo1::display_manager;
```

### 2. 更新显示

```rust
// 三行显示
display_manager::update_display_content("Line1", "Line2", "Line3");

// 局部更新
display_manager::update_display_content("状态", "温度: 25°C", "");

// 清空显示
display_manager::update_display_content("", "", "");
```

### 3. 读取显示

```rust
let content = display_manager::get_display_content();
println!("第1行: {}", content.line1_str());
println!("第2行: {}", content.line2_str());
println!("第3行: {}", content.line3_str());
```

---

## 📚 API 参考

### `DisplayContent` 结构体

```rust
pub struct DisplayContent {
    pub line1: [u8; 32],      // 第1行字节数组
    pub line1_len: usize,     // 第1行长度
    pub line2: [u8; 32],      // 第2行字节数组
    pub line2_len: usize,     // 第2行长度
    pub line3: [u8; 32],      // 第3行字节数组
    pub line3_len: usize,     // 第3行长度
}
```

#### 方法

| 方法 | 返回值 | 说明 |
|------|--------|------|
| `line1_str()` | `&str` | 获取第1行为字符串 |
| `line2_str()` | `&str` | 获取第2行为字符串 |
| `line3_str()` | `&str` | 获取第3行为字符串 |

### `update_display_content()` 函数

```rust
pub fn update_display_content(line1: &str, line2: &str, line3: &str)
```

**参数**：
- `line1`: 第1行内容（最多32字节）
- `line2`: 第2行内容（最多32字节）  
- `line3`: 第3行内容（最多32字节）

**示例**：
```rust
display_manager::update_display_content("ESP32", "Status: OK", "Ready");
```

### `get_display_content()` 函数

```rust
pub fn get_display_content() -> DisplayContent
```

**返回值**：DisplayContent 副本

**示例**：
```rust
let content = display_manager::get_display_content();
let line1 = content.line1_str();
```

---

## 💻 实际应用示例

### 示例1：按钮按下更新显示

```rust
#[embassy_executor::task]
async fn button_handler(button: Input<'static>) {
    loop {
        if button.is_high().await {
            display_manager::update_display_content(
                "Button",
                "Pressed!",
                ""
            );
        }
        Timer::after(Duration::from_millis(100)).await;
    }
}
```

### 示例2：系统状态显示

```rust
#[embassy_executor::task]
async fn status_monitor() {
    let mut uptime = 0u32;
    
    loop {
        uptime += 1;
        
        display_manager::update_display_content(
            "ESP32-S3",
            &alloc::format!("Uptime: {}s", uptime),
            "OK"
        );
        
        Timer::after(Duration::from_secs(1)).await;
    }
}
```

### 示例3：多信息同时显示

```rust
#[embassy_executor::task]
async fn sensor_display() {
    loop {
        let voltage = read_adc();
        let temp = read_temperature();
        let status = if is_connected() { "Online" } else { "Offline" };
        
        display_manager::update_display_content(
            &alloc::format!("V: {:.2}V", voltage),
            &alloc::format!("T: {}°C", temp),
            status
        );
        
        Timer::after(Duration::from_secs(1)).await;
    }
}
```

---

## ⚙️ 内部机制

### 线程安全性

模块使用 **Mutex + RefCell** 实现线程安全：

```
临界区(禁用中断)
  ↓
Mutex(互斥锁)
  ↓
RefCell(内部可变性)
  ↓
DisplayContent(实际数据)
```

### 访问流程

```rust
critical_section::with(|cs| {
    DISPLAY_CONTENT           // 获取Mutex
        .borrow(cs)           // 解锁
        .borrow_mut()         // 获取可变借用
        // ... 修改数据 ...
});
```

### 性能特性

- ⚡ **临界区极短**：< 1μs
- 📦 **零堆分配**：使用固定大小数组
- 🔒 **100%安全**：无需 `unsafe` 代码

---

## 🧪 测试模块

### 运行测试

```bash
# 运行所有测试
cargo test

# 只运行display_manager测试
cargo test display_manager

# 详细输出
cargo test display_manager -- --nocapture
```

### 包含的测试

1. **test_update_and_get** - 基本读写
2. **test_max_length_truncation** - 长字符串处理
3. **test_empty_content** - 空内容处理

---

## 📝 常见用法模式

### 模式1：周期性更新

```rust
loop {
    display_manager::update_display_content(
        &format!("Count: {}", counter),
        "Running",
        ""
    );
    Timer::after(Duration::from_millis(500)).await;
}
```

### 模式2：事件驱动更新

```rust
if event_occurred {
    display_manager::update_display_content(
        "Event!",
        &format!("{:?}", event),
        "Check log"
    );
}
```

### 模式3：状态机显示

```rust
match state {
    State::Idle => display_manager::update_display_content("Status", "Idle", ""),
    State::Running => display_manager::update_display_content("Status", "Running", ""),
    State::Error => display_manager::update_display_content("Status", "Error!", ""),
}
```

---

## ✅ 检查清单

使用此模块时的检查清单：

- [ ] 导入模块：`use rustdemo1::display_manager;`
- [ ] 每行不超过32个字节
- [ ] UTF-8编码的字符串
- [ ] 空字符串 `""` 表示不显示
- [ ] 多任务安全（无需额外同步）

---

## 🔧 扩展建议

### 可以添加的功能

```rust
// 1. 清屏功能
pub fn clear_display() {
    update_display_content("", "", "");
}

// 2. 获取单行
pub fn get_line(line: u8) -> &'static str {
    // ...
}

// 3. 滚动显示
pub fn scroll_text(text: &str) {
    // ...
}

// 4. 自定义格式化
pub fn update_from_fmt(f: impl Fn(&mut DisplayContent)) {
    // ...
}
```

---

## 🐛 调试技巧

### 查看当前显示内容

```rust
let content = display_manager::get_display_content();
esp_println::println!("Display: ");
esp_println::println!("  L1: {}", content.line1_str());
esp_println::println!("  L2: {}", content.line2_str());
esp_println::println!("  L3: {}", content.line3_str());
```

### 监控调用频率

```rust
static CALL_COUNT: AtomicU32 = AtomicU32::new(0);

pub fn debug_update(line1: &str, line2: &str, line3: &str) {
    CALL_COUNT.fetch_add(1, Ordering::Relaxed);
    update_display_content(line1, line2, line3);
}
```

---

**快速查询**：本文档包含常用的API、示例和最佳实践，更多细节请参考完整文档。

