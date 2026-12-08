# K.L.A.U.S. Sequencer 58

![K.L.A.U.S. Sequencer 58 – Kosmische Sequenzen](KLAUS-Promobild-v0.13.png)

**Ketten-Looper für Arpeggien und unabhängige Steps**  
Ein touchorientierter, polyphoner MIDI-Stepsequencer für Windows – gebaut in Rust, inspiriert von Berlin School, Modularsystemen, polyrhythmischen Verschiebungen und der begründeten Überzeugung, dass ein Step mehr als eine Note tragen darf.

> „Warum nur einen? Alle brauchen zwei 303s.“  
> — Klaus, vermutlich während einer völlig sachlichen Budgetbesprechung

[![Version](https://img.shields.io/badge/version-2.0.0-orange)](https://github.com/kolkrabeofdoom/klaus-sequencer-58/releases)
[![Rust](https://img.shields.io/badge/Rust-1.95%2B-cyan)](https://www.rust-lang.org/)
[![Plattform](https://img.shields.io/badge/platform-Windows-57d2d2)](#systemanforderungen)
[![Lizenz](https://img.shields.io/badge/license-AGPL--3.0--or--later-9d69e3)](#lizenz)
[![Status](https://img.shields.io/badge/status-2.0-acidgreen)](#projektstatus)

## Inhalt

- [Was ist K.L.A.U.S.?](#was-ist-klaus)
- [Projektstatus](#projektstatus)
- [Neu in v2.0](#neu-in-v20)
- [Neu in v1.1](#neu-in-v11)
- [Neu in v1.0](#neu-in-v10)
- [Neu in v0.13](#neu-in-v013)
- [Download und Start](#download-und-start)
- [Als Plug-in in der DAW](#als-plug-in-in-der-daw)
- [Das Instrument](#das-instrument)
- [Bedienkonzept](#bedienkonzept)
- [MIDI und Live-Spiel](#midi-und-live-spiel)
- [Arpeggiator](#arpeggiator)
- [Kosmischer Generator](#kosmischer-generator)
- [Performance Capture](#performance-capture)
- [Composer und Songmodus](#composer-und-songmodus)
- [MIDI-Export](#midi-export)
- [MIDI-Import](#midi-import)
- [Patterns und Ketten](#patterns-und-ketten)
- [Piano-Rolls](#piano-rolls)
- [Klaus-Lore](#klaus-lore)
- [Roadmap](#roadmap)
- [Architektur](#architektur)
- [Selbst bauen](#selbst-bauen)
- [Projektdateien und Autosave](#projektdateien-und-autosave)
- [Mitmachen](#mitmachen)
- [Lizenz](#lizenz)

## Was ist K.L.A.U.S.?

K.L.A.U.S. steht für:

> **K**etten-**L**ooper für **A**rpeggien und **u**nabhängige **S**teps

Der Sequencer kombiniert ein unmittelbar spielbares **8×16-Step-Raster** mit polyphonen Piano-Rolls, Drum-Programmierung, verkettbaren Reihen, Live-Eingabe und einem integrierten Arpeggiator. Er läuft als eigenständige Windows-Anwendung mit eigenen MIDI-Ports und seit v2.0 auch als CLAP-Plug-in in der DAW, mit derselben Oberfläche und demselben Kern.

Die grundlegende Idee ist einfach:

1. Sechs Reihen sind für Melodie, Akkorde, Bass und Arpeggien vorgesehen.
2. Zwei Reihen sind Drum-Spuren mit vollständigem Drum-Piano-Roll.
3. Benachbarte Reihen desselben Typs können zu längeren Ketten verbunden werden.
4. Jede Kette läuft mit eigener Länge, Richtung, Teilung, Swing und MIDI-Route.
5. Steps dürfen aktiv, Pause oder Skip sein und mehrere Noten enthalten.

Das Resultat soll sowohl ein **Live-Instrument** als auch ein **Kompositionssequencer** werden: schnell genug für improvisierte Eingriffe, strukturiert genug für ganze Arrangements und eigensinnig genug, um nicht nach vier Takten um Erlaubnis zu bitten.

## Projektstatus

K.L.A.U.S. ist mit **v1.0** erwachsen geworden, zumindest so erwachsen, wie ein Sequencer mit Kaffeetasse werden kann: Er lässt sich installieren, öffnet Projekte per Doppelklick und bringt Beispiele mit. MIDI-Ein- und -Ausgabe, Transport, Ketten, Pattern, Szenen, polyphone Steps, Probability, bedingte Trigger, Ratchets, Live-Skips, Arpeggiator mit Presets, Geräteprofile für Drumcomputer, MIDI-Clock, Reihen- und Szenengenerator, Performance Capture, Composer mit Markern und CC-Automation sowie MIDI-Import und -Export sind real implementiert. Ein eigener Sequencer-Thread plant alle Noten und Clock-Pulse mit exakten Zeitpunkten. Das ist keine statische Designstudie.

Mit **v2.0** zieht Klaus zusätzlich ins Studio: als CLAP-Plug-in, das im Takt der DAW spielt, sein Projekt im DAW-Projekt speichert und dieselbe Oberfläche mitbringt.

Gleichzeitig gilt: Auch v2.0 ist kein sicherheitskritisches Bühnenbetriebssystem für eine Marsmission. Vor einem Konzert sollte mensch das Setup mit dem eigenen MIDI-Interface und den verwendeten Instrumenten testen.

## Neu in v2.0

`v2.0.0` bringt Klaus in die DAW. Die Standalone-App bleibt, wie sie war; dazu kommt ein CLAP-Plug-in.

- **[CLAP-Plug-in](#als-plug-in-in-der-daw):** spielt im Takt der DAW, auf das Sample genau, auch über Loops, Sprünge und Tempowechsel. Getestet in Reaper und Zrythm.
- **Gewohnte Oberfläche:** dasselbe Fenster wie in der App, ohne Ports und Transportknöpfe, denn das macht die DAW. Änderungen wirken sofort.
- **Projekt im DAW-Projekt:** Klaus speichert sein Projekt mit dem DAW-Projekt. Ein Song läuft ab Takt 1 der DAW mit allen Szenenwechseln, eine Szene loopt.
- **Live:** Szenen starten im Takt, Keyboard-Noten aus der DAW spielen den Arpeggiator und landen in der Step-Aufnahme.
- **Automation:** Regler für Szene, Transposition, Stumm je Reihe und „Frei laufen“, mit dem Klaus weiterspielt, wenn die DAW steht.
- **Installer:** installiert das Plug-in auf Wunsch gleich mit.
- **Unter der Haube:** egui 0.37, Kern, Oberfläche und App als getrennte Crates, ein Audio-Thread ohne Speicheranforderung, ein eigener CLAP-Test-Host und ein Abgleich jedes Beispielsongs mit dem MIDI-Export. Dabei fiel ein alter Fehler auf: Ratchets auf geswingten Steps teilen jetzt die tatsächliche Steplänge, auch in der App.

## Neu in v1.1

`v1.1.0` bringt K.L.A.U.S. auf kleine Touch-Bildschirme.

- **[Kompaktes Layout](#kleine-bildschirme-und-skalierung):** Auf einem 12-Zoll-Convertible bei 150 oder 200 % Windows-Skalierung passt jetzt alles: Die MIDI-Leiste klappt ein, die Matrix zeigt alle acht Reihen, und das Piano-Roll macht Platz. Das Mindestfenster ist auf 900 × 600 geschrumpft.
- **UI-Größe:** 80 bis 150 % zusätzlich zur Windows-Skalierung, mit Strg + / - / 0 oder im INFO-Fenster.
- **[Touch-Gesten](#touch-gesten):** Steps per Wischen malen, langes Drücken statt Rechtsklick, Spreizen zum Zoomen und Doppeltipp zum Einpassen.

## Neu in v1.0

`v1.0.0` ist die erste Version, die sich wie ein fertiges Programm benimmt. Musikalisch ist alles aus v0.13 an Bord; neu ist alles drumherum.

- **[Installer](#download-und-start):** ohne Adminrechte, mit Startmenü, optionaler Desktop-Verknüpfung und Dateizuordnung. Ein Doppelklick auf eine `.klaus58`-Datei öffnet das Projekt. Die portable EXE gibt es weiterhin.
- **[Projektbrowser](#projektbrowser):** zuletzt geöffnete Projekte und der Projektordner als Karten, neues Projekt, Rückfrage bei ungesicherten Änderungen; auf Wunsch gleich beim Start.
- **Beispielprojekte:** „Night Drive“, „Kosmische Kadenz“ und „Pendel in A-Moll“ zum Loslegen.
- **Eigenes Symbol:** die orangefarbene 58-Plakette von Klaus' Overall, jetzt auch in Taskleiste und Startmenü.
- **[Nachprüfbar statt signiert](#unsigniert-aber-nachprüfbar):** Prüfsummen und eine Build-Attestation von GitHub für jede Datei im Release.

Neue Projekte heißen `Name.klaus58`. Ältere `.klaus58.json`-Projekte öffnen weiterhin.

## Neu in v0.13

`v0.13.0` war das erste Release seit v0.9.6 und bündelt vier Entwicklungsstufen. Klaus hat in dieser Zeit ein eigenes Uhrwerk bekommen, würfeln gelernt, Kurven gezeichnet und angefangen, fremde Partituren zu lesen. Die vollständige Liste steht im [CHANGELOG](CHANGELOG.md).

### v0.13 – Klaus liest fremde Partituren

- **[MIDI-Import](#midi-import):** Standard-MIDI-Dateien (Type 0 und 1) werden zu einer neuen Szene. Jede Kette bekommt eine Spur aus der Datei; Schlagzeug auf Kanal 10 wird über das Geräteprofil auf den eigenen Drumcomputer umgelegt.
- **[Exportvarianten](#midi-export):** Type 1 mit einer Spur je Kette oder je Reihe, dazu Type 0 für ältere Hardware.
- **[Szenengenerator](#ganze-szenen-mit-abgestimmten-rollen):** alle acht Reihen auf einmal, mit gemeinsamer Akkordfolge, einem Bass, der der Kick ausweicht, und einem Energieregler für die ganze Band.

### v0.12 – Klaus zeichnet Kurven

- **Composer als Zeitleiste:** Taktlineal, Zoom, benannte Abschnittsmarker, Wiedergabe ab Cursor oder Marker.
- **CC-Automation:** beliebig viele Spuren je Kette und CC-Nummer, mit Punkten und linearen Verläufen; pulsgenau live und im MIDI-Export.
- **Takes bearbeiten:** Bereiche kopieren, einfügen, überlagern und entfernen, auch von einem Take in einen anderen; Zoom für die Take-Zeitleiste.

### v0.11 – Klaus würfelt mit Bedingungen

- **Bedingte Trigger A:B:** Ein Step spielt nur im A-ten von je B Durchläufen, live und im Export gleich.
- **Piano-Roll:** Bereichsauswahl, Kopieren, Ausschneiden, Einfügen und Transponieren, per Touch oder Tastatur.
- **Arp-Presets:** sechs Werks-Presets und eigene, projektübergreifend gespeichert.
- **Geräteprofile:** benannte Notenbelegungen für Drumcomputer, mit geprüften Werks-Profilen für General MIDI, Roland TR-8, TR-8S, TR-06, Korg Volca Beats und Behringer RD-8.

### v0.10 – Klaus bekommt ein eigenes Uhrwerk

- **Eigener Sequencer-Thread:** Er plant Steps, Ratchets, Gates, Arpeggiator, MIDI-Clock und Panic 25 ms im Voraus, jede Nachricht mit ihrem exakten Zeitpunkt. Wie oft die Oberfläche zeichnet, spielt fürs Timing keine Rolle mehr. Details im Abschnitt [Timing](#timing).
- **Gleichmäßige Master-Clock** und ein **genauerer Follower-Modus**, der das Tempo aus den tatsächlichen Empfangszeitpunkten schätzt.
- **Exakte Wechsel:** Szenen, Clips und Take-Ereignisse liegen genau auf ihrem Puls.

### Projekte aus älteren Versionen

Projekte aus v0.9.x öffnen ohne Zutun. Das Projektformat ist jetzt 9; fehlende Felder wie Bedingungen, Marker, Automation, Energie oder Akkordfolge werden beim Laden mit Standardwerten ergänzt. Eigene Arp-Presets und Geräteprofile liegen in `presets.klaus58.json` neben dem Autosave.

Die Oberfläche bleibt unabhängig vom Windows-Hell-/Dunkelmodus im eigenen Dark Theme. Touch-Ziele und scrollbare Arbeitsbereiche sind auch für kleinere Fenster und unterschiedliche Skalierungen ausgelegt; ein Layout-Test prüft die Werkzeugleisten bei 1024, 1440 und 1920 px Breite.

### Bereits implementiert

- 8 Reihen mit jeweils 16 Steps
- sechs Melodie- und zwei Drum-Reihen
- polyphone Steps mit beliebig mehreren MIDI-Noten
- Melodie- und Drum-Piano-Roll
- großer, skalierbarer Piano-Roll-Arbeitsbereich mit Reihenwechsel und Vollbildmodus
- Step-Zustände **Active**, **Rest** und **Skip**
- Probability pro Step
- bedingte A:B-Trigger pro Step, etwa 1:2 oder 3:4
- 1–8 Ratchets pro Step
- temporäre Live-Skips pro Step
- globaler Live-Skip-Modus im Performance-Betrieb
- optionales automatisches Löschen von Live-Skips
- Ketten aus benachbarten Reihen desselben Typs
- echte 16/32-Step-Wiedergabe verketteter Reihen
- gleichzeitig laufende Ketten unterschiedlicher Länge
- eigene MIDI-Kanäle, Teilungen und Swing-Werte pro Kette
- Sound-Ziel pro Kette mit Bank Select MSB/LSB und Program Change
- Vorwärts, Rückwärts, Ping-Pong und deterministischer Zufall
- MIDI-Ausgang mit zeitgenauen Note-Offs, Gates und Ratchets
- MIDI-Eingang, MIDI-Thru und Geräteaktualisierung
- Live-Instrument, Akkord-Capture, Step-Record und quantisierte Aufnahme
- Live-Arpeggiator inklusive Latch und Arp-Ratchets
- mehrere Kettenpatterns mit sicherem Patternwechsel
- Szenen für gemeinsame Patternwechsel über alle Ketten, inklusive Duplizieren und sicherem Löschen
- persistente Szenen-Timeline mit Taktlängen, Reihenfolge und direkter Wiedergabe
- quantisierte Szenenstarts: sofort, nächster Step, Beat oder Takt
- MIDI-Clock als Internal, Master oder Follower
- MIDI Start, Continue und Stop
- native Projektdateien mit Öffnen, Speichern und Speichern unter
- Undo/Redo mit bis zu 64 vollständigen Projektzuständen
- Rendern eines Arpeggios in ein neues Pattern
- atomisches Autosave mit Wiederherstellung
- MIDI-Panic auf allen 16 Kanälen
- touchfreundliche Oberfläche für Convertibles wie das HP Elite x2 G4
- kreativer Reihengenerator mit Tonart, Rollenprofilen, reproduzierbaren Seeds und Vorschau
- Varianten und anteilige Mutation mit Sperren für Noten, Rhythmus und Ausdruck
- Performance Capture mit persistenter 24-PPQN-Ereignistimeline
- Take-Playback für Szenen, Pattern und Live-Skips
- mehrere benannte Takes mit Duplizieren, Umbenennen und sicherem Löschen
- grafisch und per Touch verschiebbare Timeline-Ereignisse
- gespeicherte Wiederholungsblöcke mit zwei bis sechzehn Durchläufen
- Composer mit linearen Take- und Szenenclips, Übergängen, MIDI-Export und MIDI-Import
- eigener Sequencer-Thread mit 25 ms Vorausplanung für Steps, Arpeggiator und MIDI-Clock
- Piano-Roll-Bereichsauswahl mit Kopieren, Ausschneiden, Einfügen und Transponieren
- Arp-Presets: sechs Werks-Presets und eigene
- Geräteprofile für Drumcomputer mit sieben geprüften Werks-Profilen
- Composer-Zeitleiste mit Zoom, Abschnittsmarkern und Start ab Cursor oder Marker
- CC-Automationsspuren für Wiedergabe und Export
- taktweises Kopieren, Einfügen, Überlagern und Entfernen in Performance-Takes
- MIDI-Export als Type 1 je Kette oder je Reihe sowie als Type 0
- MIDI-Import von Type-0- und Type-1-Dateien als neue Szene
- Szenengenerator mit gemeinsamer Akkordfolge, abgestimmten Rollen und Energieregler

### Bewusst noch nicht fertig

- Import über mehr Takte, als die Reihen einer Kette fassen (bisher gilt: ein Fenster ab Starttakt)
- VST3, AU und LV2: Klaus bleibt bei CLAP (siehe [Als Plug-in in der DAW](#als-plug-in-in-der-daw))
- weitere Trigger-Bedingungen wie FILL, 1ST oder PRE; bisher gibt es A:B-Zyklen
- **Dateidialoge halten die Planung an:** Solange ein Öffnen-, Speichern- oder Exportdialog offen ist, plant der Sequencer nichts. Danach läuft die Zeit nahtlos weiter; Noten, die währenddessen fällig gewesen wären, werden verworfen statt nachgeholt.

## Download und Start

Die aktuelle Windows-Version befindet sich unter [Releases](https://github.com/kolkrabeofdoom/klaus-sequencer-58/releases). Für Linux gibt es noch keine Releases, nur CI-Builds und den eigenen Build, siehe [Unter Linux bauen](#unter-linux-bauen).

Jedes Release gibt es in zwei Formen, dazu ab v2.0 das Plug-in:

- **Installer** `KLAUS-Sequencer-58-Setup-vX.Y.Z.exe` (ab v1.0): installiert ohne Adminrechte nur für dich nach `%LOCALAPPDATA%\Programs\KLAUS Sequencer 58`. Er legt einen Startmenü-Eintrag an und auf Wunsch eine Desktop-Verknüpfung. Projektdateien (`.klaus58`) öffnen sich danach per Doppelklick, und Beispielprojekte landen in `Dokumente\KLAUS Sequencer 58\Beispiele`. Ein späterer Installer aktualisiert die vorhandene Installation; die Deinstallation läuft über die Windows-Einstellungen und lässt Projekte, Beispiele und Autosave stehen.
- **Portable EXE** `KLAUS-Sequencer-58-vX.Y.Z.exe`: eine einzelne Datei, die ohne Installation von überall startet, etwa vom USB-Stick. Dateizuordnung und Startmenü gibt es dann nicht.
- **CLAP-Plug-in** `KLAUS-Sequencer-58-vX.Y.Z.clap` (ab v2.0): für die DAW, siehe [Als Plug-in in der DAW](#als-plug-in-in-der-daw). Der Installer bringt es auf Wunsch gleich mit.

Automatische CI-Builds aus Pull Requests heißen `KLAUS-Sequencer-58-Windows-x64.exe`, `KLAUS-Sequencer-58-Setup.exe` bzw. `KLAUS-Sequencer-58.clap`.

1. Installer oder portable EXE aus dem neuesten Release herunterladen.
2. Anwendung starten.
3. MIDI-Ausgang und optional MIDI-Eingang auswählen.
4. Gerät verbinden.
5. Eine Kette anklicken, MIDI-Kanal wählen und Steps setzen.
6. **Play** drücken.
7. Falls das Universum schweigt: MIDI-Port, Kanal und Verkabelung prüfen. Klaus wartet geduldig.

### Unsigniert, aber nachprüfbar

K.L.A.U.S. wird bewusst ohne Codesignierung veröffentlicht. Zertifikate kosten Geld oder machen eine Stiftung zum Herausgeber, und beides passt nicht recht zu einem freien Hobbyinstrument. Windows SmartScreen fragt deshalb beim ersten Start nach: **Weitere Informationen → Trotzdem ausführen**.

Ob die EXE wirklich aus diesem Repository stammt, lässt sich trotzdem prüfen:

- **Prüfsumme:** Jedes Release nennt die SHA-256 von Installer, EXE und ab v2.0 Plug-in. Unter Windows: `Get-FileHash .\KLAUS-Sequencer-58-Setup-vX.Y.Z.exe`
- **Build-Attestation:** Seit v1.0 belegt GitHub kryptografisch, welcher Commit und welcher Workflow Installer, EXE und Plug-in gebaut haben. Mit der GitHub-CLI: `gh attestation verify .\KLAUS-Sequencer-58-Setup-vX.Y.Z.exe -R kolkrabeofdoom/klaus-sequencer-58`
- **Selbst bauen:** Der Quellcode ist vollständig öffentlich; die EXE lässt sich lokal aus diesem Repository erzeugen (siehe [Selbst bauen](#selbst-bauen)).

Klaus trägt also keinen gekauften Dienstausweis, aber eine lückenlose Herkunftsurkunde.

## Als Plug-in in der DAW

Das Plug-in ist ein CLAP-Plug-in mit der gewohnten K.L.A.U.S.-Oberfläche im Plug-in-Fenster. Ports, MIDI-Clock und die Transportknöpfe fehlen dort, denn das macht die DAW; alles andere lässt sich wie in der App bearbeiten und landet sofort im laufenden Plug-in und beim Speichern im DAW-Projekt. Es spielt im Takt der DAW, jede Kette auf ihrem MIDI-Kanal, und reicht eingehende Noten und das Audio unverändert durch. Hat das Projekt einen Song, spielt Klaus den Song ab Takt 1 der DAW, mit allen Szenenwechseln; sonst loopt er die aktive Szene. Jedes Release enthält die `.clap`-Datei, und der Installer bringt sie auf Wunsch mit. Bisher getestet in Reaper und Zrythm; andere CLAP-fähige DAWs wie Bitwig sollten genauso funktionieren.

**Frei laufen:** Mit dem Schalter „FREI LAUFEN“ im Fenster (oder dem gleichnamigen DAW-Regler) spielt Klaus weiter, wenn die DAW steht, im zuletzt gemeldeten Tempo. Drückst du in der DAW wieder Play, übernimmt sie, und Klaus springt auf ihre Position.

**Live und automatisierbar:** Szenen startest du im Plug-in-Fenster wie in der App, im Takt der DAW. Für Automation gibt es die Regler „Szene“, „Transposition“ und „Stumm“ für jede Reihe. Noten vom Keyboard landen über den Eingang der DAW in Akkordeingabe und Step-Aufnahme und spielen den Arpeggiator der gewählten Kette, auf das Sample genau und auch bei geschlossenem Fenster.

**Welches Projekt?** Ein neu eingefügtes Plug-in startet mit dem Projekt, das in der Standalone-App unter Info → Plug-in → „Dieses Projekt“ gewählt ist, sonst mit der Demo-Szene. Danach gehört das Projekt zur DAW: Es wird mit dem DAW-Projekt gespeichert und beim Öffnen wieder geladen. Ein späterer Wechsel des Startprojekts ändert bereits eingefügte Plug-ins nicht.

1. Am einfachsten über den Installer mit der Aufgabe „CLAP-Plug-in installieren“; für Zrythm 1.x und FL Studio am Anfang „für alle Benutzer“ wählen. Von Hand: `KLAUS-Sequencer-58.clap` nach `C:\Program Files\Common Files\CLAP` kopieren (Admin-Rechte nötig). Zrythm 1.x sucht nur dort, Reaper zusätzlich in `%LOCALAPPDATA%\Programs\Common\CLAP`.
2. In der DAW die Plug-in-Liste neu einlesen lassen.
3. Auf eine Instrumentenspur zuerst K.L.A.U.S., dahinter einen Synth legen, der auf allen Kanälen hört. Play drücken.

Jede Kette spielt auf ihrem MIDI-Kanal. Für mehrere Instrumente leitet man die Kanäle in der DAW auf verschiedene Spuren, in Reaper etwa über MIDI-Sends mit Kanalfilter. Die Reglernamen sind deutsch, auch in einer englischen DAW.

**Warum nur CLAP?** CLAP ist ein offener Standard, den keine einzelne Firma besitzt, und es läuft in Reaper, Bitwig, FL Studio, Studio One und Zrythm. Ein eigenes VST3 ist bewusst nicht geplant: ein Format heißt eine Testmatrix und ein Satz Eigenheiten. Wer mit Ableton Live oder Cubase arbeitet, die kein CLAP laden, nutzt die Standalone-App und schickt ihr MIDI über einen virtuellen MIDI-Port in die DAW. Sollte sich das als zu umständlich erweisen, gibt es einen Notausgang ohne neuen Code: Der [clap-wrapper](https://github.com/free-audio/clap-wrapper) der CLAP-Leute verpackt ein fertiges CLAP-Plug-in als VST3.

## Das Instrument

### Acht Reihen, sechzehn Steps

Die zentrale Matrix besteht aus acht Reihen mit je sechzehn Steps. Das Raster bleibt bewusst übersichtlich und greifbar. Komplexität entsteht durch Ketten, unterschiedliche Längen, Skips, Laufrichtungen, Probability, Ratchets und polyphone Inhalte – nicht durch ein Untermenü namens „Advanced Advanced Settings (Final 2)“.

| Reihen | Typ | Typische Aufgaben |
|---|---|---|
| 1–6 | Melodie | Bass, Akkorde, Lead, Arpeggio, Sequenzen, MIDI-CC später |
| 7–8 | Drums | Kick, Snare, Toms, Hats, Percussion und externe Drumcomputer |

### Step-Zustände

- **Active:** Der Step wird gespielt.
- **Rest:** Die Position bleibt im Zeitraster, erzeugt aber keine Note.
- **Skip:** Die Position wird aus dem zeitlichen Zyklus entfernt.

Skip ist damit mehr als eine Pause. Werden einzelne Steps deaktiviert, entstehen Kettenlängen wie 15, 13 oder 11 Steps. Gegen eine gerade 16er-Kette verschieben sie sich fortlaufend – ein klassischer Berlin-School-Effekt, bei dem dieselben Figuren immer neue Beziehungen eingehen, ohne dass jemand dafür ein Tabellenkalkulationsprogramm öffnen muss.

### Probability

Jeder Step besitzt eine Triggerwahrscheinlichkeit. Der Ablauf bleibt reproduzierbar genug für Tests, klingt aber musikalisch variabel. Probability ist seit Beginn Teil des Konzepts und kein später angeklebter Würfelknopf.

### Bedingte Trigger (A:B)

Ein Step kann zusätzlich eine Bedingung „A:B“ tragen: Er spielt dann nur im A-ten von je B Durchläufen seiner Kette. 1:2 klingt in jedem ersten von zwei Durchläufen, 2:2 in jedem zweiten, 3:4 nur im dritten von vier. B reicht von 2 bis 8. So entstehen Figuren, die sich erst über mehrere Takte vollständig zeigen, ohne dass dafür ein zweites Pattern nötig ist.

Ein Durchlauf dauert so viele Steps, wie die Kette gerade spielbare Steps hat. Eine 13er-Kette mit drei Skips beginnt also nach 13 Steps ihren nächsten Durchlauf, nicht erst nach 16. Gezählt wird ab dem Start der Wiedergabe; ein Composer-Clip mit **NEUSTART** beginnt wieder bei Durchlauf 1. Probability und Bedingung müssen beide zustimmen, damit ein Step erklingt. Live-Wiedergabe und MIDI-Export zählen identisch.

Im Inspector schaltet **IMMER** / **A:B** die Bedingung, zwei Regler wählen B und A. In der Matrix zeigt der Step sein Kürzel, etwa `1:2`.

### Ratchets

Ein Step kann mehrfach innerhalb seiner Dauer ausgelöst werden. In Verbindung mit Gate, Velocity, Probability und Arpeggiator entstehen schnelle Repetitionen von subtiler Pulsverdichtung bis zu jener Art elektronischem Hagel, bei der die Filterresonanz kurz ihre Gewerkschaft konsultiert.

## Bedienkonzept

K.L.A.U.S. besitzt zwei Arbeitsweisen:

### Edit

Für gezielte Programmierung:

- Steps setzen und bearbeiten
- Noten im Piano-Roll verteilen
- Probability, Ratchets, Velocity und Gate einstellen
- Ketten konfigurieren
- Pattern anlegen und wechseln
- Arpeggien rendern

### Perform

Für unmittelbare Eingriffe:

- temporäre lokale Live-Skips
- globale Live-Skips
- spontane Längenverschiebungen
- laufende Patternwechsel
- Live-Arpeggiator und Latch
- MIDI-Eingabe und MIDI-Thru

Live-Skips können automatisch gelöscht oder auf Wunsch erhalten werden. So lässt sich eine Sequenz für einen Moment aus ihrer Umlaufbahn schubsen und anschließend entweder heimkehren oder eine neue Staatsbürgerschaft im 13/16-Takt beantragen.

### Touch-Gesten

Alles bleibt per Maus bedienbar; mit dem Finger kommen ein paar Abkürzungen dazu:

| Geste | Wo | Wirkung |
|---|---|---|
| **Wischen** über eine Matrixzeile | Matrix | Alle berührten Steps bekommen denselben Zustand: Beginnt der Strich auf einem leeren Step, werden sie aktiv, sonst still. Im Perform-Modus setzt oder löst das Live-Skips. Ein Tipp ohne Wischen schaltet wie bisher einen Step. |
| **Lang drücken** | Matrix-Step | wie Rechtsklick: Step wird zum Skip |
| **Lang drücken** | Stepnummer im Piano-Roll | erweitert die Auswahl bis hierher, ohne Umschalttaste oder BEREICH |
| **Zwei Finger spreizen** | Composer, Take-Zeitleiste | Zoom; ebenso Touchpad-Spreizen und Strg + Mausrad |
| **Zwei Finger spreizen** | Piano-Roll | vergrößert die Notenzeilen bis aufs Doppelte; kleiner als die Touch-Mindestgröße werden sie nie |
| **Doppeltipp** | Lineal, Marker- oder Clipzeile im Composer, Take-Zeitleiste | Zoom einpassen |

Langes Drücken löst nach etwa 0,8 Sekunden aus und zählt danach nicht zusätzlich als Tipp. Während eines Malstrichs scrollt die Matrix nicht mit; ein senkrechtes Wischen, das auf einem Step beginnt, scrollt dagegen wie gewohnt.

### Kleine Bildschirme und Skalierung

K.L.A.U.S. passt sich an die logische Fenstergröße an, also an das, was nach der Windows-Skalierung übrig bleibt. Ein 12-Zoll-Convertible mit 1920 × 1280 Pixeln hat bei 150 % nur noch 1280 × 853 Punkte, bei 200 % sogar nur 960 × 640.

- **Kompakt unter 900 Punkten Höhe:** Die MIDI-Leiste klappt ein. **MIDI** in der Projektleiste holt sie bei Bedarf zurück.
- **Schmal unter 1100 Punkten Breite:** Die MIDI-Clock wandert in die MIDI-Leiste. Die Reihentasten der Matrix werden schmaler, damit alle 16 Steps samt M und S in jede Zeile passen. Dateiname und Szenenstatus stehen dann im Tooltip von PROJEKTE bzw. SCENES.
- **Piano-Roll:** Es bekommt anfangs nur so viel Höhe, dass alle acht Matrixreihen sichtbar bleiben. Unter 700 Punkten startet es eingeklappt. **EINKLAPPEN** und **AUSKLAPPEN** schalten jederzeit um, **GROSS ÖFFNEN** bleibt der Weg zum großen Editor.
- **Mindestfenster:** 900 × 600 Punkte, damit K.L.A.U.S. auch bei 200 % ganz auf den Bildschirm passt.
- **UI-Größe:** Unabhängig von der Windows-Skalierung lässt sich die Oberfläche zwischen 80 und 150 % einstellen, mit **Strg +**, **Strg -** und **Strg 0** oder im INFO-Fenster. Die Einstellung bleibt für den nächsten Start erhalten.

Ein automatischer Test zeichnet die komplette Oberfläche bei 1920 × 1280 mit 100, 125, 150 und 200 % sowie im Mindestfenster. Er prüft, dass nichts aus dem Bild ragt, jede Matrixzeile in die Breite passt und die Matrix (fast) alle acht Reihen zeigt.

## MIDI und Live-Spiel

MIDI läuft über [`midir`](https://crates.io/crates/midir) und verwendet unter Windows das native WinMM-Backend.

### Eingabemodi

- **Live-Instrument:** Eingehende Noten werden unmittelbar weitergegeben.
- **Akkord-Capture:** Gleichzeitig gehaltene Noten landen gemeinsam auf einem Step.
- **Step-Record:** Eingaben füllen die Sequenz schrittweise.
- **Quantisierte Live-Aufnahme:** Gespielte Noten werden in das laufende Raster eingeordnet.
- **MIDI-Thru:** Eingehende Daten können direkt an das gewählte Ziel weitergeleitet werden.

### MIDI-Sicherheit

Der **PANIC**-Knopf sendet auf allen 16 Kanälen:

- All Notes Off (`CC 123`)
- All Sound Off (`CC 120`)

Klaus gerät also nicht in Panik. Er verwaltet sie lediglich professionell.

### Bank- und Programmwahl

Jede Kette kann dem verbundenen Instrument neben dem MIDI-Kanal auch ein Sound-Ziel mitteilen:

- **Bank MSB:** optionaler `Control Change 0`, Werte 0–127
- **Bank LSB:** optionaler `Control Change 32`, Werte 0–127
- **Programm:** in der Oberfläche 1–128, auf dem MIDI-Kabel normgerecht 0–127

**SOUND JETZT SENDEN** überträgt die Auswahl unmittelbar. Mit **BEIM VERBINDEN SENDEN** stellt K.L.A.U.S. alle aktivierten Ketten automatisch ein, sobald der MIDI-Ausgang bereit ist. MSB und LSB lassen sich getrennt deaktivieren, denn manche Instrumente verwenden nur einen Teil des Bank-Select-Verfahrens oder interpretieren Banken nach eigenen Tabellen. Die konkrete Zuordnung steht deshalb weiterhin im MIDI-Handbuch des angeschlossenen Geräts – jenem literarischen Genre, in dem Seite 73 oft wichtiger ist als die gesamte Einleitung.

### MIDI-Clock

Seit v0.6 gibt es drei globale Clock-Modi:

- **Internal:** K.L.A.U.S. verwendet sein eigenes Tempo.
- **Master:** K.L.A.U.S. sendet 24 PPQN sowie MIDI Start, Continue und Stop.
- **Follower:** Eingehende Clock-Pulse treiben Transport, Szenenquantisierung und BPM-Anzeige.

Im Follower-Modus wird das Tempo aus den eingehenden Pulsen geglättet. Fehlt die Clock länger als eine Sekunde, zeigt die Oberfläche ausdrücklich, dass Klaus wartet, statt stillschweigend so zu tun, als sei alles in Ordnung.

## Arpeggiator

Der Live-Arpeggiator unterstützt:

- aufwärts
- abwärts
- aufwärts/abwärts ohne doppelte Wendepunkte
- Zufall
- Spielreihenfolge
- Latch
- 1–4 Oktaven
- eigene Teilung
- Gate
- 1–8 Arp-Ratchets

Ein laufendes Arpeggio kann in ein neues Kettenpattern gerendert und anschließend detailliert im Piano-Roll weiterbearbeitet werden. Damit ist der Arpeggiator nicht nur ein Effekt, sondern auch ein Kompositionswerkzeug.

### Arp-Presets

Ein Preset merkt sich Modus, Oktaven, Rate, Gate und Ratchets. Ob der Arp läuft und ob Latch aktiv ist, gehört zum Spielzustand und bleibt beim Laden eines Presets, wie es ist. Sechs Werks-Presets sind eingebaut, von **KOSMISCHE ACHTEL** bis **STERNENSTAUB**. Eigene Presets entstehen im Inspector mit Name und **SICHERN**; ein gleichnamiges eigenes Preset wird dabei überschrieben, Werks-Presets bleiben geschützt. Eigene Presets gelten projektübergreifend und stehen in jedem Projekt zur Verfügung. Passt die aktuelle Einstellung genau zu einem Preset, zeigt die Auswahl dessen Namen, sonst **EIGENE EINSTELLUNG**.

## Kosmischer Generator

Der kreative Generator erzeugt für die aktuell gewählte Reihe ein neues Motiv. Er orientiert sich an musikalischen Prinzipien klassischer Berlin-School-Sequenzen – wiederkehrende Motive, schrittweise Bewegung, pulsierende Bässe, wandernde Längen und kontrollierte Abweichung – ohne bestehende Kompositionen zu kopieren.

### Tonales Gerüst

- zwölf frei wählbare Tonzentren
- Major, Natural Minor, Harmonic Minor, Dorian, Phrygian, Lydian und Mixolydian
- Major- und Minor-Pentatonik
- Ganztonleiter und Chromatik
- eigener MIDI-Tonumfang pro Melodiereihe

### Rollen statt Einheitszufall

Melodiereihen können als **Bass-Puls**, **Ostinato**, **Arpeggio**, **Akkord-Puls**, **Gegenmelodie** oder **melodischer Satellit** arbeiten. Die beiden Drum-Reihen besitzen eigene Profile für **Drum-Puls** und **Percussion-Satellit**. Rollen beeinflussen Rhythmus, Tonbewegung, Polyphonie, Gate, Velocity, Probability und Ratchets.

Die Regler trennen musikalische Eigenschaften bewusst voneinander:

- **Motivlänge:** Zahl der Noten im wiederkehrenden Kern
- **effektive Länge:** aktive Zykluslänge; der Rest wird als Skip gespeichert
- **Dichte:** Anteil klingender Steps
- **Ordnung:** Stabilität der Bewegungsrichtung
- **Bewegung:** Größe melodischer Schritte
- **Hitze:** Wahrscheinlichkeit und Stärke von Ratchets
- **Drift:** Abweichungen bei Motivwiederholungen und Probability
- **Mutation:** Anteil bestehender Steps, der beim Mutieren ersetzt wird

### Reproduzierbar und reversibel

Ein Seed ist kein dekorativer Maschinenraumaufkleber: Gleiche Einstellungen mit gleichem Seed liefern exakt dasselbe Ergebnis. **Variante** erhöht den Seed und erzeugt eine neue Fassung. **Mutieren** ersetzt nur den eingestellten Anteil der vorhandenen Reihe. Noten, Rhythmus und Ausdruck lassen sich getrennt sperren.

Alle Ergebnisse erscheinen zuerst in einer 16-Step-Vorschau. Erst **Übernehmen** verändert die musikalischen Steps der Reihe; **Verwerfen** lässt sie unberührt. Generator-Einstellungen selbst werden als Teil des Projekts gespeichert. Der Generatorplan enthält Profile für alle acht Reihen; der Szenengenerator nutzt sie gemeinsam.

### Ganze Szenen mit abgestimmten Rollen

**GANZE SZENE …** im Generatorfenster öffnet den Szenengenerator. Er erzeugt alle acht Reihen auf einmal, jede in ihrer Rolle (Bass-Puls, Ostinato, Arpeggio, Akkord-Puls, Gegenmelodie, Satellit, Drum-Puls, Percussion). Die Rollen hören dabei aufeinander:

- **Harmonie:** Eine gemeinsame Akkordfolge über den Takt, gebildet aus Dreiklängen der gewählten Skala: **BORDUN** (I), **PENDEL** (I–IV), **KADENZ** (I–VI–IV–V) oder **AUFSTIEG** (I–II–III–V). Der Bass setzt auf schweren Zählzeiten den Grundton, der Akkord-Puls spielt den Akkord, Ostinato und Arpeggio landen auf jeder Viertel auf einem Akkordton, Gegenmelodie und Satellit auf 1 und 3.
- **Rhythmus:** Der Bass weicht der Kick aus und rutscht hinter sie, nur auf 1 und 3 dürfen beide zusammen. Die Gegenmelodie antwortet dem Ostinato, statt ihm ins Wort zu fallen.
- **Energie:** Ein Regler skaliert Dichte und Hitze aller Rollen zugleich. Bei 50 % gelten die Rollenprofile wie eingestellt.

Jede Reihe lässt sich **BEHALTEN**: Sie bleibt unverändert, zählt aber trotzdem mit. Ein behaltener Drumgroove bestimmt also, wohin der neue Bass ausweicht. Die Vorschau zeigt alle acht Reihen und folgt jeder Änderung sofort. **VARIANTE** erhöht den Seed. **ALS NEUE SZENE ÜBERNEHMEN** legt je Kette ein neues Pattern an und fasst sie zu einer neuen Szene zusammen. Bestehende Szenen bleiben unangetastet, und UNDO nimmt die neue Szene zurück. Energie und Akkordfolge werden im Projekt gespeichert; ältere Projekte starten mit 50 % und Pendel. Klaus dirigiert jetzt die ganze Band, verzichtet aber weiterhin auf den Taktstock.

## Performance Capture

Das Performance-Fenster verbindet die unmittelbare Live-Arbeit mit dem späteren Kompositionsmodus. **AUFNAHME BEREIT** schaltet K.L.A.U.S. in den Performance-Modus. Ab dem nächsten Transportstart landen folgende Eingriffe auf einer gemeinsamen 24-PPQN-Zeitachse:

- tatsächlich ausgeführte, also bereits quantisierte Szenenwechsel
- Patternwechsel einzelner Ketten
- lokale Live-Skips
- globale Live-Skips als nachvollziehbare Einzelereignisse pro Reihe
- Transportstart und Ende des Takes

Die Ereignisliste zeigt Takt, Beat, Tick und absoluten Puls. Einzelne Ereignisse lassen sich entfernen; die gesamte Timeline kann bewusst geleert werden. **TAKE ABSPIELEN** setzt Transport und temporäre Live-Skips zurück und rekonstruiert die Performance über stabile IDs. Dadurch bleiben Szenen- und Patternreferenzen auch dann verständlich, wenn Listenpositionen sich verändern.

Die Timeline wird in der Projektdatei und im Autosave gespeichert. Seit v0.8 darf ein Projekt mehrere benannte Takes enthalten. Neue Takes starten leer oder entstehen als vollständige Kopie; sie lassen sich auswählen, umbenennen und – solange mindestens einer übrig bleibt – löschen.

Oberhalb der Ereignisliste liegt eine grafische 24-PPQN-Spur. Ihre Marker lassen sich per Maus oder Touch verschieben. Ein optionaler Wiederholungsblock definiert Start, Ende und zwei bis sechzehn Durchläufe. Beim erneuten Durchlauf setzt K.L.A.U.S. die temporären Performance-Zustände reproduzierbar zurück und spielt den markierten Abschnitt erneut. Der Songmodus ist damit noch keine kleine Raumfahrtbehörde, besitzt aber erstmals einen brauchbaren Fahrplan und mehrere Klemmbretter.

Takes lassen sich taktweise umbauen. Unter der Spur wählt **BEREICH TAKT … BIS …** einen Abschnitt; **= BLOCK** übernimmt den Wiederholungsblock, **= GANZER TAKE** alles. **KOPIEREN** legt den Abschnitt in eine Zwischenablage, die auch beim Wechsel in einen anderen Take erhalten bleibt. Am **ZIEL TAKT** (violette Linie) fügt **EINFÜGEN** ihn ein und schiebt alles Folgende samt Transport-Stop und Wiederholungsblock nach hinten; **ÜBERLAGERN** mischt ihn ohne Verschieben dazu. **BEREICH ENTFERNEN** schneidet einen Abschnitt heraus und schließt die Lücke. Transport-Start und -Stop wandern nie in die Zwischenablage, denn ein Take mit drei Anfängen wäre eher Lyrik als Fahrplan. Mit **-**, **+** und **EINPASSEN** zoomt die Spur; vergrößert lässt sie sich waagerecht scrollen. Bearbeiten geht nur, solange weder aufgenommen noch abgespielt wird.

## Composer und Songmodus

**COMPOSER** öffnet einen eigenen, frei skalierbaren und vollbildfähigen Arbeitsbereich. Links stehen alle Performance-Takes und Szenen als Bibliothek bereit; ein Antippen fügt die Quelle als Clip in den linearen Fahrplan ein. Der ursprüngliche Take oder die Szene bleibt dabei unangetastet.

Jeder Clip besitzt einen Namen, eine Länge von 1 bis 256 Takten, Wiederholungen und eine gemeinsame Transposition von −24 bis +24 Halbtönen. Die Transposition betrifft ausschließlich Melodie-Ketten; Drumreihen behalten ihre MIDI-Noten. Clips lassen sich nach links und rechts verschieben, duplizieren und löschen.

**LEGATO** ist der Standard: Ketten behalten am Übergang ihre Phase, klingende Noten werden jedoch sauber beendet. **NEUSTART** setzt die Kettenpositionen für bewusst gemeinsame Einsätze zurück. Take-Clips spielen aufgezeichnete Szenen-, Pattern- und Live-Skip-Ereignisse; Szenen-Clips halten den gewählten Zustand über ihre Clipdauer. Kürzen und Wiederholen arbeitet nicht destruktiv – Klaus zerschneidet die Zeit, nicht das Originalmaterial.

### Zeitleiste, Zoom und Marker

Der Fahrplan ist eine zeitproportionale Zeitleiste: Ein Clip ist genau so breit, wie er lang ist, darüber liegt ein Taktlineal. **-** und **+** ändern den Zoom, **EINPASSEN** zeigt den ganzen Song auf einmal. Die Beschriftung des Lineals dünnt sich beim Herauszoomen von selbst aus.

Ein Tipp in die Zeitleiste setzt den grünen Cursor auf einen Takt und wählt den Clip darunter. **MARKER +** setzt dort einen benannten Abschnittsmarker, etwa für Intro, Break oder Drop; ein Marker auf demselben Takt wird umbenannt statt verdoppelt. Ein angetippter Marker lässt sich umbenennen, verschieben und löschen. **AB CURSOR** und **AB MARKER** starten die Songwiedergabe an dieser Stelle: Der Clip dort wird aktiviert, Ereignisse eines Takes bis zu diesem Punkt werden nachgeholt, und die Ketten beginnen wie bei jedem Start an ihrem ersten Step. Marker werden mit dem Projekt gespeichert.

### CC-Automation

Unter der Clip-Spur liegen beliebig viele Automationsspuren. Jede steuert eine CC-Nummer auf dem MIDI-Kanal einer Kette, etwa CC 74 für den Cutoff der Bass-Kette oder CC 91 für den Hall der Fläche. **SPUR +** legt eine Spur für die gerade gewählte Kette mit CC 74 an; Kette und CC-Nummer lassen sich danach ändern, gebräuchliche Nummern zeigen ihren Namen.

Ein Tipp auf freie Fläche einer Spur setzt einen Punkt, gerastet auf Sechzehntel; die Höhe bestimmt den Wert von 0 bis 127. Punkte lassen sich ziehen, ein angetippter Punkt zeigt Position und Wert zum genauen Einstellen und kann gelöscht werden. Zwischen den Punkten verläuft die Kurve linear, vor dem ersten und nach dem letzten Punkt gilt dessen Wert. Gezogen wird nur in den Spuren; Lineal und Clips bleiben per Wischen scrollbar.

Während der Songwiedergabe prüft Klaus die Kurven auf jedem der 24 Pulse pro Viertel und sendet ein CC nur, wenn sich der Wert ändert, zeitgenau über den Sequencer-Thread. Beim Start, auch ab Cursor oder Marker, erhält jedes Ziel sofort den Wert an dieser Stelle. Der MIDI-Export schreibt dieselben Werte auf denselben Pulsen in die Spur der jeweiligen Kette.

## MIDI-Export

**MIDI EXPORT** im Composer erzeugt ein Standard MIDI File mit 480 PPQ. Das Auswahlfeld daneben bestimmt die Spuraufteilung:

- **TYPE 1 · SPUR JE KETTE** (Standard): Tempo-/Taktspur plus eine Spur pro Kette.
- **TYPE 1 · SPUR JE REIHE:** Jede Reihe, die Noten spielt, bekommt eine eigene Spur namens „Kette · Reihe“. Praktisch für Drumketten, deren Instrumente in der DAW getrennt landen sollen. Programmwechsel und CC-Automation stehen nur in der ersten Spur der Kette, damit nichts doppelt gesendet wird.
- **TYPE 0 · EINE SPUR:** Alles in einer einzigen Spur, für ältere Hardware-Sequencer, Grooveboxen und Player, die nur Type 0 lesen. Die MIDI-Kanäle bleiben erhalten.

Alle drei Varianten enthalten dieselben Noten auf denselben Ticks; nur die Verpackung wechselt. Dadurch lässt sich der Song in üblichen DAWs und Hardware-Sequencern strukturiert weiterverwenden.

Exportiert werden MIDI-Kanäle, Bank Select MSB/LSB, Program Change, polyphone Noten, Cliptransposition, Probability und Ratchets. Probability ist deterministisch: Derselbe Song ergibt denselben Export. Ketten mit unterschiedlichen Step-Divisionen behalten ihr jeweiliges Raster.

Seit v0.9.5 werden Take-Ereignisse an ihren wirklichen Pulspositionen gerendert. Das gilt auch für Patternwechsel, Szenenstarts und Live-Skips innerhalb eines Takes. Wiederholungsblöcke benutzen in Songwiedergabe und Export dieselbe expandierte Ereignisfolge. Forward, Reverse, Ping-Pong und Random werden berücksichtigt; Random bleibt reproduzierbar. Swing verändert abwechselnd die Dauer gerader und ungerader Steps, bewahrt jedoch die gemeinsame Länge des Step-Paars.

Vor dem Schreiben validiert K.L.A.U.S. die erzeugte Datei selbst: SMF-Header, Format, 480 PPQ, Anzahl und Länge aller Track-Chunks sowie jedes End-of-Track-Ereignis müssen stimmen. Note-Offs werden spätestens an der Clipgrenze gesetzt. Live-MIDI-Eingaben außerhalb gespeicherter Takes werden erwartungsgemäß nicht hellseherisch ergänzt; selbst Klaus hat Grenzen, auch wenn er sie gern mit einem Patchkabel dekoriert.

## MIDI-Import

**MIDI IMPORT** im Composer liest Standard-MIDI-Dateien vom Type 0 und 1 und macht daraus eine **neue Szene**. Jede Spur wird zu einem Part, bei Type 0 jeder MIDI-Kanal. Im Importdialog bekommt jede Kette einen Part oder bleibt leer. K.L.A.U.S. schlägt eine Zuordnung vor: Schlagzeug von Kanal 10 in Drumketten, alles andere in Melodieketten, jeweils in Dateireihenfolge.

- **Raster:** Noten werden auf die Step-Teilung der jeweiligen Kette gerundet, standardmäßig Sechzehntel. Velocity bleibt erhalten, die Notenlänge wird zum Gate. Akkorde landen als polyphone Steps.
- **Fenster:** Eine Reihe fasst 16 Steps, eine Kette aus zwei verketteten Reihen 32 und so weiter. **AB TAKT** wählt, welcher Abschnitt der Datei übernommen wird. Die Spalte rechts zeigt live, wie viele Noten in das Fenster passen.
- **Drums:** Hat eine Kette ein Geräteprofil, werden GM-Noten auf dessen Belegung umgelegt: Acoustic Kick wird zur Kick, Pedal-Hi-Hat zur geschlossenen Hi-Hat. Fehlt ein Instrument ganz, springt ein naher Verwandter ein, etwa die Snare für den Clap. Was gar nicht passt, bleibt draußen und wird gezählt.
- **Tempo** lässt sich optional übernehmen.

Jede Kette erhält ein neues Pattern, Ketten ohne Part ein leeres. Bestehende Szenen und Pattern bleiben unangetastet, und **UNDO** nimmt den ganzen Import zurück. Die Statuszeile meldet, wie viele Noten übernommen wurden und wie viele außerhalb des Fensters oder ohne Gegenstück lagen. Fremde Partituren liest Klaus also gern, er übersetzt sie nur in seinen eigenen Dialekt aus 16 Steps.

## Patterns und Ketten

### Verkettungsregeln

Ketten dürfen ausschließlich aus benachbarten Reihen desselben Typs bestehen. Eine Melodiereihe kann also nicht versehentlich mit einer Drum-Reihe zu einem 32-Step-Wesen verschmelzen, das nachts durch MIDI-Port 4 streift.

Neue Projekte beginnen bewusst mit acht unabhängigen 16-Step-Ketten. Im Inspector verbindet **MIT NÄCHSTER REIHE VERKETTEN** die gewählte Reihe mit ihrer direkten Nachbarin, sofern beide denselben Typ besitzen. **KETTE TRENNEN** macht alle Reihen der gewählten Kette wieder unabhängig. Bestehende Projektdateien behalten beim Laden ihre Verkettungen; Klaus löst keine Beziehungen hinter dem Rücken der Beteiligten auf.

Beim Umbau bleiben Patterns und Szenenzuordnungen aller unbeteiligten Ketten erhalten. Für die unmittelbar verbundenen oder getrennten Reihen entsteht jeweils ein neues `PATTERN 01` aus dem aktuell sichtbaren musikalischen Zustand.

### Unabhängige Ketten

Jede Kette besitzt eigene Werte für:

- MIDI-Ausgang
- MIDI-Kanal
- Laufrichtung
- Step-Teilung
- Swing
- Pattern
- Arpeggiator

Mehrere Ketten dürfen unterschiedliche effektive Längen besitzen und gleichzeitig laufen. Genau daraus entstehen die langsam wandernden Überlagerungen, die für kosmische Sequenzmusik und Berlin School so charakteristisch sind.

### Pattern und Szenen

Mehrere Einzelpatterns gehören jeweils zu einer Kette. Eine Szene speichert die aktive Patternauswahl aller Ketten gemeinsam. Szenen lassen sich anlegen, umbenennen, aktualisieren, duplizieren, sicher löschen und während der Wiedergabe vormerken. Die letzte Szene sowie in Performance-Takes oder Composer-Clips verwendete Szenen sind vor dem Löschen geschützt.

Der Wechsel erfolgt wahlweise sofort oder quantisiert am nächsten Step, Beat oder Takt. Grundlage ist eine gemeinsame 24-PPQN-Transportzeit, sodass auch unabhängig lange Ketten gemeinsam in eine neue Szene wechseln können, ohne ihre musikalische Eigenständigkeit aufzugeben.

Performance Capture zeichnet ausgeführte Szenenwechsel, Live-Skips und Transportaktionen mit stabilen IDs auf, sodass Umbenennen und Sortieren die Aufnahme nicht beschädigen.

**TIMELINE** in der Szenenleiste öffnet einen eigenständigen Szenenfahrplan. Die aktive Szene lässt sich als Abschnitt hinzufügen; jeder Abschnitt besitzt eine Dauer von 1 bis 256 Takten und kann verschoben, dupliziert oder gelöscht werden. **TIMELINE ABSPIELEN** wechselt die Szenen anschließend automatisch von links nach rechts. Der Fahrplan wird mit dem Projekt gespeichert und bleibt bewusst vom ausführlicheren Composer getrennt.

## Piano-Rolls

### Polyphones Melodie-Piano-Roll

Ein einzelner Step kann mehrere Noten tragen. Damit sind Akkorde, Cluster, Oktavierungen und komplexe Voicings direkt im Step möglich. Die Matrix markiert polyphone Steps zusätzlich mit ihrer Notenzahl.

### Vollständiges Drum-Piano-Roll

Auch Drum-Reihen besitzen ein Piano-Roll. Externe Drumcomputer lassen sich dadurch vollständig über MIDI-Notennummern programmieren, statt auf eine einzige fest verdrahtete Note pro Reihe reduziert zu werden.

### Geräteprofile für Drumcomputer

Welche Zeilen das Drum-Piano-Roll zeigt und wie sie heißen, bestimmt das Geräteprofil der Kette. Ohne Profil gilt die Standardbelegung von Note 36 bis 43. Werks-Profile gibt es für:

| Profil | Noten | Quelle |
|---|---|---|
| GENERAL MIDI | alle 47 Percussion-Klänge, 35–81 | General MIDI System Level 1 |
| GENERAL MIDI · DRUMKIT | 22 Schlagzeugklänge, 35–59 ohne Tambourine, Cowbell, Vibraslap | General MIDI System Level 1 |
| ROLAND TR-8 | BD, RS, SD, HC, CH, LT, OH, MT, CC, HT, RC | MIDI Implementation Chart 1.10 (2014) |
| ROLAND TR-8S | wie TR-8 | MIDI Implementation Chart 1.10 (2018) |
| ROLAND TR-06 | BD, SD, CH, OH, LT, CY, HT | MIDI Implementation Chart 1.00 (2020) |
| KORG VOLCA BEATS | Kick, Snare, Clap, Hats, Toms | MIDI Implementation Chart 1.00 (2013); Claves, Agogo und Crash haben dort keine Notennummer |
| BEHRINGER RD-8 | 11 Instrumente inklusive Cowbell | Bedienungsanleitung, MIDI-Notenliste |

Für Klangerzeuger mit mehreren Drum-Kits auf unterschiedlichen Belegungen, etwa die Rhythm-Sets eines Roland JV-2080, passt für GM-Kits das GM-Profil; für die übrigen Kits lässt sich die Belegung unter **BELEGUNG BEARBEITEN** nachbauen und als eigenes Profil sichern. Noten, die in der Reihe vorkommen, aber nicht im Profil stehen, erscheinen zusätzlich als `MIDI n`, damit nichts unsichtbar weiterspielt.

Im Inspector wählt **GERÄTEPROFIL** die Belegung einer Drum-Kette. Unter **BELEGUNG BEARBEITEN** lassen sich Noten und Namen ändern, Zeilen ergänzen oder entfernen und das Ergebnis mit einem Namen als eigenes Profil sichern. Eigene Profile liegen in derselben projektübergreifenden Bibliothek wie die Arp-Presets. Die Kette selbst trägt eine Kopie ihres Profils im Projekt, sodass ein Projekt auch auf einem anderen Rechner ohne diese Bibliothek richtig beschriftet bleibt.

Die kompakte geteilte Ansicht lässt sich mit **GROSS ÖFFNEN** in einen frei skalierbaren Arbeitsbereich überführen. Dort kann direkt zwischen allen acht Reihen gewechselt werden. **VOLLBILD** nutzt die gesamte App-Fläche; **FENSTER** stellt anschließend die vorherige Größe wieder her. Beide Ansichten bearbeiten dasselbe Notenraster und unterstützen Touch, Mausklick und vertikales Scrollen.

### Auswahl, Kopieren und Einfügen

Über dem Notenraster liegt eine Zeile mit den Stepnummern. Ein Tipp wählt einen Step; mit gedrückter Umschalttaste oder bei aktivem **BEREICH** erweitert der nächste Tipp die Auswahl zu einem zusammenhängenden Bereich. **BEREICH** ist für Touch gedacht, wo es keine Umschalttaste gibt.

Für die Auswahl stehen **KOPIEREN**, **AUSSCHNEIDEN**, **EINFÜGEN** und **LEEREN** bereit, in Melodiereihen außerdem Transponieren um −12, −1, +1 und +12 Halbtöne. Kopiert werden ganze Steps mit allen Noten, Status, Probability, Ratchets und Bedingungen. Eingefügt wird ab dem ersten gewählten Step und überschreibend; was über Step 16 hinausragen würde, entfällt. Drum- und Melodie-Steps lassen sich nicht ineinander einfügen, und eine Transposition, die eine Note aus dem MIDI-Bereich schieben würde, unterbleibt ganz. Mit der Tastatur geht das per Strg+C, Strg+X, Strg+V und Entf. Alles lässt sich wie gewohnt rückgängig machen.

## Klaus-Lore

### Wer ist Klaus?

Klaus ist der fiktive kosmische Sequenceroperator des Projekts: silberner Haarschopf, runde cyanfarbene Brille, Schnurrbart, kleiner Kinnbart, graphitfarbener Techniker*innen-Overall und eine orange **58** auf der Brust. Er ist keine Darstellung einer realen Person und insbesondere kein Porträt von Klaus Schulze. Die musikalische Verwandtschaft liegt in langen Sequenzen, kosmischen Räumen und jener besonderen Form von Geduld, die man benötigt, wenn zwei LFOs erst nach 47 Takten wieder höflich zueinander sind.

Klaus ist warmherzig, solidarisch und mild chaotisch. Er nimmt Menschen ernst, Hierarchien eher weniger und Masterclocks ausgesprochen genau. Seine Werkstatt ist ein freundliches Modularstudio mit Blick auf eine kosmische Berliner Silhouette. Auf dem Tisch stehen eine robuste Planetentasse und genau zwei silberne Acid-Sequencer.

Warum zwei? Klaus hält die Frage für überraschend.

### Die Sache mit den zwei 303s

In unseren Musiktalks war schnell klar: Eine einzelne Acid-Bassline ist ein Instrument. Zwei sind ein Gespräch. Die erste kann tief blubbern, knurren und das rhythmische Fundament organisieren. Die zweite darf kreischen, sliden, Akzente setzen und gelegentlich behaupten, sie habe den Begriff „Resonanz“ erfunden.

Klaus betrachtet zwei Geräte deshalb nicht als Luxus, sondern als kleinstmögliche demokratische Versammlung. Eines allein könnte schließlich anfangen, sich für alternativlos zu halten.

### Klaus und die Masterclock

Klaus synchronisiert keine Maschinen, sondern Umlaufbahnen. Wenn eine externe Clock fehlt, hämmert er nicht nervös auf Start. Er prüft das Kabel, nimmt einen Schluck aus der Planetentasse und meldet:

> „Keine Clock empfangen. Klaus wartet geduldig.“

Diese Ruhe ist kein Mangel an Dramatik. Sie ist professionelle Solidarität mit Geräten, die vielleicht gerade ebenfalls versuchen herauszufinden, wer hier eigentlich Master sein wollte.

### Der 13-Step-Zwischenfall

Eines Abends wurde eine 16-Step-Sequenz durch drei Skips auf dreizehn Schritte verkürzt, während die Drumkette ungerührt bei sechzehn blieb. Nach einigen Takten war nichts mehr dort, wo es begonnen hatte – und trotzdem alles richtig.

Klaus nannte das nicht „Fehler“, sondern „bewegliche Nachbarschaft“. Seitdem gehören temporäre Live-Skips fest zum Instrument. Man kann sie löschen, erhalten oder im Performance-Modus so einsetzen, dass die Sequenzen umeinander kreisen wie Satelliten, die sich gegenseitig sehr mögen, aber getrennte Mietverträge bevorzugen.

### Die Planetentasse

Niemand weiß genau, was Klaus aus seiner Tasse trinkt. Die wahrscheinlichsten Theorien sind Kaffee, Tee und ein sehr langsamer LFO. Sicher ist nur: Die Tasse steht niemals auf einem aktiven Patchkabel und wird nicht neben offenen Netzteilen abgestellt. Kosmisch bedeutet nicht leichtsinnig.

### Warum 58?

Klaus beantwortet diese Frage jedes Mal anders. Mögliche Erklärungen umfassen:

- die Nummer einer ehemaligen Orbitalstation über Berlin
- die Anzahl sinnvoller Variationen eines guten Acht-Noten-Motivs
- eine Buslinie, die nie existiert hat, aber rhythmisch hervorragend war
- die Zahl der Ratchets, die ein Prototyp überlebte, bevor jemand ein Limit einbaute

Der wahre Grund bleibt unter der orangefarbenen Brustplakette. Gute Mythologien brauchen mindestens eine Variable ohne öffentliche Setter-Methode.

### Charakter und visuelle Kontinuität

Die verbindlichen visuellen Referenzen sind [`assets/klaussequencer58-character-anchor.png`](assets/klaussequencer58-character-anchor.png) und [`assets/klaussequencer58-info-splash.png`](assets/klaussequencer58-info-splash.png). Gesicht, Kleidung, Farbwelt und 58-Plakette bleiben bei zukünftigen Illustrationen konstant.

## Roadmap

### Versionsfahrplan

| Version | Arbeitstitel | Inhalt |
|---|---|---|
| **v0.9.6** ✅ | Klaus räumt die Fahrpläne auf | Dokumentation, Changelog und Roadmap auf den tatsächlichen Stand bringen |
| **v0.10** ✅ | Klaus bekommt ein eigenes Uhrwerk | Transport, Songwiedergabe, Szenen-Timeline und Take-Playback aus `app.rs` in ein eigenständiges, testbares Modul lösen; eigener Sequencer-Thread mit Lookahead-Scheduler, der Noten und Clock-Pulse zu ihren exakten Zeitpunkten plant; Oberfläche sendet nur noch Befehle und liest einen Zustands-Snapshot; Headless-Timingtests und Praxistest mit virtuellem MIDI-Port und echter Hardware |
| **v0.11** ✅ | Klaus würfelt mit Bedingungen | Bedingte Trigger als A:B-Zyklen (z. B. 1:2, 3:4) in Datenmodell (Projektformat 9 mit Migration), Oberfläche, Engine und Export; Mehrfachauswahl, Kopieren und Einfügen im Piano-Roll; Arp-Presets; benannte Geräteprofile; Aufteilung der Oberfläche in eigene UI-Module |
| **v0.12** ✅ | Klaus zeichnet Kurven | Abschnittsmarker und Zoom im Composer; Kopieren und Einfügen von Takes; CC-Automationsspuren für Wiedergabe und Export |
| **v0.13** ✅ | Klaus liest fremde Partituren | MIDI-Import in Patterns; Exportvarianten (Spur pro Reihe, Type 0); Generator für ganze Szenen |
| **v1.0** ✅ | Klaus geht auf Tour | Installer; Projektbrowser |
| **v1.1** ✅ | Klaus bekommt Fingerspitzengefühl | Kompaktes Layout und UI-Größe, getestet bei 125, 150 und 200 %; Touch-Gesten: langes Drücken, Steps malen, Pinch-Zoom, Doppeltipp |
| **v1.2** ✅ | Klaus räumt auf | egui 0.37, Workspace mit `klaus-core`, `klaus-ui` und der Standalone-App; Vorbereitung fürs Plug-in ohne sichtbare neue Funktion, erscheint zusammen mit v2.0 |
| **v2.0** ✅ | Klaus zieht ins Studio | CLAP-Plug-in im Host-Takt mit Oberfläche, Zustand im DAW-Projekt, Arpeggiator aus dem Noten-Eingang, Host-Parametern und „Frei laufen“; Installer-Option; getestet in Zrythm und Reaper |

Wie das Plug-in gebaut ist, beschreibt das [Plug-in-Konzept](docs/konzept-plugin.md): Format, Framework-Wahl, Timing im Host-Takt, Echtzeit-Regeln, Installation, Tests und Risiken.

Die Reihenfolge ist bewusst gewählt: Ein Live-Instrument braucht zuerst verlässliches Timing, danach neue Funktionen.

### Stand nach Bereichen

| Bereich | Stand v0.13 | Nächste Schritte | Später |
|---|---:|---|---|
| Standalone Windows | Installer und portable EXE, unsigniert mit SHA-256 und Build-Attestation ✅ | Installer-Updates ankündigen | weitere Desktop-Plattformen; Signatur über die SignPath Foundation, falls nötig |
| MIDI In/Out | ✅ | Geräteprofile mit Port und Kanal | erweiterte Routing-Matrix |
| Bank/Program Change | ✅ | Bank-Select-Verhalten im Geräteprofil | gerätespezifische Patch-Bibliotheken |
| Geräteprofile | Drum-Notenbelegung, sieben Werks-Profile ✅ | Rhythmussets des JV-2080 nach Soundliste | Notenbereiche für Melodiegeräte |
| MIDI-Clock | Sequencer-Thread mit Vorausplanung ✅ | Clock-Offset und Diagnose | Ableton Link prüfen |
| Polyphone Steps | ✅ | Notenauswahl innerhalb eines Steps | MPE-Prüfung |
| Piano-Roll | geteilt/groß/Vollbild, Bereichsauswahl, Kopieren/Einfügen, Transponieren ✅ | Kopieren zwischen Reihen per Drag | Ausdruckswerkzeuge |
| Probability/Ratchets/Bedingungen | A:B-Trigger ✅ | weitere Bedingungen (FILL, 1ST) | Modulation |
| Live-Arpeggiator | zeitgenau, Werks- und eigene Presets ✅ | Presets per MIDI Program Change abrufen | komplexere Arp-Transformationen |
| Kreativer Generator | Reihe und ganze Szene mit abgestimmten Rollen ✅ | mehrtaktige Akkordfolgen | szenenübergreifende Dramaturgie |
| Kettenpatterns | ✅ | Szenenverwaltung ausbauen | Song-/Kompositionsmodus |
| Szenen | Duplizieren/Löschen/Timeline ✅ | komfortablere Abschnittsauswahl | szenenübergreifende Dramaturgie |
| Live-Skips | ✅ | grafische Automation | Modulationsspuren |
| Performance Capture | mehrere Takes/Loopblöcke, Kopieren/Einfügen, Zoom ✅ | Takes als Clip-Vorlage | erweiterte Automation |
| Composer/Songmodus | Zeitleiste mit Zoom, Marker, Start ab Marker, CC-Automation ✅ | Kurvenformen (exponentiell, Stufen) | Abschnitte als Einheit verschieben |
| MIDI-Export/-Import | Type 1 je Kette oder Reihe, Type 0, Import als Szene ✅ | Import langer Dateien über mehrere Szenen | Export einzelner Abschnitte |
| Projektdateien/Undo | Projektbrowser, Dateizuordnung `.klaus58`, Beispielprojekte ✅ | Vorschaubild auf den Projektkarten | Versionierung |
| Plug-ins | CLAP-Plug-in mit Oberfläche, Zustand im DAW-Projekt, Arp und Automation ✅ ([Konzept](docs/konzept-plugin.md)) | mehrere Noten-Ausgänge, falls sie fehlen | Linux und macOS; VST3 nur über den clap-wrapper, falls jemand es braucht |
| Touch | kompaktes Layout, UI-Größe, Gesten ✅ | Praxistest auf echten Touchgeräten | optimierte Tablet-Layouts |

Die Roadmap ist eine Richtung, kein Dogma. Musikalisch sinnvolle Rückmeldungen dürfen sie verändern. Software ist schließlich ein sozialer Prozess – nur mit mehr Semikolons.

## Architektur

K.L.A.U.S. trennt musikalische Daten, Timing, MIDI, Persistenz und Oberfläche:

```text
┌──────────────────────────────────────────────────────────┐
│                    eframe / egui UI                      │
│ Matrix · Piano-Roll · Inspector · Live/Perform · Splash │
└────────────────────────────┬─────────────────────────────┘
                             │
┌────────────────────────────▼─────────────────────────────┐
│                  Projekt- und Patternmodell              │
│ Ketten · Steps · Noten · Routes · Arp · Generatorplan │
└───────────────┬──────────────────────────┬───────────────┘
                │                          │
┌───────────────▼──────────────┐  ┌────────▼──────────────┐
│ Engine / Transport / Timing │  │ Persistenz / Autosave │
│ Richtung · Swing · Ratchets │  │ atomisch · Migration  │
└───────────────┬──────────────┘  └───────────────────────┘
                │
┌───────────────▼──────────────────────────────────────────┐
│ MIDI In/Out · Scheduler · Gate · Panic · MIDI-Thru      │
└──────────────────────────────────────────────────────────┘
```

### Quellmodule

Seit v1.2 ist K.L.A.U.S. ein Cargo-Workspace aus drei Crates: Kern, Oberfläche und Standalone-App. Kern und Oberfläche kennen keine MIDI-Ports, damit das spätere Plug-in beide unverändert übernehmen kann.

**`crates/klaus-core`**: der Kern (Abhängigkeiten nur `serde`, `serde_json`, `dirs`)

| Modul | Verantwortung |
|---|---|
| `model.rs` | serialisierbare musikalische Daten, Ketten und Patterns |
| `engine.rs` | Step-Fortschritt, Richtungen, Skip-Logik, Swing, Probability und Bedingungen |
| `transport.rs` | Transportzeit in 24 PPQN, MIDI-Clock-Modi, quantisierte Szenenwechsel, Performance Capture sowie Take-, Song- und Timeline-Wiedergabe |
| `arpeggiator.rs` | Live-Arpeggiator: Notenvorrat, Latch, Sequenzaufbau und zeitgenaue Arp-Noten |
| `generator.rs`, `scene_generator.rs` | Reihen- und Szenengenerator mit Rollen, Harmonie und Energie |
| `midi_export.rs`, `midi_import.rs` | Standard-MIDI-Dateien schreiben (Type 0/1, mit Validator) und lesen |
| `persistence.rs`, `library.rs`, `presets.rs` | Projektdateien, Autosave, Einstellungen, Projektbrowser-Daten, Arp-Presets und Geräteprofile |
| `step_edit.rs`, `take_edit.rs` | Bearbeiten von Step-Bereichen und Performance-Takes |

**Wurzel-Crate `klaus-sequencer-58`**: die Standalone-App

| Modul | Verantwortung |
|---|---|
| `src/sequencer.rs` | eigener Sequencer-Thread: plant Step- und Arp-Noten, Clock-Pulse und Panic 25 ms im Voraus mit exakten Zeitpunkten; wertet eingehende Clock im Follower-Modus aus |
| `src/midi.rs` | MIDI-Ein- und -Ausgänge über midir, Scheduler mit hochauflösenden Timern |
| `src/host.rs` | `StandaloneHost`: erfüllt die Host-Schnittstelle der Oberfläche mit echten Ports und dem Sequencer-Thread |
| `src/main.rs` | eframe-Fenster, Icon, Start mit Projektdatei aus der Kommandozeile |

**`crates/klaus-ui`**: die egui-Oberfläche (Abhängigkeiten: `klaus-core`, egui, image, rfd; eframe nur mit dem Feature `eframe` für die App; kein midir)

| Modul | Verantwortung |
|---|---|
| `host.rs` | die Host-Schnittstelle: Ports auflisten, verbinden, Nachrichten und Panic senden, Ereignisse abholen und Projekt und Transport pro Bild an den Klangerzeuger verleihen; dazu `SilentHost` für Tests |
| `app/` | `mod.rs` mit Zustand und Frame-Ablauf, je ein Modul für Leisten, Matrix, Piano-Roll, Inspector, Generatoren, Szenen-Timeline, Performance, Composer, Import, Projektbrowser, Info und Projektdateien |
| `theme.rs` | Farben, Abstände und visuelle Sprache |

Reine MIDI-Bytes (Note-On/Off, Controller, Programmwechsel, Panic, Verbindungsstatus) liegen in `klaus-core/src/midi_message.rs`, damit Oberfläche, App und Plug-in dieselben Helfer nutzen. Die App reicht alle Module unter ihren gewohnten Namen weiter (`klaus_sequencer_58::model`, `klaus_sequencer_58::app` usw.). Das Plug-in wird später eine zweite Umsetzung der Host-Schnittstelle; siehe [Plug-in-Konzept](docs/konzept-plugin.md).

**`crates/klaus-plugin`**: CLAP-Plug-in (Abhängigkeiten: `klaus-core`, `klaus-ui` ohne eframe, nice-plug mit Editor und ohne VST3, nice-plug-egui)

| Modul | Verantwortung |
|---|---|
| `player.rs` | Klaus im Takt der DAW: rechnet die Step-Engine blockweise weiter, legt jede Note auf ihr Sample, teilt Blöcke am Loopende und setzt sich bei Sprüngen still auf die neue Position |
| `lib.rs` | nice-plug-Anbindung: Transport der DAW lesen, eigene und durchgereichte Noten zeitlich sortiert ausgeben |
| `tests/clap_host.rs` | Test-Host: lädt das gebaute Plug-in über CLAP und vergleicht seine Noten mit dem `Player` |
| `tests/no_alloc.rs` | prüft mit einem zählenden Allokator, dass der Audio-Thread keinen Speicher anfordert, auch bei Songs mit Szenenwechseln |
| `arp.rs` | Arpeggiator für den Audio-Thread: spielt wie der der App, hält seine Noten aber in festen Feldern; ein Test vergleicht beide Note für Note |
| `editor.rs` | Plug-in-Fenster mit nice-plug-egui: baut beim Öffnen eine `KlausApp` mit dem `PluginHost` und baut sie beim Schließen wieder ab |
| `bridge.rs` | Brücke zwischen Fenster und Audio-Thread: Das Fenster hat seine eigene Projektkopie und schickt Änderungen als fertige Kopie hinüber; zurück kommen Lauflichter und Wiedergabestatus. `PluginHost` erfüllt damit die Host-Schnittstelle der Oberfläche |
| `store.rs` | Projekt im DAW-Projekt: speichert das Projekt-JSON, baut beim Laden auf dem Hauptthread einen neuen `Player` und übergibt ihn ohne Warten an den Audio-Thread |
| `tests/song_export.rs` | spielt die drei Beispielsongs und vergleicht jede Note mit dem MIDI-Export |

Was aus einem Step welche Noten macht (Mute, Solo, Probability, Ratchets, Gate), steht seit dem Prototyp in `klaus-core/src/render.rs`; Sequencer-Thread und Plug-in nutzen dieselbe Funktion.

### Timing

Seit dem Umbau für v0.10 hängt das hörbare Timing nicht mehr an der Bildwiederholung. Ein eigener Sequencer-Thread wacht etwa jede Millisekunde auf und plant alles, was in den nächsten 25 ms fällig wird: Step-Noten mit Ratchets und Gates, Arpeggiator-Noten, MIDI-Clock-Pulse und Panic-Nachrichten an Clipgrenzen. Jede Nachricht trägt dabei ihren exakten Zeitpunkt; der MIDI-Worker sendet sie mit hochauflösenden Windows-Timern pünktlich. Ein Fenster, das gerade nicht neu zeichnet, minimiert ist oder kurz hängt, verschiebt damit keine Note mehr.

Im Follower-Modus gehen eingehende Clock-, Start-, Continue- und Stop-Bytes vom MIDI-Eingang direkt an den Sequencer-Thread. Das Tempo wird aus den Empfangszeitpunkten der Pulse geschätzt, nicht mehr aus den Zeitpunkten, zu denen die Oberfläche zufällig nachgesehen hat.

Projekt und Transport liegen in einem gemeinsamen Zustand. Die Oberfläche leiht ihn sich für jeden Frame aus und gibt ihn danach zurück. Änderungen an Steps, Mute oder Szenen wirken deshalb mit höchstens 25 ms Verzögerung, also weniger als ein Sechzehntel bei 150 BPM.

Die Engine kennt weder Windows-Fenster noch Plug-in-APIs. Deshalb nutzen Standalone-App und CLAP-Plug-in dasselbe musikalische Herz, und weitere Formate wären ein Adapter, kein Umbau.

## Selbst bauen

### Systemanforderungen

- Windows 10 oder Windows 11, alternativ Linux (x86_64) mit X11 oder XWayland, siehe [Unter Linux bauen](#unter-linux-bauen)
- Rust 1.95 oder neuer
- Cargo
- ein MIDI-Interface oder virtueller MIDI-Port für externe Klangerzeugung

### Repository klonen

```powershell
git clone https://github.com/kolkrabeofdoom/klaus-sequencer-58.git
cd klaus-sequencer-58
```

### Entwicklungsstart

```powershell
cargo run
```

### Release-Build

```powershell
cargo build --release
```

Die ausführbare Datei liegt anschließend unter:

```text
target\release\klaus-sequencer-58.exe
```

### Tests und statische Prüfung

```powershell
cargo test --workspace
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo fmt --all --check
```

Die Tests decken unter anderem Kettenvalidierung, Skip-Zyklen, Laufrichtungen, reproduzierbare Probability, Swing, Patternwechsel, Autosave und Arpeggiator-Reihenfolgen ab.

### Unter Linux bauen

K.L.A.U.S. lässt sich unter Linux bauen und starten, und die Tests laufen dort vollständig durch. Ausprobiert ist das bisher unter Arch Linux. Offiziell unterstützt wird Linux noch nicht: Es gibt keine Release-Builds und keinen Installer. Die CI testet und baut aber auch unter Linux (Ubuntu 22.04) und hängt an jeden Lauf das Archiv `KLAUS-Sequencer-58-Linux-x64.tar.gz` mit Binary, Symbol und Beispielprojekten. Für das Binary braucht das System nur `libasound2` bzw. `alsa-lib`, die übliche Desktop-Installationen ohnehin mitbringen.

Für den MIDI-Zugriff über ALSA braucht der Build die ALSA-Header und `pkg-config`, für die Dateidialoge seit egui 0.37 außerdem die Wayland-Header:

```bash
# Debian, Ubuntu
sudo apt install build-essential pkg-config libasound2-dev libwayland-dev
# Fedora
sudo dnf install gcc pkgconf-pkg-config alsa-lib-devel wayland-devel
# Arch
sudo pacman -S --needed base-devel pkgconf alsa-lib wayland
```

Rust 1.95 oder neuer kommt am einfachsten über [rustup](https://rustup.rs). Danach baut `cargo build --release` wie unter Windows, die ausführbare Datei liegt unter `target/release/klaus-sequencer-58`. Gestartet wird sie so:

```bash
env -u WAYLAND_DISPLAY LOCALAPPDATA="$HOME/.local/share" ./target/release/klaus-sequencer-58
```

Für `cargo run` gilt dasselbe. Die beiden Variablen gleichen zwei Lücken aus, die es derzeit noch gibt:

- `env -u WAYLAND_DISPLAY` öffnet das Fenster über X11 bzw. XWayland. Unter Wayland bricht der Start mit `Glutin(... NotSupported("provided native window is not supported"))` ab, weil eframe ohne seine Wayland-Unterstützung gebaut wird.
- `LOCALAPPDATA` legt fest, wohin Autosave, Presets und Einstellungen geschrieben werden. Ohne die Variable landen sie im temporären Verzeichnis (meist `/tmp`) und sind nach einem Neustart weg.

Weitere Unterschiede zu Windows:

- Dateidialoge laufen über das XDG-Desktop-Portal, `xdg-desktop-portal` muss also laufen. Die gängigen Desktops bringen es mit.
- ALSA hängt Client- und Portnummern an die MIDI-Portnamen an (etwa `Midi Through:Midi Through Port-0 14:0`). Ändern sich die Nummern nach dem Umstecken oder einem Neustart, findet ein gespeichertes Projekt seinen Ausgang nicht wieder, und man wählt ihn neu aus.
- Der Projektordner liegt im XDG-Dokumente-Ordner, etwa `~/Dokumente/KLAUS Sequencer 58`.
- Startmenü-Eintrag und Dateizuordnung für `.klaus58` gibt es noch nicht.

#### Klang mit FluidSynth

K.L.A.U.S. erzeugt selbst keinen Ton, er schickt MIDI an einen Port, und erst ein Synthesizer daran macht daraus Klang. Auf einem frischen Linux gibt es meist nur den Port "Midi Through", der die Noten weiterreicht, ohne dass jemand zuhört. Ohne Hardware-Synth hilft FluidSynth mit einer General-MIDI-SoundFont:

```bash
# Debian, Ubuntu (SoundFont unter /usr/share/sounds/sf2/)
sudo apt install fluidsynth fluid-soundfont-gm
# Fedora
sudo dnf install fluidsynth fluid-soundfont-gm
# Arch
sudo pacman -S fluidsynth soundfont-fluid
```

FluidSynth läuft dann als ALSA-MIDI-Client und gibt über PulseAudio bzw. PipeWire aus:

```bash
fluidsynth -a pulseaudio -m alsa_seq -i -s /usr/share/soundfonts/FluidR3_GM.sf2
```

In K.L.A.U.S. die MIDI-Ports aktualisieren, den Ausgang "FLUID Synth" wählen, verbinden und Play drücken. Ohne Programmwechsel klingt jeder Kanal wie ein Klavier, Kanal 10 spielt Schlagzeug. Andere Instrumente wählt man über die [Bank- und Programmwahl](#bank--und-programmwahl). FluidSynth läuft, solange das Terminal offen ist. Meldungen wie `ALSA lib pcm_dmix.c ... unable to open slave` beim Start sind harmlos, wichtig ist die Zeile `Using PulseAudio driver`.

## Projektdateien und Autosave

### Projektbrowser

**PROJEKTE** in der Projektleiste öffnet den Projektbrowser. Auf Wunsch erscheint er auch gleich beim Start („BEIM START ZEIGEN“); schließt man ihn, geht es mit dem Autosave weiter, wo man aufgehört hat.

- **ZULETZT GEÖFFNET:** die letzten zwölf geöffneten oder gespeicherten Projekte als Karten mit Titel, Tempo, Szenen, Clips und Alter der Datei. Das kleine x nimmt eine Karte aus der Liste, die Datei bleibt.
- **PROJEKTORDNER:** alle Projekte im Projektordner und eine Ebene darunter, neueste zuerst. Standard ist `Dokumente\KLAUS Sequencer 58`; auch ein nach OneDrive umgeleiteter Dokumente-Ordner wird gefunden. **ÄNDERN …** wählt einen anderen Ordner, **STANDARD** kehrt zurück. **SPEICHERN UNTER** schlägt den Projektordner und einen Dateinamen aus dem Projekttitel vor.
- **NEUES PROJEKT** beginnt mit leeren Reihen, aber mit der gewohnten Kettenaufteilung und den MIDI-Routen. **DATEI ÖFFNEN …** holt Projekte von überall.
- **Ungesicherte Änderungen:** Hat das aktuelle Projekt Änderungen, die noch in keiner Datei stehen, fragt der Browser vor dem Wechsel: speichern, verwerfen oder abbrechen. Klaus wirft nichts weg, ohne vorher zu fragen.

Wird K.L.A.U.S. mit einer Projektdatei als Argument gestartet, etwa per Doppelklick im Explorer, öffnet er direkt dieses Projekt.

### Dateien

Projekte heißen `Name.klaus58` und enthalten JSON. Bis v0.13 lautete die Endung `.klaus58.json`; solche Dateien öffnen und erscheinen weiterhin im Browser, gespeichert wird unter der neuen Endung. Der Grund: Windows ordnet Dateien nach dem Teil hinter dem letzten Punkt zu, für den Explorer wäre `.klaus58.json` also bloß JSON, und eine Dateizuordnung würde alle JSON-Dateien kapern.

Der Projektzustand ist versioniert. Seit v0.11 schreibt K.L.A.U.S. Projektformat 9; neu darin sind die A:B-Bedingungen der Steps. Format 8 brachte die persistente Szenen-Timeline. Ältere Projektdateien werden beim Öffnen automatisch auf den aktuellen Stand ergänzt. Autosaves werden atomisch geschrieben: Eine temporäre Datei wird erst nach erfolgreichem Schreiben aktiviert; vorhandene Daten erhalten währenddessen eine Sicherung.

Standardpfad unter Windows:

```text
%LOCALAPPDATA%\KLAUS Sequencer 58\autosave.klaus58.json
```

Falls `%LOCALAPPDATA%` nicht verfügbar ist, wird `%APPDATA%` und anschließend das temporäre Systemverzeichnis verwendet.

Eigene Arp-Presets und Geräteprofile liegen projektübergreifend im selben Ordner in `presets.klaus58.json` und werden ebenfalls erst vollständig geschrieben, bevor sie die alte Datei ersetzen. Die Zuletzt-Liste, der gewählte Projektordner und die Startoption des Browsers stehen daneben in `settings.klaus58.json`.

## Mitmachen

Beiträge, Fehlermeldungen und musikalische Erfahrungsberichte sind willkommen. Besonders hilfreich sind:

- reproduzierbare MIDI-Probleme mit Geräte- und Kanalangabe
- Touch-Erfahrungen auf Convertibles und Tablets
- Timing-Beobachtungen unter realer Last
- Vorschläge für zugängliche Bedienung
- Tests mit externen Synthesizern und Drumcomputern
- konstruktive Ideen zu Szenen, Clock und Performance Capture

Bitte bleibt solidarisch, respektvoll und menschenfreundlich. Diskriminierung, Menschenfeindlichkeit und autoritäres Platzhirschgehabe passen weder zu freier Software noch in Klaus’ Studio. Unterschiedliche Perspektiven sind ausdrücklich erwünscht; Kabel dürfen sich kreuzen, Grenzen der Beteiligten nicht.

Vor einem Pull Request:

```powershell
cargo fmt --all --check
cargo test --workspace
cargo clippy --workspace --all-targets --all-features -- -D warnings
```

## Design- und Namenshinweis

Klaussequencer58 ist eine eigenständige fiktive Figur. Er stellt weder Klaus Schulze noch eine andere reale Person dar. Generische Acid-Sequencer im Bildmaterial tragen keine Markenlogos.

## Lizenz

Der Programmcode steht unter **GNU Affero General Public License v3.0 or later** (`AGPL-3.0-or-later`). Siehe `LICENSE`.

Bildmaterial und die Figur Klaussequencer58 werden gemeinsam mit dem Repository veröffentlicht. Wer das Material außerhalb des Projekts weiterverwendet, soll Urheberschaft und Lizenzhinweise respektieren und die Figur nicht für diskriminierende, militaristische oder menschenfeindliche Inhalte einsetzen.

---

**K.L.A.U.S. Sequencer 58** – gebaut für unabhängige Steps, gemeinsame Grooves und eine Zukunft, in der MIDI-Kanäle kooperieren, ohne ihre Eigenheiten aufgeben zu müssen.

*Klaus hat die Clock.*
