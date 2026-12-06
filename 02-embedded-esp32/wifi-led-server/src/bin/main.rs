#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]
#![deny(clippy::large_stack_frames)]

use defmt::{error, info, warn};
use embassy_executor::Spawner;
use embassy_net::{Runner, StackResources};
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, signal::Signal};
use embassy_time::{Duration, Timer};
use esp_hal::{
    clock::CpuClock,
    gpio::{Level, Output, OutputConfig},
    rng::Rng,
    timer::timg::TimerGroup,
};
use esp_println as _;
use esp_radio::wifi::{
    sta::StationConfig, AuthenticationMethodConfig, Config as WifiConfig, Interface,
    WifiController,
};
use picoserve::{
    response::{File, Redirect},
    routing::{get_service, post},
    Config as HttpConfig, Router, Server,
};
use static_cell::StaticCell;

#[panic_handler]
fn panic(panic_info: &core::panic::PanicInfo) -> ! {
    error!("{}", panic_info);
    loop {}
}

extern crate alloc;

esp_bootloader_esp_idf::esp_app_desc!();

const SSID: &str = env!("WIFI_SSID");
const PASSWORD: &str = env!("WIFI_PASS");

static LED_SIGNAL: Signal<CriticalSectionRawMutex, ()> = Signal::new();
static STACK_RESOURCES: StaticCell<StackResources<3>> = StaticCell::new();

#[embassy_executor::task]
async fn connection_task(mut controller: WifiController<'static>) {
    info!("Memulai task koneksi Wi-Fi...");
    loop {
        if !controller.is_connected() {
            info!("Menghubungkan ke SSID: {}", SSID);
            match controller.connect_async().await {
                Ok(_) => {
                    info!("Wi-Fi terhubung!");
                    let _ = controller.wait_for_disconnect_async().await;
                    warn!("Koneksi Wi-Fi terputus!");
                }
                Err(e) => {
                    error!("Gagal terhubung ke Wi-Fi: {:?}", e);
                }
            }
        }
        Timer::after(Duration::from_secs(5)).await;
    }
}

#[embassy_executor::task]
async fn net_task(mut runner: Runner<'static, Interface>) {
    runner.run().await
}

#[embassy_executor::task]
async fn led_task(mut led: Output<'static>) {
    loop {
        LED_SIGNAL.wait().await;
        led.toggle();
        info!("LED GPIO2 di-toggle!");
    }
}

#[allow(
    clippy::large_stack_frames,
    reason = "it's not unusual to allocate larger buffers etc. in main"
)]
#[esp_rtos::main]
async fn main(spawner: Spawner) -> ! {
    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

    // Pin internal flash/PSRAM pada modul ESP32-WROOM-32 (jangan dipakai)
    let _gpio6 = peripherals.GPIO6;
    let _gpio7 = peripherals.GPIO7;
    let _gpio8 = peripherals.GPIO8;
    let _gpio9 = peripherals.GPIO9;
    let _gpio10 = peripherals.GPIO10;
    let _gpio11 = peripherals.GPIO11;
    let _gpio16 = peripherals.GPIO16;

    // Alokasi heap untuk Wi-Fi & network buffers
    esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: 98768);

    // Jalankan RTOS scheduler untuk esp-radio & Embassy
    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0, peripherals.FROM_CPU_INTR0);

    // Inisialisasi LED onboard ESP32 di GPIO2
    let led = Output::new(peripherals.GPIO2, Level::Low, OutputConfig::default());
    spawner.spawn(led_task(led).unwrap());

    // Konfigurasi Wi-Fi Station
    let mut wifi_controller =
        esp_radio::wifi::WifiController::new(peripherals.WIFI, Default::default())
            .expect("Gagal inisialisasi Wi-Fi controller");

    let station_config = StationConfig::default()
        .with_ssid(SSID.try_into().expect("SSID tidak valid"))
        .with_authentication(AuthenticationMethodConfig::Wpa2Personal(
            PASSWORD.try_into().expect("Password tidak valid"),
        ));

    wifi_controller
        .set_config(&WifiConfig::Station(station_config))
        .expect("Gagal set konfigurasi Wi-Fi");

    let wifi_interface = Interface::station();

    // Seed RNG 64-bit untuk stack TCP/IP
    let rng = Rng::new();
    let seed = (rng.random() as u64) << 32 | (rng.random() as u64);

    let (stack, runner) = embassy_net::new(
        wifi_interface,
        embassy_net::Config::dhcpv4(Default::default()),
        STACK_RESOURCES.init(StackResources::new()),
        seed,
    );

    spawner.spawn(connection_task(wifi_controller).unwrap());
    spawner.spawn(net_task(runner).unwrap());

    info!("Menunggu link Wi-Fi aktif...");
    stack.wait_link_up().await;

    info!("Menunggu IP address dari DHCP...");
    stack.wait_config_up().await;

    if let Some(cfg) = stack.config_v4() {
        info!("==========================================");
        info!("Server siap! Buka di browser HP/Laptop:");
        info!("http://{}", cfg.address.address());
        info!("==========================================");
    }

    // Konfigurasi HTTP Server picoserve
    let app = Router::new()
        .route("/", get_service(File::html(include_str!("index.html"))))
        .route(
            "/toggle",
            post(|| async {
                LED_SIGNAL.signal(());
                Redirect::to("/")
            }),
        );

    let http_config = HttpConfig::default();
    let mut http_buffer = [0u8; 2048];
    let mut tcp_rx_buffer = [0u8; 1536];
    let mut tcp_tx_buffer = [0u8; 1536];

    Server::new(&app, &http_config, &mut http_buffer)
        .listen_and_serve(0, stack, 80, &mut tcp_rx_buffer, &mut tcp_tx_buffer)
        .await;

    loop {}
}
