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
- górny pasek do edycji X, Y, szerokości i wysokości zaznaczonej figury,
- automatyczne zaznaczanie nowo utworzonej figury bez wyłączania narzędzia rysowania,
- przenoszenie zaznaczonego elementu wyżej, niżej, na górę lub na dół kolejności SVG,
- dodawanie prostokątów, elips, linii i odręcznych ścieżek,
- zmiana wypełnienia, obrysu i grubości obrysu,
- zawsze widoczne kontrolki koloru dla nowych figur oraz synchronizacja z zaznaczoną figurą,
- usuwanie wybranych obiektów,
- powiększanie, pomniejszanie i przesuwanie widoku środkowym przyciskiem myszy.

Edytowalne są podstawowe elementy `rect`, `ellipse`, `line`, `path`, `polygon` i `polyline`. Inne elementy XML są zachowywane podczas zapisu, ale nie są edytowalne w tym MVP. Pełna obsługa zaawansowanych stylów, tekstu i obrazów rastrowych nie jest celem tego wydania.

Kolejność elementów w SVG określa widoczność: późniejsze elementy są rysowane wyżej. Przyciski warstw zmieniają tę kolejność bez dodawania numeracji, metadanych lub grup. Działają w ramach tego samego rodzica XML, więc dla elementów zagnieżdżonych w grupach zmieniają kolejność wewnątrz tej grupy.

Eksport do PNG/JPEG zostanie dodany w kolejnych iteracjach.

## Kontrole

```bash
cargo test
cargo clippy --all-targets -- -D warnings
```

## Node.js

Aplikacja nie wymaga Node.js do samego uruchomienia ani do builda Fedory. Osobne zadanie CI sprawdza najnowszą stabilną wersję LTS Node wskazaną przez `.nvmrc` na Ubuntu.

## Plik dla Fedory

Workflow **CI** buduje wersję release w kontenerze Fedora 42 dla architektury x86_64. Po zakończeniu pracy można pobrać artifact **`wected-linux-x86_64-fedora`** z zakładki **Actions** konkretnego uruchomienia workflow. Artifact zawiera tylko surowy plik wykonywalny **`wected-linux-x86_64-fedora`**, bez archiwum `tar.gz`.
