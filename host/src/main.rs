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
// Without key-release support: treat key as released after this silence.
const RELEASE_TIMEOUT_MS: u64 = 150;

#[derive(Parser)]
#[command(about = "Elevator controller — sends UDP to the ESP32")]
struct Args {
    /// Target address, e.g. 192.168.1.42 or 192.168.1.42:5600 (required without --broadcast)
    address: Option<String>,

    /// Broadcast to 255.255.255.255 instead of a specific host
    #[arg(short, long)]
    broadcast: bool,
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

    let port = args.address.as_deref().and_then(|a| {
        a.rsplit_once(':').and_then(|(_, p)| p.parse::<u16>().ok())
    }).unwrap_or(DEFAULT_PORT);

    let addr: std::net::SocketAddr = if args.broadcast {
        format!("255.255.255.255:{port}").parse()?
    } else {
        let raw = args.address.ok_or("address required without --broadcast")?;
        if raw.contains(':') { raw.parse()? } else { format!("{raw}:{DEFAULT_PORT}").parse()? }
    };

    let socket = UdpSocket::bind("0.0.0.0:0")?;
    socket.set_broadcast(args.broadcast)?;

    println!("Elevator host → {addr}{}", if args.broadcast { " (broadcast)" } else { "" });
    println!("↑/w/k = up   ↓/s/j = down   q/Esc = quit");

    enable_raw_mode()?;

    let has_enh = crossterm::terminal::supports_keyboard_enhancement().unwrap_or(false);
    if has_enh {
        execute!(
            stdout(),
            PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::REPORT_EVENT_TYPES)
        )?;
    }

    let result = run(&socket, addr, has_enh);

    // Always clean up terminal before propagating any error.
    if has_enh {
        let _ = execute!(stdout(), PopKeyboardEnhancementFlags);
    }
    disable_raw_mode()?;
    println!("\r\nDone.");

    result
}

fn run(socket: &UdpSocket, addr: std::net::SocketAddr, has_enh: bool) -> Result<(), Box<dyn std::error::Error>> {
    let mut direction = Direction::None;
    let mut last_key_time: Option<Instant> = None;
    let mut tick = Instant::now();

    loop {
        if event::poll(Duration::from_millis(5))? {
            if let Event::Key(key) = event::read()? {
                let dir = match key.code {
                    KeyCode::Up | KeyCode::Char('w') | KeyCode::Char('k') => Some(Direction::Up),
                    KeyCode::Down | KeyCode::Char('s') | KeyCode::Char('j') => Some(Direction::Down),
                    KeyCode::Char('q') | KeyCode::Esc => break,
                    _ => None,
                };

                if let Some(d) = dir {
                    match key.kind {
                        KeyEventKind::Press | KeyEventKind::Repeat => {
                            direction = d;
                            last_key_time = Some(Instant::now());
                        }
                        KeyEventKind::Release => {
                            direction = Direction::None;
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
                    last_key_time = None;
                }
            }
        }

        if tick.elapsed() >= Duration::from_millis(TICK_MS) {
            tick = Instant::now();

            let (up, down) = match direction {
                Direction::None => (0u8, 0u8),
                Direction::Up => (u8::MAX, 0),
                Direction::Down => (0, u8::MAX),
            };

            socket.send_to(&[MAGIC, up, down], addr)?;
        }
    }

    // Stop the elevator on quit.
    let _ = socket.send(&[MAGIC, 0, 0]);
    Ok(())
}
