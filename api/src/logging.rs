use chrono::Local;
use env_logger::Builder;
use log::{Level, LevelFilter};
use std::io::Write;

/// Logs from `info` on. `RUST_LOG` changes that, for the whole gateway (`debug`) or for a part of
/// it (`rs_matter_im=debug,rs_matter_transport=debug` shows every Matter message).
pub fn init_logging() {
    let mut builder = Builder::new();
    builder
        .format(|buf, record| {
            let symbol = match record.level() {
                Level::Info => "ℹ️",
                Level::Error => "❌",
                Level::Warn => "⚠️",
                Level::Debug => "🐛",
                Level::Trace => "🔍",
            };
            writeln!(
                buf,
                "{} {} - {}",
                Local::now().format("%Y-%m-%dT%H:%M:%S%.3f"),
                symbol,
                record.args()
            )
        })
        .filter(None, LevelFilter::Info);
    if let Ok(filters) = std::env::var("RUST_LOG") {
        builder.parse_filters(&filters);
    }
    builder.init();
}
