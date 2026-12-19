//! Registro do servidor exibido no painel: um `MakeWriter` do `tracing` que guarda as últimas
//! linhas em memória.

use std::collections::VecDeque;
use std::io::Write;
use std::sync::{Arc, Mutex};

/// Linhas mantidas para a tela.
pub const MAX_LINES: usize = 2000;

#[derive(Debug, Clone, Default)]
pub struct LogBuffer {
    lines: Arc<Mutex<VecDeque<String>>>,
}

impl LogBuffer {
    pub fn snapshot(&self) -> Vec<String> {
        self.lines
            .lock()
            .map(|l| l.iter().cloned().collect())
            .unwrap_or_default()
    }

    fn push(&self, text: &str) {
        let Ok(mut lines) = self.lines.lock() else {
            return;
        };
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            if lines.len() == MAX_LINES {
                lines.pop_front();
            }
            lines.push_back(line.to_owned());
        }
    }
}

/// Um evento de log (o `fmt` escreve cada evento num writer novo).
#[derive(Debug)]
pub struct LineWriter {
    buffer: LogBuffer,
    pending: Vec<u8>,
}

impl Write for LineWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.pending.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Drop for LineWriter {
    fn drop(&mut self) {
        self.buffer.push(&String::from_utf8_lossy(&self.pending));
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for LogBuffer {
    type Writer = LineWriter;

    fn make_writer(&'a self) -> Self::Writer {
        LineWriter {
            buffer: self.clone(),
            pending: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tracing_subscriber::fmt::MakeWriter;

    #[test]
    fn keeps_last_lines() {
        let buf = LogBuffer::default();
        for i in 0..(MAX_LINES + 5) {
            let mut w = buf.make_writer();
            writeln!(w, "linha {i}").unwrap();
        }
        let lines = buf.snapshot();
        assert_eq!(lines.len(), MAX_LINES);
        assert_eq!(lines.last().unwrap(), &format!("linha {}", MAX_LINES + 4));
    }
}
