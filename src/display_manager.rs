//! 全局OLED显示管理模块
//! 
//! 提供线程安全的显示内容管理和同步
//! 使用 std::sync::Mutex 实现线程安全
//! 支持最多4行显示，每行可独立设置X坐标

use std::sync::Mutex;

/// 显示内容数据结构
#[derive(Clone, Debug)]
pub struct DisplayContent {
    pub lines: [[u8; 32]; 4],
    pub line_lens: [usize; 4],
    pub x_positions: [u8; 4],
}

impl DisplayContent {
    pub fn new() -> Self {
        Self {
            lines: [[0; 32]; 4],
            line_lens: [0; 4],
            x_positions: [0; 4],
        }
    }
    
    pub fn line_str(&self, line: usize) -> &str {
        if line >= 4 {
            return "";
        }
        std::str::from_utf8(&self.lines[line][..self.line_lens[line]]).unwrap_or("")
    }
    
    pub fn line1_str(&self) -> &str {
        self.line_str(0)
    }
    
    pub fn line2_str(&self) -> &str {
        self.line_str(1)
    }
    
    pub fn line3_str(&self) -> &str {
        self.line_str(2)
    }
    
    pub fn line4_str(&self) -> &str {
        self.line_str(3)
    }
    
    pub fn get_x_position(&self, line: usize) -> u8 {
        if line >= 4 {
            0
        } else {
            self.x_positions[line]
        }
    }
}

impl Default for DisplayContent {
    fn default() -> Self {
        Self::new()
    }
}

static DISPLAY_CONTENT: Mutex<DisplayContent> = Mutex::new(DisplayContent {
    lines: [[0; 32]; 4],
    line_lens: [0; 4],
    x_positions: [0; 4],
});

pub fn update_display_content(content: &str, line: u8, x_pos: u8) {
    let line_idx = line as usize;
    
    if line_idx >= 4 {
        return;
    }
    
    if let Ok(mut display) = DISPLAY_CONTENT.lock() {
        let content_bytes = content.as_bytes();
        let len = if content_bytes.len() > 32 { 32 } else { content_bytes.len() };
        
        display.lines[line_idx][..len].copy_from_slice(&content_bytes[..len]);
        display.line_lens[line_idx] = len;
        display.x_positions[line_idx] = x_pos;
    }
}

pub fn get_display_content() -> DisplayContent {
    if let Ok(display) = DISPLAY_CONTENT.lock() {
        display.clone()
    } else {
        DisplayContent::new()
    }
}
