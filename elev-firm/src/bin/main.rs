#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]
#![deny(clippy::large_stack_frames)]

use embassy_executor::Spawner;
use elev_firm::pwm::{ElevPwm, pwm_loop};
use elev_firm::udp::udp_recv_task;
use esp_hal::clock::CpuClock;
use esp_hal::mcpwm::{McPwm, PeripheralClockConfig, operator::PwmPinConfig, timer::PwmWorkingMode};
use esp_hal::time::Rate;
use esp_hal::timer::timg::TimerGroup;

use defmt::info;
use {esp_backtrace as _, esp_println as _};

extern crate alloc;

esp_bootloader_esp_idf::esp_app_desc!();

const WIFI_SSID: &str = "wlo1";
const WIFI_PASS: &str = "haskell1234";

// GPIO16 = up PWM, GPIO17 = down PWM
// Timer period 255: set_timestamp maps u8 directly to duty cycle

#[allow(
    clippy::large_stack_frames,
    reason = "it's not unusual to allocate larger buffers etc. in main"
)]
#[esp_rtos::main]
async fn main(spawner: Spawner) -> ! {
    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

    esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: 98768);

    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0);

    embassy_time::Timer::after_millis(500).await;

    info!("Embassy initialized!");

    let stack = elev_firm::wifi::init_wifi(peripherals.WIFI, spawner, WIFI_SSID, WIFI_PASS).await;

    info!("Wi-Fi ready");

    // MCPWM: period=255 ticks, ~4kHz PWM frequency
    let clock_cfg = PeripheralClockConfig::with_frequency(Rate::from_mhz(1)).unwrap();
    let mut mcpwm = McPwm::new(peripherals.MCPWM0, clock_cfg);

    mcpwm.operator0.set_timer(&mcpwm.timer0);
    mcpwm.operator1.set_timer(&mcpwm.timer0);

    // Period 19999 @ 50 Hz matches esp-firm's proven config.
    // Timestamps are scaled: u8 0-255 → u16 0-19999.
    let timer_clock_cfg = clock_cfg
        .timer_clock_with_frequency(19999, PwmWorkingMode::Increase, Rate::from_hz(50))
        .unwrap();
    mcpwm.timer0.start(timer_clock_cfg);

    let up_pin = mcpwm
        .operator0
        .with_pin_a(peripherals.GPIO16, PwmPinConfig::UP_ACTIVE_HIGH);
    let down_pin = mcpwm
        .operator1
        .with_pin_a(peripherals.GPIO17, PwmPinConfig::UP_ACTIVE_HIGH);

    // Start at zero (no signal)
    let pins = ElevPwm { up: up_pin, down: down_pin };

    spawner.must_spawn(udp_recv_task(stack));
    spawner.must_spawn(pwm_task(pins));

    loop {
        embassy_time::Timer::after_millis(1000).await;
    }
}

#[embassy_executor::task]
async fn pwm_task(pins: ElevPwm) {
    pwm_loop(pins).await;
}
