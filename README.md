# Depesche

Ein E-Mail-Programm für Windows. Ich habe es für mich gebaut, weil ich zu geizig war, ein fertiges zu kaufen. Gerechnet hat
sich das vermutlich nicht.

![Posteingang mit geöffneter Unterhaltung](docs/posteingang-hell.png)

> [!WARNING]
> **Nicht für den produktiven Einsatz. Benutzung ausdrücklich auf eigene Gefahr.**
>
> Depesche ist ein privates Projekt für genau einen Benutzer: mich. Es kann Fehler haben, die Mails verlieren, löschen oder
> falsch verschicken, auch auf dem Server. Es gibt keine Gewähr, keinen Support und keine Zusage, dass Fehler behoben werden
> oder es weitergeht. Wer es trotzdem benutzt, sollte ein Backup seiner Mails haben.

Der Code ist zu 100 % mit KI entstanden. Ich habe gesagt, was ich haben will, und ausprobiert, ob es das tut. Ein Mensch hat
ihn nicht Zeile für Zeile geprüft. Wer damit etwas vorhat, sollte das nachholen.

## Was es kann

- mehrere Postfächer über IMAP und SMTP, auch zusammen in einem Posteingang
- Unterhaltungen, Labels, Signaturen, Entwürfe, Anhänge
- suchen und lesen ohne Internet, in dem, was schon geladen ist
- externe Bilder erst nach Nachfrage
- neue Versionen finden und nach Zustimmung installieren
- helles und dunkles Design, Tastenkürzel (F1 zeigt sie)

![Nachricht schreiben](docs/schreiben.png)

![Posteingang im dunklen Design](docs/posteingang-dunkel.png)

Die Nachrichten liegen verschlüsselt auf dem eigenen Computer (SQLCipher). Der Schlüssel dazu und die Passwörter der Konten
liegen in der Windows-Anmeldeinformationsverwaltung. Das hilft gegen kopierte Dateien und gestohlene Festplatten, nicht gegen
Schadsoftware, die unter demselben Windows-Konto läuft.

## Was es nicht kann

- Outlook.com, Hotmail und Microsoft 365: Die verlangen OAuth, und das fehlt. Gmail, iCloud, Yahoo und T-Online gehen nur mit
  einem App-Passwort.
- POP3, Exchange, Kalender, Adressbuch, PGP und S/MIME
- andere Systeme als Windows und andere Sprachen als Deutsch
- Nachrichten durchsuchen, die nur auf dem Server liegen. Geladen werden je Ordner die neuesten 500, das lässt sich ändern.

## Installieren

Den Installer `Depesche-Setup-<Version>.exe` gibt es unter
[Releases](https://github.com/abstractFlo/depesche/releases). Er hat kein Windows-Zertifikat, weil das Geld kostet (siehe
oben). Windows warnt deshalb beim ersten Start: „Weitere Informationen“, dann „Trotzdem ausführen“.

Installiert wird nur für das eigene Benutzerkonto. Entfernt wird Depesche in den Windows-Einstellungen unter „Apps“, auf Wunsch
mit allen Daten.

Ab der ersten Version nach 0.4.1 sucht Depesche beim Start und dann alle sechs Stunden bei GitHub nach Updates. Ältere müssen
einmal von Hand ersetzt werden.

## Selbst daran weiterbauen

### Aufbau

Tauri 2 mit Rust, die Oberfläche in React und Tailwind. Der Kern ist hexagonal aufgebaut: Abhängigkeiten zeigen nur nach
innen, und `domain` weiß nichts von IMAP, SQLite oder Tauri.

| Ordner | Inhalt |
| --- | --- |
| `crates/domain` | Konten, Nachrichten, Ordner, Unterhaltungen: Regeln ohne Technik |
| `crates/application` | Anwendungsfälle und die Schnittstellen, die sie brauchen (`ports.rs`) |
| `crates/adapters` | Umsetzung der Schnittstellen: IMAP, SMTP, MIME, SQLite, Anmeldeinformationen |
| `apps/desktop` | Das Programm: Fenster, Infobereich, Updates, Befehle für die Oberfläche |
| `apps/setup` | Das Fenster zum Installieren, Aktualisieren und Entfernen |
| `ui` | Die Oberfläche |
| `scripts` | Entwicklung, Installer, Testpostfächer, Update-Datei |

Ein Klick geht diesen Weg: `ui/src/core/mail-client.ts` beschreibt, was die Oberfläche verlangen kann, `ui/src/core/tauri.ts`
ruft damit einen Befehl in `apps/desktop/src/commands.rs` auf, und der reicht ihn an einen Dienst in `crates/application`
weiter. Zusammengesetzt wird alles in `apps/desktop/src/services.rs`. Zurück kommen Ereignisse aus `events.rs`, nach denen die
Oberfläche neu lädt, was sich geändert hat.

Änderungen an Nachrichten gelten sofort in der lokalen Datenbank und stehen dort in einer Warteschlange, bis der Server sie
bekommen hat (`crates/application/src/sync.rs`).

