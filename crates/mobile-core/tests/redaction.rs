#![allow(clippy::unwrap_used, clippy::expect_used)]
use std::{
    io,
    sync::{Arc, Mutex},
};

use fitness_mobile_core::redact::Sensitive;

#[derive(Clone, Default)]
struct Buffer(Arc<Mutex<Vec<u8>>>);

impl io::Write for Buffer {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn sensitive_values_do_not_reach_the_log() {
    let buffer = Buffer::default();
    let writer = buffer.clone();
    let subscriber = tracing_subscriber::fmt().with_writer(move || writer.clone()).finish();
    tracing::subscriber::with_default(subscriber, || {
        tracing::info!(latitude = %Sensitive(12.345_67), token = ?Sensitive("secret-token"), "sample saved");
    });
    let text = String::from_utf8(buffer.0.lock().unwrap().clone()).unwrap();
    assert!(text.contains("sample saved") && text.contains("[redacted]"));
    assert!(!text.contains("12.345") && !text.contains("secret-token"));
}
