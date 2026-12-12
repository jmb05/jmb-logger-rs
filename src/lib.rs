use crate::Level::*;
use ansi_term::{Color, Style};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::panic;
use std::sync::{Mutex, OnceLock};

#[macro_export]
macro_rules! trace {
    ($logger:expr, $($arg:tt)*) => {{
        ($logger as &Logger).log(&format!($($arg)*), Level::TRACE);
    }};
}

#[macro_export]
macro_rules! debug {
    ($logger:expr, $($arg:tt)*) => {{
        ($logger as &Logger).log(&format!($($arg)*), Level::DEBUG);
    }};
}

#[macro_export]
macro_rules! info {
    ($logger:expr, $($arg:tt)*) => {{
        ($logger as &Logger).log(&format!($($arg)*), Level::INFO);
    }};
}

#[macro_export]
macro_rules! warn {
    ($logger:expr, $($arg:tt)*) => {{
        ($logger as &Logger).log(&format!($($arg)*), Level::WARN);
    }};
}

#[macro_export]
macro_rules! error {
    ($logger:expr, $($arg:tt)*) => {{
        ($logger as &Logger).log(&format!($($arg)*), Level::ERROR);
    }};
}

#[macro_export]
macro_rules! fatal {
    ($logger:expr, $($arg:tt)*) => {{
        ($logger as &Logger).log(&format!($($arg)*), Level::FATAL);
    }};
}

#[macro_export]
macro_rules! log {
    ($logger:expr, $level:expr, $($arg:tt)*) => {{
        ($logger as &Logger).log(&format!($($arg)*), ($level as Level));
    }};
}

#[derive(Clone, Copy, Debug)]
pub enum Level {
    TRACE,
    DEBUG,
    INFO,
    WARN,
    ERROR,
    FATAL
}

impl Level {
    pub fn idx(&self) -> i32 {
        match self {
            TRACE => 0,
            DEBUG => 1,
            INFO => 2,
            WARN => 3,
            ERROR => 4,
            FATAL => 5
        }
    }

    pub fn name(&self) -> &str {
        match self {
            TRACE => "TRACE",
            DEBUG => "DEBUG",
            INFO => "INFO",
            WARN => "WARN",
            ERROR => "ERROR",
            FATAL => "FATAL"
        }
    }

    pub fn color_code(&self) -> Style {
        match self {
            TRACE => Color::Blue.normal(),
            DEBUG => Color::Green.normal(),
            INFO => Style::new().bold(),
            WARN => Color::Yellow.normal(),
            ERROR => Color::Red.normal(),
            FATAL => Color::Red.bold()
        }
    }
}

pub struct Logger {
    current_level: Level,
    log_file: OnceLock<Mutex<File>>,
    prefix: Option<String>,
}

impl Logger {
    pub const fn create(level: Level) -> Logger {
        Logger { current_level: level, log_file: OnceLock::new(), prefix: None }
    }
    pub const fn create_with_custom_format(level: Level, fmt: String) -> Logger {
        Logger { current_level: level, log_file: OnceLock::new(), prefix: Some(fmt) }
    }

    pub fn create_with_logfile(level: Level, filename: &str) -> Logger {
        let mut logger = Logger { current_level: level, log_file: OnceLock::new(), prefix: None };
        logger.create_log_file(filename);
        logger
    }

    pub fn create_timestamped_logfile(&self, name: &str) {
        self.create_log_file(&format!("{name}-{}.log", &time_format::strftime_local("%Y-%m-%d_%H-%M", time_format::now().unwrap()).unwrap()));
    }

    pub fn create_log_file(&self, filename: &str) {
        self.log_file.get_or_init(|| {
            let Ok(file) = OpenOptions::new().create(true).append(true).open(&filename) else {
                error!(&self, "Error creating logfile: {filename}");
                panic!("Error creating logfile: {filename}")
            };
            info!(&self, "Created log file: {filename}");
            Mutex::new(file)
        });
    }

    pub fn set_level(&mut self, level: Level) {
        self.current_level = level;
    }

    pub fn log(&self, message: &str, level: Level) {
        if level.idx() >= self.current_level.idx() {
            let prefix_format = if self.prefix.is_none() {
                "[{time}] [{level}]"
            } else {
                self.prefix.as_ref().unwrap()
            };
            let log_prefix = prefix_format
                .replace("{time}", &time_format::strftime_local("%d.%m.%Y %H:%M", time_format::now().unwrap()).unwrap())
                .replace("{level}", level.name());
            let log_out = format!("{} {}", log_prefix, message);
            if let Some(file) = self.log_file.get() {
                let file_lock = file.lock();
                match file_lock {
                    Ok(mut file_lock) => {
                        if let Err(e) = file_lock.write_all((log_out.clone() + "\n").as_bytes()) {
                            error!(&self, "Could not write to logfile: {e}");
                        }
                        if let Err(e) = file_lock.flush() {
                            error!(&self, "Could not write to logfile: {e}");
                        }
                    }
                    Err(e) => error!(&self, "Couldn't get lock on log file: {e}"),
                }
            }
            println!("{}", level.color_code().paint(log_out));
        }
    }

    pub fn setup_panic_hook(logger: &'static Logger) {
        panic::set_hook(Box::new(|panic_info| {
            let message = if let Some(msg) = panic_info.payload().downcast_ref::<&str>() {
                *msg
            } else if let Some(msg) = panic_info.payload().downcast_ref::<String>() {
                msg.as_str()
            } else {
                "Unknown panic"
            };

            let location = panic_info.location()
                .map(|loc| format!("{}:{}:{}", loc.file(), loc.line(), loc.column()))
                .unwrap_or_else(|| "Unknown location".to_string());

            fatal!(logger, "[PANIC] {} | Location: {}", message, location);
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_logging() {
        let mut logger = Logger::create(TRACE);
        logger.create_log_file("log/test.log");
        trace!(&logger, "Hello {}", "world");
        debug!(&logger, "Hello {}", "world");
        info!(&logger, "Hello {}", "world");
        warn!(&logger, "Hello {}", "world");
        error!(&logger, "Hello {}", "world");
        fatal!(&logger, "Hello {}", "world");
    }

    #[test]
    fn test_log_file() {
        let logger = Logger::create_with_logfile(TRACE, "test.log");
        assert!(logger.log_file.get().is_some());
        info!(&logger, "Test");
    }

    #[test]
    fn test_timestamped_log_file() {
        let logger = Logger::create(TRACE);
        logger.create_timestamped_logfile("log/test");
        assert!(logger.log_file.get().is_some());
        info!(&logger, "Test");
    }

    #[test]
    fn test_custom_prefix() {
        let logger = Logger::create_with_custom_format(TRACE, "[{level}]".to_string());
        info!(&logger, "Hello logger my old friend");
    }

    static LOGGER: Logger = Logger::create(TRACE);

    #[test]
    #[should_panic]
    fn test_panic() {
        LOGGER.create_timestamped_logfile("log/test-panic");
        Logger::setup_panic_hook(&LOGGER);
        assert!(LOGGER.log_file.get().is_some());
        info!(&LOGGER, "Test");
        panic!("Test Panic");
    }
}
