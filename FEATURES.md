# morowGram Technical Specification & Feature Map

morowGram (`lol.morow.gram`) — кастомный Android-клиент Telegram (база: Telegram v13.2.1 + Finegram + exteraGram) с нативным ядром `libmorow_core.so` на Rust.

---

## 1. Стек и характеристики

| Параметр | Значение |
|---|---|
| **Платформа** | Android (minSdk 26, targetSdk 35), `arm64-v8a` |
| **Языки** | Java 17, Kotlin, Rust (Edition 2021), C++ (NDK), Python 3.11 |
| **Сборка** | Gradle 8.13 + R8 fullMode + Cargo NDK |
| **Лицензия** | GNU GPL v2 or later (Upstream: Finegram, exteraGram, DrKLO/Telegram) |
| **Бинарник** | `libmorow_core.so` (LTO fat, opt-level="z", strip symbols) |

---

## 2. Архитектура ядра Rust (`rust-core/src/`)

| Модуль | Библиотеки/API | Назначение и реализация |
|---|---|---|
| **`net_core`** | `tokio`, `rustls` | DoH (RFC 8484) / DoT (RFC 7858) резолвер, асинхронный TCP/TLS пул, обход DNS-блокировок |
| **`speed_booster`** | `rayon`, `blake3` | Многопоточный параллельный чанкинг файлов, SIMD-хэширование, буст скачивания/отдачи |
| **`fast_markdown`** | zero-alloc парсер | Линейный O(N) парсер форматирования текста (bold, italic, code, spoiler, strikethrough) без JNI-аллокаций |
| **`morow_db` / `search_db`** | `chacha20poly1305` | Локальная зашифрованная KV-база данных (Keystore integration) + полнотекстовый индекс сообщений |
| **`dialog_preloader`** | LRU-кэш, mmap | Предзагрузка диалогов из кэша до старта основного UI-потока |
| **`gfx_blur` / `blurhash_neon`** | ARM NEON intrinsics | Аппаратное размытие RGBA8888 буферов, генерация BlurHash, рендеринг аудио-волноформ |
| **`url_guard`** | `url` | Санитизация ссылок: срез UTM, `fbclid`, `igshid`, `gclid`; детект punycode и APK-фишинга |
| **`plugin_validator`** | `sha2` | Контроль целостности DEX/ZIP плагинов по SHA-256 хэшам перед монтированием |
| **`diag_sanitizer`** | Regex / stream | Маскирование токенов, телефонных номеров, IP и AuthKey перед экспортом логов |
| **`backup_codec`** | `zstd` / stream | Упаковка/распаковка `.morowbackup` (настройки, локальные БД, профили прокси) |

---

## 3. UI & Рендеринг

* **Liquid Glass Engine**:
  * Кастомный пайплайн размытия компонентов через `BlurredBackgroundDrawable` / `gfx_blur`.
  * Затрагивает Action Bar, Bottom Dock, Context Menus, In-app Player.
* **Header ("Все чаты")**:
  * Контейнер `SearchTabsAndFiltersLayout`: фоновый прямоугольник сброшен (`setBackground(null)`), оставлен аппаратный скругленный `clipPath`.
  * Интегрирована одиночная карточка-самолёт `FGMorowPlaneCard` (`FGCardType.MOROW_PLANE`, id=1000).
* **Значки и бейджи (`MorowBadgeDrawable`)**:
  * Векторный рендеринг кривых Безье (Cubic Bezier) с антиалиасингом.
  * Интерактивные буллетины `BulletinFactory`:
    * Канал `@morowgram` → *"Это официальный канал morowGram"*.
    * Автор `@meeedow` → *"Создатель morowGram"*.
* **Папки и навигация**:
  * Переключение режима вкладок: Top Tabs vs Bottom Dock.
  * `FolderCoverView`: отрисовка обложек папок со скруглением радиусов и кешированием битмапов в LRU (8 MB).
