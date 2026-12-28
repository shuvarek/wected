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
- zawsze widoczne kontrolki koloru dla nowych figur oraz synchronizacja z zaznaczoną figurą,
- usuwanie wybranych obiektów,
- powiększanie, pomniejszanie i przesuwanie widoku środkowym przyciskiem myszy.

Edytowalne są podstawowe elementy `rect`, `ellipse`, `line`, `path`, `polygon` i `polyline`. Inne elementy XML są zachowywane podczas zapisu, ale nie są edytowalne w tym MVP. Pełna obsługa zaawansowanych stylów, tekstu i obrazów rastrowych nie jest celem tego wydania.

Eksport do PNG/JPEG zostanie dodany w kolejnych iteracjach.

## Kontrole

```bash
cargo test
cargo clippy --all-targets -- -D warnings
```

## Plik dla Fedory

Workflow **CI** buduje wersję release w kontenerze Fedora 42 dla architektury x86_64. Po zakończeniu pracy można pobrać artifact **`wected-linux-x86_64-fedora`** z zakładki **Actions** konkretnego uruchomienia workflow. Artifact zawiera:

- `wected-linux-x86_64-fedora` — surowy plik wykonywalny,
- `wected-linux-x86_64-fedora.tar.gz` — archiwum z tym samym plikiem i zachowanym bitem wykonywalności.
