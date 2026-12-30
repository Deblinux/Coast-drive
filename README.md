# Coast Drive

Gioco di corse arcade in stile *OutRun* scritto in **Rust** con rasterizzatore CPU personalizzato (cielo, mare, asfalto per pixel e sprite scalati con mipmap).

Sviluppato con IA — [www.andrealinux.it](https://www.andrealinux.it)

## Caratteristiche

- **50 tappe** suddivise in 10 settori da 5 livelli con scenari e condizioni meteo variabili (spiaggia, deserto, canyon, neve, temporale, alba, tramonto, notte).
- **Rasterizzatore CPU** senza dipendenze GPU pesanti, con ombre proiettate morbide, nebbia/atmosfera per tema, riflessi su asfalto bagnato e vignette.
- **Tre livelli di difficoltà**: `NORMALE`, `DIFFICILE`, `HARDCORE`, con bilanciamento progressivo dei tempi, traffico, forza centrifuga e penalità.
- **Fisica e gameplay arcade**: cambio automatico o manuale (con bonus accelerazione e punteggio), scia/slipstream con turbo, collisioni con traffico/guardrail/ostacoli e tetto al tempo residuo tra i checkpoint.
- **Salvataggio locale** dei progressi, della difficoltà e della qualità video in `~/.config/coast-drive/`.

## Requisiti e compilazione

Assicurati di avere **Rust** e **Cargo** installati:

```bash
cargo build --release --offline
