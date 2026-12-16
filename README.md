# Kestrel

Терминальный ИИ-ассистент для работы с кодом. Общается с LLM через Groq (OpenAI-совместимый API), читает и правит файлы проекта, выполняет команды с подтверждением.

## Установка

### Rust

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

### Node (для плагинов-скриптов)

Node 20+. Установите с https://nodejs.org или через nvm.

### Клонирование и сборка

```sh
git clone https://github.com/alahakbar1120-beep/kestrel.git kestrel
cd kestrel
cargo build
```

### Ключ Groq

Получите ключ на https://console.groq.com/keys. Задайте переменную окружения или введите при первом запуске:

```sh
export GROQ_API_KEY=gsk_...
```

Ключ сохраняется в `~/.config/kestrel/config.toml` с правами 0600.

## Запуск

```sh
cargo run
```

Флаги: `--theme dark|light`.

## Команды

- `/help` — справка
- `/model` — список моделей; `/model <id>` — выбрать
- `/key` — подсказка по ключу
- `/clear` — очистить историю
- `/compact` — сжать историю
- `/cwd [путь]` — папка проекта
- `/exit` — выход

Также: `?` справка, `Esc` прервать, `Ctrl+D` выход. `/` открывает список команд с фильтрацией.

## Плагины-скрипты

Файлы в `scripts/*.ts` с заголовком:

```ts
// @tool name: format-diff
// @description: Formats git diff output
```

регистрируются автоматически и вызываются моделью как инструменты. Запуск через `node --experimental-strip-types`, обмен JSON через stdin/stdout.

## Android (Termux)

1. Установите Termux из F-Droid (не из Play Store).
2. В Termux:

```sh
pkg update && pkg upgrade
pkg install rust nodejs git
```

3. Склонируйте проект и соберите:

```sh
git clone https://github.com/alahakbar1120-beep/kestrel.git kestrel
cd kestrel
cargo build --release
```

4. Запуск:

```sh
./target/release/kestrel
```

При первом запуске введите ключ Groq. Интерфейс адаптируется к ширине экрана (60 колонок).

## Проверки

```sh
cargo test
cargo clippy
npx tsc --noEmit
```
