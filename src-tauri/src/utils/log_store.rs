use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

use crate::models::RuntimeLogLine;

/// 创建或确保日志目录存在并返回对应日志文件路径
pub fn prepare_log_file(logs_root: &Path, category: &str, id: &str) -> Result<PathBuf, String> {
    let dir = logs_root.join(category);
    fs::create_dir_all(&dir).map_err(|e| format!("无法创建日志目录: {}", e))?;
    let safe_id: String = id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    let file_path = dir.join(format!("{}.jsonl", safe_id));
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(&file_path)
        .map_err(|e| format!("无法初始化日志文件: {}", e))?;
    Ok(file_path)
}

/// 追加单条结构化日志（JSON Lines 格式），流式写入避免常驻内存
pub fn append_log_entry(path: &Path, entry: &RuntimeLogLine) {
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        if let Ok(json) = serde_json::to_string(entry) {
            let _ = writeln!(file, "{}", json);
        }
    }
}

/// 流式读取最近 N 行日志（避免一次性把超大日志文件全部读入内存）
pub fn read_tail_logs(path: &Path, max_lines: usize) -> Vec<RuntimeLogLine> {
    let Ok(file) = fs::File::open(path) else {
        return Vec::new();
    };
    let reader = BufReader::new(file);
    let mut ring = std::collections::VecDeque::with_capacity(max_lines.min(4096));

    for line in reader.lines().map_while(Result::ok) {
        if let Ok(entry) = serde_json::from_str::<RuntimeLogLine>(&line) {
            if ring.len() >= max_lines {
                ring.pop_front();
            }
            ring.push_back(entry);
        }
    }
    ring.into_iter().collect()
}

/// 导出日志文件为纯文本格式
pub fn export_log_as_text(source_jsonl: &Path, dest_path: &Path) -> Result<usize, String> {
    let file = fs::File::open(source_jsonl).map_err(|e| format!("无法打开源文件: {}", e))?;
    let reader = BufReader::new(file);
    let mut out = fs::File::create(dest_path).map_err(|e| format!("无法创建导出文件: {}", e))?;
    let mut count = 0usize;

    for line in reader.lines().map_while(Result::ok) {
        if let Ok(entry) = serde_json::from_str::<RuntimeLogLine>(&line) {
            writeln!(
                out,
                "[{}] [{}] {}",
                entry.timestamp,
                entry.stream.to_ascii_uppercase(),
                entry.line
            )
            .map_err(|e| format!("写入导出文件失败: {}", e))?;
            count += 1;
        }
    }
    Ok(count)
}
