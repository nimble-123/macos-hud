---
status: akzeptiert
datum: 2026-12-23
---

# Gemeinsame Anzeigeregeln in hud-display

TUI und App zeigen dieselben Zeilen, Statuswerte und Zahlen. Die Regeln dafür liegen einmal in der Crate `hud-display`, von der `hud-tui` und `hud-gui` abhängen. Das präzisiert ADR 0012: Je Oberfläche gibt es weiter eigene Texte, Farben, Tasten, Dialoge und ein eigenes `Model`, aber nicht mehr eigene Regeln darüber, was angezeigt wird. Dafür wirkt eine Änderung an diesen Regeln immer auf beide Oberflächen, und eine bewusste Abweichung braucht einen Parameter statt einer Kopie.

## Betrachtete Optionen

- Regeln je Oberfläche behalten: beide Crates bleiben unabhängig, aber jede Änderung muss zweimal gemacht werden, und Abweichungen fallen erst beim Vergleichen der Oberflächen auf.
- Regeln in `hud-application` aufnehmen: keine weitere Crate, aber die Schicht der Use Cases bekäme Zahlenformate, Sortierung und Auswahl einer Liste.
- Ein gemeinsames `Model` samt `update` für beide Oberflächen: am wenigsten Code, aber Fokus, Blättern, Maus und Dialoge funktionieren im Terminal und im Fenster verschieden.

## Konsequenzen

- `hud-display` kennt weder Ratatui noch GPUI, keine Texte und keine Farben. Es liefert Werte wie `Status`, die jede Oberfläche selbst benennt und einfärbt.
- Tests dieser Regeln stehen einmal in `hud-display`, die Oberflächen prüfen nur noch ihre Bedienung und Darstellung.
