/// 去除 ANSI 转义码，便于提取开发服务器输出中的本地访问 URL
pub fn strip_ansi_codes(input: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if let Some(&'[') = chars.peek() {
                chars.next();
                for next in chars.by_ref() {
                    if ('@'..='~').contains(&next) {
                        break;
                    }
                }
            }
        } else {
            result.push(c);
        }
    }
    result
}

/// 从 stdout/stderr 中检测本地开发服务器 URL（支持 Vite / Next / Nuxt / Python / Bun / Express 等）
pub fn detect_local_url(raw_line: &str) -> Option<String> {
    let clean = strip_ansi_codes(raw_line);
    for token in clean.split_whitespace() {
        let trimmed = token
            .trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | ',' | ';' | '"' | '\'' | '<' | '>'));
        if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
            let lower = trimmed.to_ascii_lowercase();
            if lower.contains("localhost")
                || lower.contains("127.0.0.1")
                || lower.contains("0.0.0.0")
                || lower.contains("[::1]")
            {
                let normalized = trimmed
                    .replace("0.0.0.0", "localhost")
                    .replace("[::1]", "localhost");
                return Some(normalized);
            }
        }
    }
    None
}

/// 从已识别的本地 URL（如 http://localhost:8787/）中提取真实端口号
pub fn extract_port_from_detected_url(url: &str) -> Option<u16> {
    let without_proto = url
        .trim()
        .strip_prefix("http://")
        .or_else(|| url.trim().strip_prefix("https://"))?;
    let authority = without_proto.split('/').next()?;
    let (_, port_str) = authority.rsplit_once(':')?;
    let port = port_str.parse::<u16>().ok()?;
    if port >= 80 {
        Some(port)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_vite_url() {
        let line = "  \x1b[32m➜\x1b[39m  \x1b[1mLocal\x1b[22m:   \x1b[36mhttp://localhost:\x1b[1m5173\x1b[22m/\x1b[39m";
        assert_eq!(detect_local_url(line).as_deref(), Some("http://localhost:5173/"));
    }

    #[test]
    fn test_detect_zero_host_url() {
        let line = "Serving HTTP on http://0.0.0.0:8000 (Ctrl+C to quit)";
        assert_eq!(detect_local_url(line).as_deref(), Some("http://localhost:8000"));
    }
}
