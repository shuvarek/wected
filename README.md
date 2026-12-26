# Wected

Prosty, samodzielny edytor SVG napisany w Rustcie z interfejsem desktopowym.

## Uruchomienie

```bash
cargo run
```

W górnym panelu podaj ścieżkę istniejącego pliku SVG i kliknij **Otwórz**. Zmiany zapiszesz przyciskiem **Zapisz**.

## Funkcje MVP

- otwieranie i zapisywanie istniejących plików SVG,
- podgląd renderowany przez `resvg`,
- wybieranie i przesuwanie obiektów, również wewnątrz grup z transformacjami,
- dodawanie prostokątów, elips, linii i odręcznych ścieżek,
- zmiana wypełnienia, obrysu i grubości obrysu,
- usuwanie wybranych obiektów,
- powiększanie, pomniejszanie i przesuwanie widoku środkowym przyciskiem myszy.

Edytowalne są podstawowe elementy `rect`, `ellipse`, `line`, `path`, `polygon` i `polyline`. Inne elementy XML są zachowywane podczas zapisu, ale nie są edytowalne w tym MVP. Pełna obsługa zaawansowanych stylów, tekstu i obrazów rastrowych nie jest celem tego wydania.

Eksport do PNG/JPEG zostanie dodany w kolejnych iteracjach.

## Kontrole

```bash
cargo test
cargo clippy --all-targets -- -D warnings
```