### Voraussetzungen

- Node 24 und pnpm 11
- Rust 1.98 oder neuer
- ein C-Compiler, SQLCipher wird mitgebaut

Ich entwickle in WSL 2, die App läuft dabei unter Windows. Dafür braucht es einmalig:

```bash
sudo apt install -y build-essential clang lld llvm nsis
```

```bash
rustup target add x86_64-pc-windows-msvc
```

```bash
cargo install --locked cargo-xwin
```

`nsis` ist nur für den Installer nötig. Direkt unter Windows braucht es statt all dem die „Build Tools für Visual Studio“ mit
C++. So baut auch GitHub den Installer. `pnpm dev` läuft dort nicht, es ist für WSL geschrieben.

### Starten

```bash
pnpm install
```

```bash
pnpm dev
```

Das baut die App für Windows, startet sie dort und lädt Änderungen nach. Beim ersten Mal dauert es einige Minuten. Die
Entwicklungsversion hat eigene Daten und stört eine installierte App nicht.

| Befehl | Wirkung |
| --- | --- |
| `pnpm build:ui` | prüft die Typen und baut die Oberfläche nach `dist` |
| `pnpm mailserver` | startet einen Mailserver mit erfundenen Postfächern (braucht Docker) |
| `pnpm types` | erzeugt `ui/src/core/bindings` aus den Rust-Typen |
| `pnpm installer` | baut den Installer nach `target/installer` |
| `cargo test -p depesche-domain -p depesche-application -p depesche-adapters` | führt die Tests aus |

Nach jeder Änderung an Rust-Typen, die in der Oberfläche vorkommen, gehört ein `pnpm types` dazu. Tests gibt es wenige, und nur
dort, wo ein Fehler wehtut.

### Testpostfächer

Zum Ausprobieren bitte nicht das echte Postfach nehmen. `pnpm mailserver` bringt zwei mit, jeder Start stellt sie wieder her:

| Adresse | Passwort |
| --- | --- |
| `anna@privat.test` | `test-anna` |
| `anna.berger@studio-nord.test` | `test-studio` |

IMAP läuft auf `localhost`, Port 3143, SMTP auf `localhost`, Port 3025, beide ohne Verschlüsselung. Das lässt Depesche nur bei
Servern auf dem eigenen Computer zu. Die Mails stehen in `scripts/mailserver/mailboxes.mjs`.

### Version veröffentlichen

1. Die Nummer in `Cargo.toml` erhöhen.
2. In `CHANGELOG.md` einen Abschnitt `## <Version> – <Datum>` schreiben. Er steht später auf der Release-Seite und in der App.
3. Einen Tag wie `v0.5.0` hochladen.

GitHub prüft, baut und veröffentlicht dann den Installer und `latest.json`, an der installierte Apps die neue Version erkennen
(`.github/workflows/build.yml`). Ohne das Secret `TAURI_SIGNING_PRIVATE_KEY` bricht das ab.

### Eigene Abspaltung

Der Updater nimmt nur Dateien an, die mit dem passenden Schlüssel für genau diese Version signiert sind. Wer das Projekt
abspaltet, braucht einen eigenen Schlüssel und eine eigene Adresse, sonst bietet die App meine Versionen an.

```bash
pnpm exec tauri signer generate -w ~/.tauri/meine-app.key
```

- `apps/desktop/tauri.conf.json`: unter `plugins.updater` den Inhalt von `meine-app.key.pub` als `pubkey` eintragen und in
  `endpoints` das eigene Repo. Auch `identifier` ändern, er benennt den Ordner der Daten.
- `ui/src/core/project.ts`: die Adresse des Repos für die Links in den Einstellungen
- GitHub: den Inhalt von `meine-app.key` als Secret `TAURI_SIGNING_PRIVATE_KEY` anlegen, und falls der Schlüssel ein Passwort
  hat, es dem Schritt in `build.yml` als `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` mitgeben

Der private Schlüssel gehört nicht ins Repo, aber in ein Backup. Ist er weg, nimmt keine installierte App mehr ein Update an.
Das Repo muss öffentlich sein, sonst kommt die App nicht an die Releases.

Soll die App anders heißen und neben dieser laufen, stehen Name und Kennung auch in `apps/setup/src` (`folder.rs`,
`install.rs`, `installation.rs`, `remove.rs`), in `apps/setup/tauri.conf.json`, in `scripts/installer.mjs` und als `PROFILE` in
`apps/desktop/src/services.rs`.

## Lizenz

[MIT](LICENSE). Kurz: Mach damit, was du willst, aber beschwer dich nicht. Die verwendeten Bibliotheken haben ihre eigenen
Lizenzen. Die App zeigt sie in den Einstellungen unter „Über Depesche“.

Die Liste entsteht beim Bauen aus den Paketen selbst (`scripts/licenses.mjs`). Fehlt einer neuen Abhängigkeit der Lizenztext,
bricht der Build mit ihrem Namen ab, und der Text gehört dann nach `scripts/licenses`.
