# ESP32 Bare-Metal Wi-Fi LED Server (`no_std`)

Implementasi HTTP web server *asynchronous* secara *bare-metal* (`no_std`) di atas mikrokontroler **ESP32 (Xtensa LX6)** menggunakan ekosistem **Rust (`esp-hal` + `embassy` + `picoserve`)** untuk mengontrol LED *onboard* (**GPIO2**) lewat browser di jaringan lokal.

## Arsitektur & Crate Utama

- **`esp-hal` & `esp-radio`**: Hardware Abstraction Layer dan driver radio Wi-Fi level bawah tanpa ESP-IDF/FreeRTOS.
- **`esp-rtos` & `embassy-executor`**: Penjadwal *task* asynchronous (`connection_task`, `net_task`, dan `led_task`).
- **`embassy-net` & `static_cell`**: Stack TCP/IP (`smoltcp`) dengan klien DHCPv4 untuk mendapat alamat IP otomatis.
- **`picoserve`**: HTTP server async ringan untuk halaman antarmuka (`GET /`) dan endpoint kontrol (`POST /toggle`).
- **`embassy-sync`**: Sinkronisasi antar-task memakai `Signal` supaya handler HTTP merespons cepat tanpa memblokir I/O.

## Prasyarat

1. **Hardware**: Board ESP32 klasik (ESP32-WROOM-32 / DevKitC) dengan LED onboard di **GPIO2**, plus jaringan Wi-Fi **2.4 GHz**.

2. **Rust & Xtensa toolchain**:

   ```bash
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   cargo install espup espflash
   espup install
   source "$HOME/export-esp.sh"
   ```

3. **Izin port serial (Linux/Ubuntu)**:

   ```bash
   sudo usermod -aG dialout $USER
   ```

   Logout/login ulang agar grup `dialout` aktif.

## Build & Flash

1. Masuk ke direktori proyek:

   ```bash
   cd 02-embedded-esp32/wifi-led-server
   ```

2. Hubungkan ESP32 via USB, lalu kompilasi dan flash dengan menyisipkan kredensial Wi-Fi lewat *environment variable* saat compile-time:

   ```bash
   WIFI_SSID="NAMA_WIFI_2.4GHZ" WIFI_PASS="PASSWORD_WIFI" cargo run --release
   ```

3. Pantau serial monitor sampai muncul alamat IP dari DHCP:

   ```text
   [INFO ] Server siap! Buka di browser HP/Laptop:
   [INFO ] http://192.168.x.x
   ```

4. Buka alamat IP tersebut dari perangkat yang tersambung ke Wi-Fi yang sama, lalu tekan tombol **Toggle LED GPIO2**.

## Endpoint HTTP

| Method | Path      | Fungsi                                                                 |
| ------ | --------- | ---------------------------------------------------------------------- |
| `GET`  | `/`       | Mengirim halaman antarmuka HTML (`src/bin/index.html`)                 |
| `POST` | `/toggle` | Mengirim sinyal toggle ke GPIO2 lalu redirect (`303`) kembali ke `/`   |

## Catatan Jaringan

- **Band Wi-Fi**: ESP32 klasik hanya mendukung **2.4 GHz**, SSID 5 GHz tidak akan terdeteksi.
- **AP / Client Isolation**: Pada hotspot smartphone, fitur *client isolation* biasanya memblokir akses antar-klien (misalnya laptop ke ESP32). Akses dari browser HP pemancar hotspot, atau pakai router Wi-Fi biasa.
