use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, signal::Signal};
use esp_hal::mcpwm::operator::PwmPin;
use esp_hal::peripherals::MCPWM0;

static DRIVE_SIGNAL: Signal<CriticalSectionRawMutex, (u8, u8)> = Signal::new();

pub struct ElevPwm {
    pub up: PwmPin<'static, MCPWM0<'static>, 0, true>,
    pub down: PwmPin<'static, MCPWM0<'static>, 1, true>,
}

pub fn signal_drive(up: u8, down: u8) {
    DRIVE_SIGNAL.signal((up, down));
}

pub async fn pwm_loop(mut pins: ElevPwm) {
    loop {
        let (up, down) = DRIVE_SIGNAL.wait().await;
        pins.up.set_timestamp(up as u16);
        pins.down.set_timestamp(down as u16);
        defmt::debug!("PWM up={} down={}", up, down);
    }
}
