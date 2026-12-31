# Depesche

Ein E-Mail-Programm für Windows: mehrere Postfächer über IMAP, Unterhaltungen, Labels, Signaturen, hell und dunkel. Die
Nachrichten liegen verschlüsselt auf dem eigenen Computer (SQLCipher). Der Schlüssel dazu und die Passwörter liegen in der
Windows-Anmeldeinformationsverwaltung.

## Installieren

`Depesche-Setup-<Version>.exe` öffnen. Der Installer ist nicht signiert, deshalb warnt Windows beim ersten Start:
„Weitere Informationen“ und dann „Trotzdem ausführen“. Entfernt wird Depesche in den Windows-Einstellungen unter „Apps“.

Unter „Ändern“ lässt sich ein anderer Ordner wählen; Depesche kommt dort in einen Unterordner `Depesche`. Wird bei einem
Update ein neuer Ordner gewählt, zieht die App um, Konten und Nachrichten bleiben.

## Aufbau

Tauri 2, Rust, React und Tailwind, nach der hexagonalen Architektur. Abhängigkeiten zeigen nur nach innen.

| Ordner | Inhalt |
| --- | --- |
| `crates/domain` | Konten, Nachrichten, Ordner, Unterhaltungen: Regeln ohne Technik |
| `crates/application` | Anwendungsfälle und die Schnittstellen, die sie brauchen (`ports.rs`) |
| `crates/adapters` | IMAP, SMTP, MIME, SQLite, Anmeldeinformationen |
| `apps/desktop` | Das Programm: Fenster, Infobereich, Befehle für die Oberfläche |
| `apps/setup` | Das Fenster zum Installieren und Entfernen |
| `ui` | Die Oberfläche |

## Entwickeln

Gebraucht werden Node 24, pnpm und Rust. Entwickelt wird in WSL, die App läuft dabei unter Windows; was dafür einmal
einzurichten ist, steht in `scripts/dev-windows.mjs`.

| Befehl | Wirkung |
| --- | --- |
| `pnpm dev` | startet die App und lädt Änderungen nach |
| `pnpm mailserver` | startet einen Mailserver mit erfundenen Postfächern (Docker) |
| `pnpm types` | erzeugt die TypeScript-Typen aus Rust |
| `pnpm installer` | baut den Installer nach `target/installer` |
| `cargo test -p depesche-domain -p depesche-application -p depesche-adapters` | führt die Tests aus |

GitHub prüft und baut jeden Stand von `main`; der Installer hängt am jeweiligen Lauf. Für eine neue Version die Nummer in
`Cargo.toml` erhöhen, in `CHANGELOG.md` einen Abschnitt dafür schreiben und einen Tag wie `v0.2.0` hochladen. Dann steht der
Installer mit diesem Abschnitt unter „Releases“.
