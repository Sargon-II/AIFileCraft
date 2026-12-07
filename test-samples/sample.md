# StarGate Reader: Тест Markdown

Проверка **кириллицы**, таблиц, формул KaTeX и диаграмм Mermaid в оффлайне.

## Формула и таблица
Энергия фотона: $E = h\nu = \frac{hc}{\lambda}$, а в блоке:

$$\int_0^1 x^2 \, dx = \frac{1}{3}$$

| Формат | Движок | Редактирование |
| --- | --- | --- |
| PDF / DjVu | Тайлы + лупа | Поиск / закладки |
| MD / LaTeX | Rust + KaTeX | Live-превью |

## Схема Mermaid
```mermaid
flowchart LR
  File[Файл] --> Rust[Rust Core]
  Rust --> UI[Compose UI]
```
