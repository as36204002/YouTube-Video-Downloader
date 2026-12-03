use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

/// 執行緒安全且具行數上限的環形記錄緩衝區，避免無限佔用記憶體。
#[derive(Clone)]
pub struct LogBuffer {
    inner: Arc<Mutex<VecDeque<String>>>,
    max_lines: usize,
}

impl LogBuffer {
    pub fn new(max_lines: usize) -> Self {
        assert!(max_lines > 0, "max_lines must be positive");
        Self {
            inner: Arc::new(Mutex::new(VecDeque::with_capacity(max_lines.min(256)))),
            max_lines,
        }
    }

    pub fn append(&self, text: &str) {
        let normalized = text.replace("\r\n", "\n");
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        for line in normalized.split('\n') {
            while guard.len() >= self.max_lines {
                guard.pop_front();
            }
            guard.push_back(line.to_string());
        }
    }

    pub fn clear(&self) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.clear();
    }

    pub fn line_count(&self) -> usize {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    pub fn snapshot(&self) -> String {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_empty() {
            return String::new();
        }
        let mut out = String::with_capacity(guard.len() * 48);
        for line in guard.iter() {
            out.push_str(line);
            out.push('\n');
        }
        out
    }
}

impl Default for LogBuffer {
    fn default() -> Self {
        Self::new(3000)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_max_lines_and_preserves_order() {
        let buf = LogBuffer::new(3);
        buf.append("line-1");
        buf.append("line-2\r\nline-3");
        buf.append("line-4");

        assert_eq!(3, buf.line_count());
        let snap = buf.snapshot();
        assert!(!snap.contains("line-1"));
        assert!(snap.contains("line-2"));
        assert!(snap.contains("line-3"));
        assert!(snap.contains("line-4"));
    }
}
