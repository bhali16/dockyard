use crate::dto::{LogLine, LogOptions, LogStreamKind, StreamEvent};
use crate::error::AppResult;
use bollard::Docker;
use bollard::container::LogOutput;
use bollard::query_parameters::LogsOptionsBuilder;
use futures_util::StreamExt;
use std::time::Duration;
use tauri::ipc::Channel;
use tokio_util::sync::CancellationToken;

pub const MAX_TAIL: u32 = 10_000;
const MAX_BATCH: usize = 500;
const MAX_LINE: usize = 64 * 1024;

/// Splits raw log frames into lines, keeping partial lines across chunks (per stream).
#[derive(Default)]
pub struct LineSplitter {
    out: Vec<u8>,
    err: Vec<u8>,
}

fn line(kind: LogStreamKind, raw: &[u8]) -> LogLine {
    let raw = raw.strip_suffix(b"\r").unwrap_or(raw);
    LogLine {
        stream: kind,
        text: String::from_utf8_lossy(raw).into_owned(),
    }
}

fn split(buf: &mut Vec<u8>, kind: LogStreamKind, bytes: &[u8], lines: &mut Vec<LogLine>) {
    buf.extend_from_slice(bytes);
    let mut start = 0;
    while let Some(pos) = buf[start..].iter().position(|b| *b == b'\n') {
        lines.push(line(kind, &buf[start..start + pos]));
        start += pos + 1;
    }
    buf.drain(..start);
    if buf.len() > MAX_LINE {
        lines.push(line(kind, buf));
        buf.clear();
    }
}

impl LineSplitter {
    pub fn push(&mut self, kind: LogStreamKind, bytes: &[u8], lines: &mut Vec<LogLine>) {
        let buf = match kind {
            LogStreamKind::Stdout => &mut self.out,
            LogStreamKind::Stderr => &mut self.err,
        };
        split(buf, kind, bytes, lines);
    }

    /// Flush trailing partial lines at end of stream.
    pub fn finish(&mut self, lines: &mut Vec<LogLine>) {
        for (kind, buf) in [
            (LogStreamKind::Stdout, &mut self.out),
            (LogStreamKind::Stderr, &mut self.err),
        ] {
            if !buf.is_empty() {
                lines.push(line(kind, buf));
                buf.clear();
            }
        }
    }
}

pub fn effective_tail(requested: u32) -> u32 {
    if requested == 0 {
        MAX_TAIL
    } else {
        requested.min(MAX_TAIL)
    }
}

/// Sends batches; returns false when the receiving end is gone.
fn flush(batch: &mut Vec<LogLine>, ch: &Channel<StreamEvent<Vec<LogLine>>>, all: bool) -> bool {
    while batch.len() >= MAX_BATCH || (all && !batch.is_empty()) {
        let n = batch.len().min(MAX_BATCH);
        let data: Vec<LogLine> = batch.drain(..n).collect();
        if ch.send(StreamEvent::Data { data }).is_err() {
            return false;
        }
    }
    true
}

pub async fn run(
    docker: Docker,
    id: String,
    opts: LogOptions,
    token: CancellationToken,
    ch: Channel<StreamEvent<Vec<LogLine>>>,
) -> AppResult<bool> {
    let options = LogsOptionsBuilder::new()
        .follow(opts.follow)
        .stdout(true)
        .stderr(true)
        .timestamps(opts.timestamps)
        .tail(&effective_tail(opts.tail).to_string())
        .build();
    let mut stream = docker.logs(&id, Some(options));
    let mut splitter = LineSplitter::default();
    let mut batch: Vec<LogLine> = Vec::new();
    let mut tick = tokio::time::interval(Duration::from_millis(50));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            _ = token.cancelled() => return Ok(true),
            _ = tick.tick() => {
                if !flush(&mut batch, &ch, true) { return Ok(true); }
            }
            item = stream.next() => match item {
                Some(Ok(frame)) => {
                    match &frame {
                        LogOutput::StdOut { message } | LogOutput::Console { message } =>
                            splitter.push(LogStreamKind::Stdout, message, &mut batch),
                        LogOutput::StdErr { message } =>
                            splitter.push(LogStreamKind::Stderr, message, &mut batch),
                        LogOutput::StdIn { .. } => {}
                    }
                    if !flush(&mut batch, &ch, false) { return Ok(true); }
                }
                Some(Err(e)) => {
                    splitter.finish(&mut batch);
                    flush(&mut batch, &ch, true);
                    return Err(e.into());
                }
                None => {
                    splitter.finish(&mut batch);
                    flush(&mut batch, &ch, true);
                    return Ok(false);
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use LogStreamKind::{Stderr, Stdout};

    fn texts(l: &[LogLine]) -> Vec<&str> {
        l.iter().map(|l| l.text.as_str()).collect()
    }

    #[test]
    fn partial_lines_across_chunks() {
        let mut s = LineSplitter::default();
        let mut out = Vec::new();
        s.push(Stdout, b"hel", &mut out);
        assert!(out.is_empty());
        s.push(Stdout, b"lo\nwor", &mut out);
        assert_eq!(texts(&out), ["hello"]);
        s.push(Stdout, b"ld\r\n\nlast", &mut out);
        assert_eq!(texts(&out), ["hello", "world", ""]);
        s.finish(&mut out);
        assert_eq!(texts(&out), ["hello", "world", "", "last"]);
    }

    #[test]
    fn streams_are_independent() {
        let mut s = LineSplitter::default();
        let mut out = Vec::new();
        s.push(Stdout, b"a", &mut out);
        s.push(Stderr, b"b\n", &mut out);
        s.push(Stdout, b"c\n", &mut out);
        assert_eq!(texts(&out), ["b", "ac"]);
        assert_eq!(out[0].stream, Stderr);
        assert_eq!(out[1].stream, Stdout);
    }

    #[test]
    fn long_lines_are_cut() {
        let mut s = LineSplitter::default();
        let mut out = Vec::new();
        s.push(Stdout, &vec![b'x'; MAX_LINE + 1], &mut out);
        assert_eq!(out.len(), 1);
    }

    #[test]
    fn tail_cap() {
        assert_eq!(effective_tail(0), 10_000);
        assert_eq!(effective_tail(50), 50);
        assert_eq!(effective_tail(1_000_000), 10_000);
    }
}
