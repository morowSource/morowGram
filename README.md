# morowGram

**morowGram** — независимый клиент Telegram для Android на базе открытого Telegram Web A (Teact + GramJS), с собственным брендингом, темами, иконками и расширенными локальными настройками.

- GitHub: [morowSource/morowGram](https://github.com/morowSource/morowGram)
- Telegram: [t.me/morowgram](https://t.me/morowgram)
- Лицензия: GPL-3.0-or-later

## Возможности morowGram

Раздел **«Настройки morowGram»** доступен в основных настройках приложения:

- 10 встроенных цветовых тем, редактор собственных тем, импорт и экспорт тем;
- смена иконки приложения: 30+ цветовых вариантов официального логотипа Telegram для Android launcher и favicon для веба;
- **Локальный ТГ Премиум** — клиентские премиум-возможности без серверной подмены;
- **Нечитайка сообщений** — защита чатов от автопометки «прочитано», задержка read receipts, ручная отметка непрочитанным;
- **Хранение удалённых сообщений** — локальный архив удалённых и изменённых сообщений (IndexedDB);
- 30+ рабочих функций: скрытие рекламы, очистка tracking-ссылок, блокировка трекерных доменов, подтверждение внешних ссылок, автоочистка вставленного текста, компактный режим, квадратные аватарки, скрытие аватарок/онлайна/историй/бейджей/папок, моноширинный шрифт, подчёркивание ссылок, размытие медиа и др.;
- инструменты: очистка текста, проверка ссылок на фишинг, разбор прокси-ссылок, генератор паролей, Base64/URL-кодек, UUID, диагностика, экспорт/импорт и сброс настроек;
- экран **«О приложении»** с иконкой morowGram, ссылками на GitHub и Telegram-канал.

## Android-сборка

Основная сборка — в **GitHub Actions**: workflow `Android build` (`.github/workflows/android-build.yml`). Собранный APK для `arm64-v8a` публикуется в GitHub Release с тегом `v<версия из package.json>` (тег можно задать вручную при запуске workflow). В репозитории также оставлен `.circleci/config.yml` как альтернативный конфиг для CircleCI.

Секреты репозитория (Settings → Secrets and variables → Actions):

- `TELEGRAM_API_ID`, `TELEGRAM_API_HASH` — обязательные;
- `KEYSTORE_BASE64`, `KEYSTORE_PASSWORD`, `KEY_ALIAS`, `KEY_PASSWORD` — опционально. Если keystore не задан или не подходит, сборка подписывается временным ключом.

Перед сборкой при необходимости очистите кэш раннеров вручную через workflow `Clear Actions caches` (`.github/workflows/clear-caches.yml`).

Параметры приложения: package id `lol.morow.gram`, product name `morowGram`, `minSdk 26`, ABI `arm64-v8a`. Артефакт: `morowgram-arm64.apk`.

## Локальная разработка веб-части

```sh
cp .env.example .env
# заполнить TELEGRAM_API_ID и TELEGRAM_API_HASH в .env
npm i
npm run dev
```

Файл `.env` не коммитится. Секреты для сборки передаются через окружение CI (GitHub Actions / CircleCI).

## Основа проекта

Проект является форком [Telegram Web A](https://github.com/Ajaxy/telegram-tt) (Teact, GramJS, Tiptap, TON и др.). Оригинальные лицензии и уведомления сохранены в репозитории.
