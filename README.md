# Batch Renamer

Batch file renaming by pattern with preview. Web interface on localhost.

**Two implementations:** Python (`python/`) and a Rust single-exe with no dependencies (`rust/`, see Releases).

## Features
- pattern with placeholders: `{name}` (old name), `{n}` / `{n3}` (number, zero-padded 001), `{date}` (file date), `{ext}` (extension);
- substring replacement in the name (e.g. space → `_`), filter by extensions;
- old → new preview before applying; collision protection (two-pass rename);
- **auto-shutdown**: close the tab and the process exits after ~15 seconds;
- the Rust version adds folder selection via the "Browse" button (standard Windows dialog) and runs with no console window.

## Run
- **Python**: `Запуск.bat` or double-click `python/batch_renamer.py` → http://localhost:5031 (pure Python, no dependencies).
- **Rust**: download `batch_renamer.exe` from Releases and double-click it → http://localhost:5034.

## Build (Rust)
```powershell
cd rust
cargo build --release --target x86_64-pc-windows-gnu
```

---

# Batch Renamer

Массовое переименование файлов по шаблону с предпросмотром. Веб-интерфейс на localhost.

**Две реализации:** Python (`python/`) и Rust — один `.exe` без зависимостей (`rust/`, см. Releases).

## Возможности
- шаблон с плейсхолдерами: `{name}` (старое имя), `{n}` / `{n3}` (номер, номер 001), `{date}` (дата файла), `{ext}` (расширение);
- замена подстроки в имени (например, пробел → `_`), фильтр по расширениям;
- предпросмотр старое → новое до применения; защита от коллизий (переименование в два прохода);
- **автовыключение**: закрыли вкладку — процесс завершается через ~15 секунд;
- Rust-версия дополнительно: выбор папки кнопкой «Обзор» (стандартный диалог Windows), работа без консоли.

## Запуск
- **Python**: `Запуск.bat` или двойной клик по `python/batch_renamer.py` → http://localhost:5031 (чистый Python, без зависимостей).
- **Rust**: скачайте `batch_renamer.exe` из Releases и запустите → http://localhost:5034.

## Сборка (Rust)
```powershell
cd rust
cargo build --release --target x86_64-pc-windows-gnu
```
