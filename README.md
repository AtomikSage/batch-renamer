# Batch Renamer

Batch file renaming by pattern with preview. Web interface on localhost, pure Python with no dependencies.

## Features
- pattern with placeholders: `{name}` (old name), `{n}` / `{n3}` (number, zero-padded 001), `{date}` (file date), `{ext}` (extension);
- substring replacement in the name (e.g. space → `_`), filter by extensions;
- old → new preview before applying; collision protection (two-pass rename);
- **auto-shutdown**: close the tab and the process exits after ~15 seconds.

## Run
`Запуск.bat` or double-click `batch_renamer.py` → http://localhost:5031.

---

# Batch Renamer

Массовое переименование файлов по шаблону с предпросмотром. Веб-интерфейс на localhost, чистый Python без зависимостей.

## Возможности
- шаблон с плейсхолдерами: `{name}` (старое имя), `{n}` / `{n3}` (номер, номер 001), `{date}` (дата файла), `{ext}` (расширение);
- замена подстроки в имени (например, пробел → `_`), фильтр по расширениям;
- предпросмотр старое → новое до применения; защита от коллизий (переименование в два прохода);
- **автовыключение**: закрыли вкладку — процесс завершается через ~15 секунд.

## Запуск
`Запуск.bat` или двойной клик по `batch_renamer.py` → http://localhost:5031.