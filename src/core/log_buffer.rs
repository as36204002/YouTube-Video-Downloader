use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

struct LogInner {
    lines: VecDeque<String>,
    revision: u64,
}

/// 執行緒安全且具行數上限的環形記錄緩衝區，內建版本號以支援 UI 零冗餘快取。
#[derive(Clone)]
pub struct LogBuffer {
    inner: Arc<Mutex<LogInner>>,
    max_lines: usize,
}

impl LogBuffer {
    pub fn new(max_lines: usize) -> Self {
        assert!(max_lines > 0, "max_lines must be positive");
        Self {
            inner: Arc::new(Mutex::new(LogInner {
                lines: VecDeque::with_capacity(max_lines.min(256)),
                revision: 0,
            })),
            max_lines,
        }
    }

    pub fn append(&self, text: &str) {
        let normalized = text.replace("\r\n", "\n");
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        for line in normalized.split('\n') {
            while guard.lines.len() >= self.max_lines {
                guard.lines.pop_front();
            }
            guard.lines.push_back(line.to_string());
        }
        guard.revision = guard.revision.wrapping_add(1);
    }

    pub fn clear(&self) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.lines.clear();
        guard.revision = guard.revision.wrapping_add(1);
    }

    #[cfg(test)]
    pub fn line_count(&self) -> usize {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).lines.len()
    }

    #[cfg(test)]
    pub fn revision(&self) -> u64 {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).revision
    }

    #[cfg(test)]
    pub fn snapshot(&self) -> String {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        format_lines(&guard.lines)
    }

    /// 僅在緩衝區版本號大於 `last_rev` 時產生新的字串快照，避免 60fps 重繪時反覆配置記憶體。
    pub fn snapshot_if_changed(&self, last_rev: u64) -> Option<(u64, usize, String)> {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if guard.revision == last_rev {
            return None;
        }
        Some((guard.revision, guard.lines.len(), format_lines(&guard.lines)))
    }
}

fn format_lines(lines: &VecDeque<String>) -> String {
    if lines.is_empty() {
        return String::new();
    }
    let mut out = String::with_capacity(lines.len() * 48);
    for line in lines.iter() {
        out.push_str(line);
        out.push('\n');
    }
    out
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

    #[test]
    fn revision_and_snapshot_if_changed_track_updates() {
        let buf = LogBuffer::new(10);
        assert_eq!(0, buf.revision());
        assert!(buf.snapshot_if_changed(0).is_none());

        buf.append("hello");
        let (rev1, count1, text1) = buf.snapshot_if_changed(0).expect("should change");
        assert_eq!(1, rev1);
        assert_eq!(1, count1);
        assert_eq!("hello\n", text1);
        assert!(buf.snapshot_if_changed(rev1).is_none());

        buf.clear();
        let (rev2, count2, text2) = buf.snapshot_if_changed(rev1).expect("should change on clear");
        assert_eq!(2, rev2);
        assert_eq!(0, count2);
        assert_eq!("", text2);
    }
}
