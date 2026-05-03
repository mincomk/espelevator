use embassy_net::{
    Stack,
    udp::{PacketMetadata, UdpSocket},
};

use crate::pwm::signal_drive;

const UDP_PORT: u16 = 5600;
const MAGIC: u8 = 0x45;

#[embassy_executor::task]
pub async fn udp_recv_task(stack: Stack<'static>) -> ! {
    let mut rx_meta = [PacketMetadata::EMPTY; 4];
    let mut tx_meta = [PacketMetadata::EMPTY; 1];
    let mut rx_buf = [0u8; 64];
    let mut tx_buf = [0u8; 16];

    let mut socket = UdpSocket::new(stack, &mut rx_meta, &mut rx_buf, &mut tx_meta, &mut tx_buf);
    socket.bind(UDP_PORT).unwrap();

    let mut buf = [0u8; 16];
    loop {
        if let Ok((len, _)) = socket.recv_from(&mut buf).await {
            if len >= 3 && buf[0] == MAGIC {
                signal_drive(buf[1], buf[2]);
                defmt::info!("recv up={} down={}", buf[1], buf[2]);
            }
        }
    }
}
