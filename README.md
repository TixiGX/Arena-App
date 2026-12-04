# Arena Unofficially (FOSS Client)

Client multipiattaforma indipendente, libero e open source scritto in **Rust** (`eframe`/`egui`) per interagire in modo lecito e trasparente con le API ufficiali di **Arena.ai**.

> **Disclaimer**: Questo progetto è un client FOSS indipendente. **Non è affiliato, sponsorizzato né approvato da Arena Intelligence, Inc. (Arena.ai).**

## Funzionalità supportate
- **Chat e modelli via API ufficiale** (`https://api.arena.ai/v1/models`, `POST /v1/chat/completions`) con chiave API personale.
- **Classifiche pubbliche e portale chiavi**: apertura sicura nel browser di sistema (nessuno scraping, nel rispetto dei Termini d'Uso).
- **Cronologia, preferiti ed export/import JSON**: salvati esclusivamente in locale.
- **Sicurezza e Privacy**: nessuna telemetria, archiviazione chiave API nel portachiavi nativo (`keyring`), informativa esplicita prima dell'invio dei prompt, cancellazione completa dei dati locali.
- **Accessibilità e i18n**: supporto AccessKit, alto contrasto, movimento ridotto, testo ridimensionabile, italiano e inglese.

## Build e verifica per piattaforma

### Linux / Windows / macOS
```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p arena-app
```

### Android (richiede Android NDK + `cargo-ndk`)
```bash
cargo ndk -t arm64-v8a -o android/app/src/main/jniLibs build --release -p arena-app
```
*(Richiede wrapper Gradle / `android-activity` per impacchettare APK/AAB).*

### iOS (richiede macOS + Xcode)
```bash
rustup target add aarch64-apple-ios
cargo build --release --target aarch64-apple-ios -p arena-app
```
*(Richiede progetto Xcode per bundle `.ipa` e firma digitale).*
