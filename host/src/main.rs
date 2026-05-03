use std::io::stdout;
use std::net::UdpSocket;
use std::time::{Duration, Instant};

use clap::Parser;
use crossterm::{
    event::{
        self, Event, KeyCode, KeyEventKind, KeyboardEnhancementFlags,
        PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
    },
    execute,
    terminal::{disable_raw_mode, enable_raw_mode},
};

const MAGIC: u8 = 0x45;
const DEFAULT_PORT: u16 = 5600;
const TICK_MS: u64 = 20;
const RAMP_STEP: u8 = 8;
// Without key-release support: treat key as released after this silence.
const RELEASE_TIMEOUT_MS: u64 = 150;

#[derive(Parser)]
#[command(about = "Elevator controller — sends UDP to the ESP32")]
struct Args {
    /// ESP32 address, e.g. 192.168.1.42 or 192.168.1.42:5600
    address: String,
}

#[derive(Default, Clone, Copy, PartialEq)]
enum Direction {
    #[default]
    None,
    Up,
    Down,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    let addr = if args.address.contains(':') {
        args.address
    } else {
        format!("{}:{DEFAULT_PORT}", args.address)
    };

    let socket = UdpSocket::bind("0.0.0.0:0")?;
    socket.connect(&addr)?;

    println!("Elevator host → {addr}");
    println!("↑/w/k = up   ↓/s/j = down   q/Esc = quit");

    enable_raw_mode()?;

    let has_enh = crossterm::terminal::supports_keyboard_enhancement().unwrap_or(false);
    if has_enh {
        execute!(
            stdout(),
            PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::REPORT_EVENT_TYPES)
        )?;
    }

    let result = run(&socket, has_enh);

    // Always clean up terminal before propagating any error.
    if has_enh {
        let _ = execute!(stdout(), PopKeyboardEnhancementFlags);
    }
    disable_raw_mode()?;
    println!("\r\nDone.");

    result
}

fn run(socket: &UdpSocket, has_enh: bool) -> Result<(), Box<dyn std::error::Error>> {
    let mut direction = Direction::None;
    let mut value: u8 = 0;
    let mut last_key_time: Option<Instant> = None;
    let mut tick = Instant::now();

    loop {
        // Poll briefly so the tick fires at roughly TICK_MS even when idle.
        if event::poll(Duration::from_millis(5))? {
            if let Event::Key(key) = event::read()? {
                let dir = match key.code {
                    KeyCode::Up | KeyCode::Char('w') | KeyCode::Char('k') => {
                        Some(Direction::Up)
                    }
                    KeyCode::Down | KeyCode::Char('s') | KeyCode::Char('j') => {
                        Some(Direction::Down)
                    }
                    KeyCode::Char('q') | KeyCode::Esc => break,
                    _ => None,
                };

                if let Some(d) = dir {
                    match key.kind {
                        KeyEventKind::Press | KeyEventKind::Repeat => {
                            if direction != d {
                                value = 0; // reset ramp on direction change
                            }
                            direction = d;
                            last_key_time = Some(Instant::now());
                        }
                        KeyEventKind::Release => {
                            direction = Direction::None;
                            value = 0;
                            last_key_time = None;
                        }
                    }
                }
            }
        }

        // Without release events: infer release from silence.
        if !has_enh {
            if let Some(t) = last_key_time {
                if t.elapsed() > Duration::from_millis(RELEASE_TIMEOUT_MS) {
                    direction = Direction::None;
                    value = 0;
                    last_key_time = None;
                }
            }
        }

        if tick.elapsed() >= Duration::from_millis(TICK_MS) {
            tick = Instant::now();

            if direction != Direction::None {
                value = value.saturating_add(RAMP_STEP);
            } else {
                value = 0;
            }

            let (up, down) = match direction {
                Direction::None => (0u8, 0u8),
                Direction::Up => (value, 0),
                Direction::Down => (0, value),
            };

            socket.send(&[MAGIC, up, down])?;
        }
    }

    // Stop the elevator on quit.
    let _ = socket.send(&[MAGIC, 0, 0]);
    Ok(())
}
