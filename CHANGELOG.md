# Changelog

## r3.0.1 (Build 3001)

Major release introducing Rust-powered floating liquid glass gifts physics, sleek aerodynamic paper-plane badges with interactive bulletins, default Liquid Glass & Blur toggles, and clean chat header menu.

### 🚀 What's New compared to r3.0.0:
- **Rust Floating Liquid Glass Gifts Engine (`gift_physics.rs`)**:
  - High-performance, zero-allocation physics simulation in native Rust (`rust-core`) with **147 passing unit tests**.
  - **Fluid Orbital Dynamics**: Smooth harmonic zero-gravity orbital floating oscillation and hydrodynamic tilt for continuous 120 FPS animation around the profile avatar.
  - **Interactive Spring Zoom**: 2nd order underdamped spring-mass-damper system providing organic scaling and bounce when touching gifts.
  - **Optical Refraction Generator**: Dynamically computes liquid glass surface curvature normals, thickness, and refraction intensity.
  - Integrated with `ProfileGiftsView` and `ProfileActivity` via zero-copy JNI bridge (`MorowRustBridge.simulateGifts`).
- **Power Saving Defaults (Liquid Glass & Blur)**:
  - Enabled **"Жидкое стекло"** (Liquid Glass) and **"Размытие"** (Blur) by default out of the box in `LiteMode` presets (`FLAG_CHAT_BLUR | FLAG_LIQUID_GLASS`).
- **Aerodynamic Rounded Paper-Plane Badges**:
  - Redesigned `MorowBadgeDrawable` using precise vector cubic bezier curves with rounded corners matching the official morowGram icon.
  - **Fixed Chat List & Profile Visibility**: Resolved issues where badges were omitted for `@meeedow` and channel `@morowgram`.
  - **Interactive Badge Bulletins**: Tapping the plane badge in chat header or profile displays an official bottom bulletin:
    - On `@morowgram`: *"Это официальный канал morowGram"*
    - On `@meeedow`: *"Создатель morowGram"*
- **Refined Chat Header Menu**:
  - Replaced the top header menu button with a single sleek morowGram paper plane icon (`msg_morow_plane.xml`).
  - Disabled extraneous card squares from the top header by default for a clean, minimalist UI.

---

## r3.0.0 (Build 3000)

Major architectural release rewriting core performance systems in Rust, fixing badge rendering, and purging legacy Finegram remnants.

### 🚀 What's New compared to r2.0.4:
- **Rust Core Evolution (143 unit tests)**:
  - **`fast_markdown`**: Zero-allocation single-pass formatting parser (bold, italic, code, spoiler, strikethrough, links) for 120 FPS message scroll performance.
  - **`morow_db`**: Fast, crash-safe, append-only binary Key-Value database store with CRC-32 integrity and auto-compaction for plugin state and local cache.
  - **`dialog_preloader`**: Compact binary serialization & mmap cache for dialog items ensuring instant (0ms delay) cold start of the chats list.
  - **`blurhash_neon`**: Accelerated two-pass sliding box-blur, WCAG desaturation, and divisionless alpha premultiplication.
- **Morow Badges — Paper Planes**:
  - Replaced plain text arrow glyphs with genuine **paper-plane badges** matching the morowGram brand identity.
  - **Developer Badge**: Paper plane enclosed in a badge circle for official developers (`@meeedow`, `@morowgram`).
  - **User Badge**: Paper plane badge without circle for morowGram users.
  - **Direct Canvas Integration**: Implemented native Canvas slot reservation in `DialogCell` (chat list) and `ChatMessageCell` (group messages) so badges never get clipped, hidden, or overwritten by layout text.
- **Deep Clean & Finegram Purge**:
  - Purged remaining dead Finegram updater/bypass remnants, stub classes, and legacy hashes.
  - Replaced all remaining user-facing string literals, User-Agents, video watermark, and session identifiers with `morowGram`.
  - Bottom dock (`bottomTabsWithDrawer`) is now enabled by default out of the box.

---

## r2.0.4 (Build 2004)
- **Rust Core Expansion**: Added 10 Rust modules (`url_guard`, `badge_engine`, `backup_codec`, `settings_index`, `text_format`, `color_engine`, `media_cache`, `net_booster`, `plugin_validator`, `diag_sanitizer`) with 102 unit tests.
- **JNI Bridge**: Exposed clean JNI bindings via `MorowRustBridge.kt` with resilient JVM fallbacks.
- **Branding & Links**: Updated dev chat link to `t.me/morowchat`, plugin store to `@zeroflexxplugins`, website to `morow.lol`.
