---
status: akzeptiert
datum: 2026-12-23
---

# GPUI für die macOS-App neben der TUI

hud bekommt neben der TUI eine native Fenster-App auf Basis von GPUI. Beide Oberflächen laufen gleichberechtigt auf demselben Kern: Agents, Permits, Config, Datenbank und Protokoll sind identisch, der gemeinsame Start liegt in `hud-runtime`. GPUI ist Rust ohne Webview und passt zum vorhandenen Modell aus reinem `update`, Befehlen und Ereignissen (ADR 0004); dafür nimmt hud eine junge Abhängigkeit mit großem Abhängigkeitsbaum in Kauf.

## Betrachtete Optionen

- Tauri oder ein anderes Webview: zweite Sprache und zweite Laufzeit für dieselbe Oberfläche, Kommandos müssten über eine serialisierte Brücke.
- SwiftUI über FFI: am nächsten an macOS, aber eine zweite Sprache, ein zweites Build-System und eine von Hand gepflegte C-Schnittstelle.
- Die TUI durch die App ersetzen: weniger Code, aber hud verliert die Bedienung im Terminal und über SSH.

## Konsequenzen

- GPUI belegt den Haupt-Thread, die Agents laufen in einer eigenen Tokio-Runtime. Fenster und Agents sprechen nur über begrenzte Kanäle miteinander.
- GPUI bleibt auf `hud-gui` und `hud-app` beschränkt. Ein Wechsel der Oberfläche berührt keine andere Schicht.
- Zustandslogik und Texte gibt es je Oberfläche: `hud-gui` hängt nicht von `hud-tui` ab, damit die App weder Ratatui noch Terminal-Bezüge erbt.
