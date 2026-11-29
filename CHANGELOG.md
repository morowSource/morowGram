# Changelog

## r3.0.2 (Build 3002)

Hotfix release: убран фоновый квадрат под «Все чаты», добавлена обязательная атрибуция upstream‑проектов.

### 🚀 Что нового по сравнению с r3.0.1:
- **Убран фон под «Все чаты»**: `SearchTabsAndFiltersLayout.setBlurredBackground()` больше не устанавливает фон — видна только карточка‑самолёт (`FGMorowPlaneCard`). Clip‑path с закруглениями сохранён.
- **Атрибуция лицензий** (GPL v2):
  - В экране «О приложении» добавлены две записи в разделе Credits:
    - **exteraGram** → [github.com/exteraSquad/exteraGram](https://github.com/exteraSquad/exteraGram)
    - **Finegram** → [github.com/Th3Nekit/Finegram](https://github.com/Th3Nekit/Finegram)
  - В `README.md` добавлена секция «Based on» с таблицей проектов и лицензий.
- **Версия обновлена** во всех местах: заголовок «О приложении», bulletin самолёта → `r3.0.2`.

---

## r3.0.1 (Build 3001)

Major release introducing refined paper-plane developer and user badges with interactive bulletins, default Liquid Glass & Blur toggles, stable gifts rendering, and a sleek single paper plane in the chats header.

### 🚀 What's New compared to r3.0.0:
- **Clean Chat Header (Under "Все чаты")**:
  - Replaced multiple crypto/weather card squares and circles under "Все чаты" with a single sleek morowGram paper plane (`FGMorowPlaneCard`).
  - Restored standard options menu in chat list header.
- **Aerodynamic Rounded Paper-Plane Badges**:
  - Redesigned `MorowBadgeDrawable` with precise cubic bezier curves and rounded corners matching the official morowGram icon.
  - **Developer Badge**: Solid accent circular badge with a centered white aerodynamic paper plane.
  - **User Badge**: Sleek paper plane in accent color.
  - **Fixed Visibility in Chat List (`DialogCell`) & Profile (`ProfileActivity`)**: Ensured badges render reliably across all dialog and profile views without layout clipping.
  - **Interactive Badge Bulletins**: Tapping the badge displays an official popup:
    - On `@morowgram`: *"Это официальный канал morowGram"*
    - On `@meeedow`: *"Создатель morowGram"*
- **Power Saving Defaults (Liquid Glass & Blur)**:
  - Enabled **"Жидкое стекло"** (Liquid Glass) and **"Размытие"** (Blur) by default out of the box in `LiteMode` presets (`FLAG_CHAT_BLUR | FLAG_LIQUID_GLASS`).
- **Profile Gifts Stability**:
  - Reverted dynamic physics coordinates in `ProfileGiftsView` to ensure gifts remain cleanly visible around the avatar without drifting.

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