* **Темы**:
  * `morowGram Day`, `morowGram Night`, `morowGram AMOLED` (#000000), Android 12+ Monet Engine.

---

## 4. Приватность и модификации протокола

* **Ghost Engine (`AnonymityPreferencesEntry`)**:
  * Перехват `TL_messages_setTyping` → дроп пакетов статуса набора текста / аудио.
  * Перехват `TL_messages_readHistory` → локальное чтение без отсылки ack-статуса прочтения.
  * Stories Ghost: блокировка `TL_stories_readStories`.
  * Белый список чатов с автоматическим выключением Ghost-режима.
* **Message Audit**:
  * Local Anti-Delete: флаг `FLAG_DELETED_LOCAL`, предотвращение удаления из базы данных `MessagesStorage`.
  * Local Edit History: цепочка версий сообщений в `morow_db` с таймстемпами.
* **Hidden Chats (`HiddenPeoplePreferencesEntry`)**:
  * Изоляция диалогов из общего `DialogsActivity`.
  * Автоблокировка по таймауту; авторизация через BiometricPrompt / PIN-код.

---

## 5. Плагин-система и внешние модули

* **Хуки**: LSPlant / ShadowHook (`exteraHook` + `morowHook`).
* **Python Runtime**:
  * Embedded Python 3.11 (`plugins-pysdk`).
  * Доступ к Telegram API через JNI-мост `PythonBridge`.
* **Безопасность плагинов**:
  * Валидация прав манифеста через `plugin_validator` (Rust).
  * Safe Mode: откат загрузки модулей при падении JVM на старте.

---

## 6. Сеть, прокси и гео

* **Xray / Sing-box Core (`libbox.aar`)**:
  * Протоколы: VLESS, Hysteria2, Shadowsocks, Trojan.
  * Поддержка единых подписок по URL (Base64 / JSON-конфиги).
* **Телеграм-прокси**:
  * MTProto c Fake-TLS, SOCKS5, HTTP CONNECT.
* **Геосервисы**:
  * Keyless Google Maps (инъекция темных стилей через JSON-стилизацию тайлов).
  * Встроенные оффлайн/онлайн провайдеры OpenStreetMap и 2GIS.

---

## 7. Чистка кода и зависимостей (Zero Telemetry)

* **Удалены**:
  * `com.google.firebase:firebase-analytics`
  * `com.google.firebase:firebase-crashlytics`
  * `com.google.android.gms:play-services-appindexing`
* **Вырезаны**:
  * Встроенный биллинг/байпас апдейтер Finegram (`FinegramCoreConfig.isStandalonePremiumBuild`).
  * Аналитические User-Agent и рекламные трекеры.

---

## 8. Иерархия настроек (`FGPreferencesEntry`)

```
FGPreferencesEntry (morowGram Settings)
├── MorowLogoHeaderView ("r3.0.2 • lol.morow.gram")
├── GeneralPreferencesEntry (Общие настройки)
├── AppearancePreferencesEntry (Темы, Monet, Liquid Glass)
│   ├── MainTabsPreferencesEntry (Top / Dock)
│   └── FolderCoversPreferencesEntry (Обложки папок)
├── ChatsPreferencesEntry (Заголовки, чат-лист, меню)
├── MessagesPreferencesEntry (Контекстное меню iOS, свайпы)
├── AnonymityPreferencesEntry (Ghost Mode, скрытие онлайна, историй)
├── PrivacyPreferencesEntry (Анти-удаление, история правок, скрытые чаты)
├── NetworkPreferencesEntry (libbox, VLESS, DoH/DoT Rust-резолвер)
├── PluginsPreferencesEntry (Менеджер плагинов, Python SDK)
├── MusicPlayerPreferencesEntry (Кастомный аудио-интерфейс)
├── RustDiagnosticsPreferencesEntry (Тесты и статус libmorow_core.so)
└── AboutPreferencesEntry (Credits: Finegram, exteraGram, Cherrygram)
```
