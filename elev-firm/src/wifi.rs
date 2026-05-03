use embassy_executor::Spawner;
use embassy_net::Stack;
use esp_hal::peripherals::WIFI;
use esp_radio::{
    Controller,
    wifi::{ClientConfig, ModeConfig, WifiController, WifiDevice, WifiMode},
};
use static_cell::StaticCell;

pub async fn init_wifi(
    device: WIFI<'static>,
    spawner: Spawner,
    ssid: &str,
    password: &str,
) -> Stack<'static> {
    static RADIO_INIT: StaticCell<Controller<'static>> = StaticCell::new();

    let radio_init =
        RADIO_INIT.init(esp_radio::init().expect("Failed to initialize Wi-Fi/BLE controller"));

    let (mut wifi_controller, interfaces) =
        esp_radio::wifi::new(radio_init, device, Default::default())
            .expect("Failed to initialize Wi-Fi controller");

    wifi_controller.set_mode(WifiMode::Sta).unwrap();

    wifi_controller
        .set_config(&ModeConfig::Client(
            ClientConfig::default()
                .with_ssid(ssid.into())
                .with_password(password.into()),
        ))
        .expect("Failed to set Wi-Fi configuration");

    wifi_controller
        .start_async()
        .await
        .expect("Failed to start Wi-Fi controller");

    defmt::info!("Connecting to Wi-Fi...");

    wifi_controller.connect().unwrap();

    defmt::info!("Connected to Wi-Fi!");

    let net_config = embassy_net::Config::dhcpv4(Default::default());
    static RESOURCES: StaticCell<embassy_net::StackResources<10>> = StaticCell::new();

    let (stack, runner) = embassy_net::new(
        interfaces.sta,
        net_config,
        RESOURCES.init(embassy_net::StackResources::new()),
        1234,
    );

    defmt::info!("Wi-Fi set.");

    spawner.must_spawn(net_task(runner));
    spawner.must_spawn(reconnect_task(wifi_controller, stack));
    stack.wait_config_up().await;

    defmt::info!("Network is up!");

    stack
}

#[embassy_executor::task]
async fn net_task(mut runner: embassy_net::Runner<'static, WifiDevice<'static>>) -> ! {
    runner.run().await
}

#[embassy_executor::task]
async fn reconnect_task(mut controller: WifiController<'static>, stack: Stack<'static>) -> ! {
    loop {
        embassy_time::Timer::after_millis(5000).await;
        if !stack.is_config_up() {
            defmt::warn!("WiFi link lost, reconnecting...");
            if let Err(e) = controller.connect() {
                defmt::error!("Failed to reconnect Wi-Fi: {:?}", e);
                continue;
            }
            stack.wait_config_up().await;
            defmt::info!("WiFi reconnected");
        }
    }
}
