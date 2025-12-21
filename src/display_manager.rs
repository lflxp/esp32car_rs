//! 全局OLED显示管理模块
//! 
//! 提供线程安全的显示内容管理和同步
//! 使用 Mutex + RefCell 模式实现
//! 支持最多4行显示，每行可独立设置X坐标
//! 
//! 使用示例：
//! ```ignore
//! use rustdemo1::display_manager;
//! 
//! // 更新第1行（从X=0开始）
//! display_manager::update_display_content("Hello", 0, 0);
//! 
//! // 更新第2行（从X=10开始）
//! display_manager::update_display_content("World", 1, 10);
//! 
//! // 读取显示内容
//! let content = display_manager::get_display_content();
//! ```

use critical_section::Mutex;
use core::cell::RefCell;

/// 显示内容数据结构
/// 
/// 存储OLED显示的最多4行文本内容
/// 每行包含文本、长度和X坐标位置
/// 使用固定大小数组避免堆分配
#[derive(Clone)]
pub struct DisplayContent {
    /// 4行文本内容（字节数组）
    pub lines: [[u8; 32]; 4],
    /// 各行实际长度
    pub line_lens: [usize; 4],
    /// 各行的X坐标起始位置
    pub x_positions: [u8; 4],
}

impl DisplayContent {
    /// 将指定行的字节数组转换为字符串切片
    /// 
    /// # 参数
    /// 
    /// * `line` - 行号（0-3）
    /// 
    /// # 返回值
    /// 
    /// 返回该行的字符串切片，若行号超出范围返回空字符串
    pub fn line_str(&self, line: usize) -> &str {
        if line >= 4 {
            return "";
        }
        core::str::from_utf8(&self.lines[line][..self.line_lens[line]]).unwrap_or("")
    }
    
    /// 将第1行字节数组转换为字符串切片（便捷方法）
    pub fn line1_str(&self) -> &str {
        self.line_str(0)
    }
    
    /// 将第2行字节数组转换为字符串切片（便捷方法）
    pub fn line2_str(&self) -> &str {
        self.line_str(1)
    }
    
    /// 将第3行字节数组转换为字符串切片（便捷方法）
    pub fn line3_str(&self) -> &str {
        self.line_str(2)
    }
    
    /// 将第4行字节数组转换为字符串切片（便捷方法）
    pub fn line4_str(&self) -> &str {
        self.line_str(3)
    }
    
    /// 获取指定行的X坐标
    pub fn get_x_position(&self, line: usize) -> u8 {
        if line >= 4 {
            0
        } else {
            self.x_positions[line]
        }
    }
}

/// 全局显示内容缓冲区
/// 
/// 使用Mutex<RefCell<>>模式保证线程安全和内部可变性
/// - Mutex: 保证同一时刻只有一个任务访问
/// - RefCell: 允许静态变量被修改
static DISPLAY_CONTENT: Mutex<RefCell<DisplayContent>> = Mutex::new(RefCell::new(
    DisplayContent {
        lines: [[0; 32]; 4],
        line_lens: [0; 4],
        x_positions: [0; 4],
    }
));

/// 更新要显示的内容
///
/// 将文本内容更新到全局显示缓冲区的指定行和位置
/// 
/// # 参数
/// 
/// * `content` - 要显示的文本内容（最多32字节）
/// * `line` - 显示行号（0-3，最多4行）
/// * `x_pos` - 字符X坐标起始位置（0-127）
///
/// # 示例
///
/// ```ignore
/// // 更新第1行（行号0），从X=0开始
/// update_display_content("Hello ESP32", 0, 0);
/// 
/// // 更新第2行（行号1），从X=10开始
/// update_display_content("World", 1, 10);
/// ```
///
/// # 线程安全性
///
/// 此函数使用临界区保护，可以从多个任务安全地调用
///
/// # Panics
///
/// 如果 `line` >= 4 将不执行任何操作
pub fn update_display_content(content: &str, line: u8, x_pos: u8) {
    let line_idx = line as usize;
    
    // 行号验证（0-3）
    if line_idx >= 4 {
        return;
    }
    
    critical_section::with(|cs| {
        let mut display = DISPLAY_CONTENT.borrow(cs).borrow_mut();
        
        // 更新内容
        let content_bytes = content.as_bytes();
        let len = if content_bytes.len() > 32 { 32 } else { content_bytes.len() };
        
        display.lines[line_idx][..len].copy_from_slice(&content_bytes[..len]);
        display.line_lens[line_idx] = len;
        display.x_positions[line_idx] = x_pos;
    });
}

/// 读取当前要显示的内容
///
/// 从全局显示缓冲区读取所有行的副本
///
/// # 返回值
///
/// 返回当前的DisplayContent副本，包含所有行的文本、长度和X位置
///
/// # 示例
///
/// ```ignore
/// let content = get_display_content();
/// println!("Line1: {} at X={}", content.line1_str(), content.get_x_position(0));
/// println!("Line2: {} at X={}", content.line2_str(), content.get_x_position(1));
/// ```
///
/// # 线程安全性
///
/// 此函数使用临界区保护，返回的副本独立于其他任务的修改
pub fn get_display_content() -> DisplayContent {
    critical_section::with(|cs| {
        let borrowed = DISPLAY_CONTENT.borrow(cs).borrow();
        DisplayContent {
            lines: borrowed.lines,
            line_lens: borrowed.line_lens,
            x_positions: borrowed.x_positions,
        }
    })
}

// 注意：在no_std环境中运行测试需要额外配置
// 可以通过以下方式运行测试：
// cargo test --lib display_manager -- --ignored
// 或在std环境的单元测试工程中测试
