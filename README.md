# DevClient

## Stan
Gotowe (kod **jeszcze nieskompilowany**): rdzeń instalacji Vanilla (1.19+), weryfikacja SHA-1,
ochrona przed path traversal, wznawianie po plikach, testy, CI dla Windows i macOS.

Dodane: okno Tauri + React, Java pobierana automatycznie, mody, shadery i resource packi z Modrinth, News z YouTube, karta backmc.fun. Instalator Windows zawiera WebView2.
Brakuje: logowania Microsoft, uruchamiania gry, loaderów, modpacków, backupów, ustawień, konsoli, updatera i języka angielskiego.

Start aplikacji: `npm install`, potem `npm run tauri dev`.

## Uruchomienie (Rust 1.82+)
    cd core
    cargo test
    cargo run --example install -- 1.21.1 ./devclient-data

Granie bez własnego API: „Dodaj do oficjalnego launchera” tworzy profil Fabric z modami DevClienta. Jest też RAM i kopia światów.

## Plan
1. Kompilacja i testy rdzenia.
2. Powłoka Tauri 2 + React: lista wersji, instalacja, pasek postępu.
3. Logowanie Microsoft (device code), tokeny w systemowym magazynie kluczy.
4. Wykrywanie Javy, argumenty JVM, start gry, logi.
5. Fabric i mody z Modrinth, profile wydajności.
6. Modpacki, shadery, resource packi, backupy.
7. Serwery sponsorowane (zdalny JSON), News z YouTube.
8. Forge, NeoForge, Quilt, updater, instalatory.

## Wymagania zewnętrzne
- Logowanie: własna aplikacja w Microsoft Entra (Azure) oraz zgoda Mojang na dostęp do Minecraft API.
- YouTube Data API: własny klucz (nie commituj go).
- Podpisywanie na macOS: płatne konto Apple Developer.
