Konteks Proyek:
Ini adalah game horor atmosferik 3D berbahasa Indonesia berjudul "WONO PETENG — Chapter 1: Pos Sektor IV" yang dibuat menggunakan Rust dan Bevy 0.15.3 (`src/lib.rs` sebagai target `cdylib`/`rlib` dengan `#[bevy_main]` dan `src/main.rs` sebagai entry point desktop).

- Alur Pengembangan & Build (Wajib Dipatuhi):
  - **Environment Lokal (macOS):** Hanya digunakan untuk coding dan testing desktop via `cargo check` atau `cargo run`. **DILARANG** menyarankan atau menjalankan instalasi Android Studio, Android SDK, NDK, `rustup target add` untuk Android, maupun perintah `cargo apk` di terminal lokal karena keterbatasan storage.
  - **Build Android (ARM64):** Seluruh proses kompilasi, bundling aset, dan signing APK dilakukan **eksklusif di cloud melalui GitHub Actions** (`.github/workflows/build-apk.yml`).
- Struktur plugin utama: `ProceduralTexturesPlugin`, `WorldCh1Plugin`, `PlayerPlugin`, dan `PhonePlugin`.
- State utama: `GamePhase` dan `MissionState`.
- Aturan teknis wajib:
  1. Gunakan API Bevy 0.15.3 yang valid (`Camera3d`, `Mesh3d`, `MeshMaterial3d`, `PointLight`, `SpotLight`, `DirectionalLight`, `AudioPlayer`, `PlaybackSettings`). Jangan gunakan `PbrBundle` atau `Camera3dBundle` yang deprecated.
  2. Pastikan setiap perubahan kode tetap siap kompilasi untuk Android saat di-push ke GitHub: pasang `Msaa::Off` pada kamera, pisahkan logika kursor/keyboard (`#[cfg(not(target_os = "android"))]`) dengan kontrol sentuh (`#[cfg(target_os = "android")]`), dan gunakan path aset relatif dengan slash standar (`"audio/..."`, `"models/..."`).
  3. Pertahankan struktur kode yang modular, bersih, dan hindari `.unwrap()` yang berisiko menyebabkan *panic* saat *runtime*.