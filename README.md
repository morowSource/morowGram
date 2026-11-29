<p align="center">
  <img src=".github/assets/morowgram-cover.svg" alt="morowGram" width="100%" />
</p>

<h1 align="center">morowGram</h1>

<p align="center">
  <strong>Production Android Telegram client</strong> combining Finegram's Material 3 / Glass UI, exteraGram's Python plugin engine, and a native Rust NDK core (<code>libmorow_core.so</code>).
</p>

<p align="center">
  <code>lol.morow.gram</code> • <code>minSdk 26</code> • <code>targetSdk 35</code> • <code>arm64-v8a</code> • <code>Java 17 / Kotlin + C++ + Rust + Python 3.11</code>
</p>

---

<p align="center">
  <img src=".github/assets/morowgram-arch.svg" alt="morowGram Architecture" width="100%" />
</p>

## Key Features

- **Signature Blue UI & Themes:** `morowGram Day`, `morowGram Night`, `morowGram AMOLED`, adaptive blue launcher icon, glass header, Material 3 switches, bottom folders, folder covers, iOS-style message context menu, and optional Monet toggle.
- **Privacy & Messaging:** Ghost Mode with exclusions, Anti-Delete & Edit History, Hidden Chats with PIN/biometrics, Invisible Ink, Time Capsule, quote editor, no-Premium translators, and anti-phishing link/APK warnings.
- **Rust NDK Core (`rust-core/` → `libmorow_core.so`):**
  - `net_core` — DoH/DoT wire-query builder & Tokio multi-threaded runtime
  - `speed_booster` — Rayon-accelerated parallel chunk hashing & download/upload boost profiles
  - `text_engine` — UTM/fbclid/igshid tracker stripping & punycode/APK phishing inspection
  - `search_db` — ChaCha20-Poly1305 + Android Keystore encryption, FTS index, and `.morowbackup`
  - `gfx_blur` — Zero-copy `ByteBuffer` RGBA8888 blur & waveform downsampling
  - `tile_cache_verify` — SHA-256 plugin verification & OSM/2GIS tile cache
- **Plugin System:** `exteraHook` / `plugins-pysdk` + `morowHook`, `hook-core` / `lsplant` / `shadowhook`, Safe Mode, permission audit, and Rust SHA-256 verification.
- **User Proxies & Maps:** `libbox.aar` (VLESS, Hysteria2, Shadowsocks, Trojan), MTProto/SOCKS5/HTTP, URL subscriptions, Keyless Google Maps (dark theme), and OSM/2GIS.
- **Zero Telemetry & Zero Built-in Bypasses:** Firebase Analytics/Crashlytics/AppIndexing and Finegram's built-in bypass/updater are completely removed.

## Building

Secrets (`TELEGRAM_API_ID`, `TELEGRAM_API_HASH`, and release keystore credentials) are read from environment variables or gitignored `private.properties` and are **never** committed to the repository.

```bash
export TELEGRAM_API_ID=your_api_id
export TELEGRAM_API_HASH=your_api_hash
export KEYSTORE_PATH=/path/to/morowgram-release.jks
export KEYSTORE_PASSWORD=your_keystore_password
export KEY_ALIAS=morowgram
export KEY_PASSWORD=your_key_password

./scripts/build_morowgram.sh assembleFullRelease
```

Low-RAM / Termux profile (`-Xmx4g --max-workers=2`) is automatically enabled on systems with `<= 16 GB` RAM.

## Based on

morowGram is built on top of the following open-source projects. We are grateful to their authors and fully comply with their GPL v2 licenses:

| Project | Repository | License |
|---------|-----------|---------|
| **Finegram** | [Th3Nekit/Finegram](https://github.com/Th3Nekit/Finegram) | GNU GPL v2 or later |
| **exteraGram** | [exteraSquad/exteraGram](https://github.com/exteraSquad/exteraGram) | GNU GPL v2 or later |
| **Telegram for Android** | [DrKLO/Telegram](https://github.com/DrKLO/Telegram) | GNU GPL v2 or later |

Modifications made in morowGram are described in [CHANGELOG.md](CHANGELOG.md) and tracked in git history. Source code is available at the repository above.

## License

Licensed under **GNU GPL v2 or later** (see [LICENSE](LICENSE), [LICENSE.telegram-gpl2](LICENSE.telegram-gpl2), [LICENSE.PluginManager](LICENSE.PluginManager), and [NOTICE](NOTICE)).
