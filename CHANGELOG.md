# Änderungen

Was sich für dich in Depesche ändert, die neueste Version zuerst. Den Abschnitt einer Version zeigt auch ihre Seite unter „Releases“.

## 0.5.0 – 2027-01-01

### Neu

- Depesche findet neue Versionen selbst, zeigt dir ihre Änderungen und installiert sie, wenn du zustimmst. Du findest das unter „Update“ in der Seitenleiste und in den Einstellungen unter „Updates“.
- „Über Depesche“ in den Einstellungen zeigt, welche Software von anderen Depesche benutzt und unter welcher Lizenz sie steht.
- Zeigst du in einer Nachricht auf einen Link, steht unten links, wohin er wirklich führt.

### Verbessert

- Beim Schreiben steht neben dem Namen eines Empfängers auch seine Adresse.
- „Du“ steht nur noch an Nachrichten aus deinem Ordner „Gesendet“. Eine fremde Nachricht mit deiner Adresse als Absender fällt damit auf.
- Zitate in Antworten und Weiterleitungen können das Aussehen deines eigenen Textes nicht mehr verändern.

### Behoben

- Manche Nachrichten blieben leer, obwohl sie Text enthielten, zum Beispiel der Verifizierungscode von ELSTER.
- In Nachrichten mit Tabellen standen schmale Überschriften Buchstabe für Buchstabe untereinander.
- Präparierte Nachrichten konnten Depesche einfrieren oder den Arbeitsspeicher füllen.
- Aus einer Nachricht kopierter Text brachte blockierte externe Bilder mit und lud sie beim Einfügen. Solche Bilder fallen jetzt weg.
- Das Installationsprogramm lädt keine fremden DLL-Dateien mehr, die neben ihm im Ordner „Downloads“ liegen.

## 0.4.1 – 2026-12-31

### Verbessert

- Ungelesene Nachrichten fallen in der Liste sofort auf: Sie haben einen blauen Punkt, dazu Name, Betreff und Datum in kräftiger Schrift. Gelesene treten zurück. Der Punkt bleibt auch in der ausgewählten Zeile und in der kompakten Ansicht.

## 0.4.0 – 2026-12-31

### Neu

- Papierkorb und Spam lassen sich auf einmal leeren, auch mit den älteren Nachrichten, die nur auf dem Server liegen.

## 0.3.1 – 2026-12-31

### Neu

- In den Einstellungen eines Kontos wählst du, welche Ordner Depesche zeigt und abgleicht. Die Nachrichten der übrigen bleiben erhalten.

### Verbessert

- Die Verschlüsselung folgt beim Einrichten eines Kontos dem Port.

### Behoben

- Löschen schlug fehl, wenn der Papierkorb des Postfachs nicht erkannt wurde. Depesche kennt jetzt mehr Namen und legt fehlende Ordner auf dem Server an.
- Ein mitkopiertes Leerzeichen vor dem Namen des Servers verhinderte die Verbindung.

## 0.3.0 – 2026-12-31

### Neu

- Beim Installieren lässt sich der Ordner wählen. Wählst du bei einem Update einen anderen, zieht die App um; Konten und Nachrichten bleiben.

## 0.2.1 – 2026-12-30

An der App hat sich nichts geändert, nur an der Veröffentlichung des Installers.

## 0.2.0 – 2026-12-30

Die erste veröffentlichte Version: mehrere Postfächer über IMAP, Unterhaltungen, Labels, Signaturen und ein eigenes Fenster zum Installieren und Entfernen.

### Sicherheit

- Die Nachrichten liegen verschlüsselt auf dem Computer. Der Schlüssel liegt in der Windows-Anmeldeinformationsverwaltung.
- Anhänge zeigen ihre echte Dateiendung, und Windows erkennt, dass sie aus dem Internet stammen.
- Wird bei einem Konto der Server geändert, fragt Depesche erneut nach dem Passwort.
