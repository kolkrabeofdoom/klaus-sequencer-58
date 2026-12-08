# Changelog

## Unveröffentlicht

- Fahrplan: Klaus bleibt bei CLAP. Das geplante VST3 (v2.1) ist gestrichen; für Ableton Live und Cubase bleibt die Standalone-App mit virtuellem MIDI-Port, notfalls der clap-wrapper. README und Plug-in-Konzept erklären die Entscheidung

## 2.0.0 – Klaus zieht ins Studio (Dezember 2026)

K.L.A.U.S. läuft jetzt auch als CLAP-Plug-in in der DAW, mit derselben Oberfläche, im Takt der DAW und mit seinem Projekt im DAW-Projekt. Die Standalone-App bleibt, wie sie war; der Umbau v1.2 erscheint mit diesem Release. Die Etappen im Einzelnen:

- Plug-in-Konzept in `docs/konzept-plugin.md`: CLAP zuerst, VST3 danach, nice-plug als Framework, Timing im Host-Takt, Workspace-Umbau als Vorstufe
- Fahrplan um v1.2 (Umbau), v2.0 (CLAP-Plug-in) und v2.1 (VST3) ergänzt

### v2.0, Etappe 5 – Klaus läuft frei und zieht ein

- „Frei laufen“: Steht die DAW, spielt Klaus im zuletzt gemeldeten Tempo nahtlos im Raster weiter; startet sie wieder, übernimmt sie und Klaus setzt sich auf ihre Position. Als DAW-Regler automatisierbar und im Plug-in-Fenster als Schalter neben der Statuszeile, die jetzt auch das Tempo zeigt („IM TAKT DER DAW · 120.0 BPM“ bzw. „LÄUFT FREI · …“)
- Neuer Host-Test: Eine DAW-Pause mit „Frei laufen“ klingt Note für Note so, als liefe die DAW einfach weiter
- Installer: neue Aufgabe „CLAP-Plug-in installieren“. Pro Benutzer landet es in `%LOCALAPPDATA%\Programs\Common\CLAP`, bei Installation für alle Benutzer (Auswahl am Anfang des Installers) in `C:\Program Files\Common Files\CLAP`, wo auch Zrythm 1.x und FL Studio suchen
- Releases bekommen ab 2.0 zusätzlich die `.clap`-Datei mit Prüfsumme und Build-Attestation; der Windows-Build baut das Plug-in für den Installer mit
- Im Plug-in zeigt die Oberfläche bei Projekten im Follower-Modus nicht mehr „WARTE AUF MIDI CLOCK“

### v2.0, Etappe 4b – Klaus arpeggiert für die DAW

- Arpeggiator im Plug-in: Tasten vom Noten-Eingang der DAW speisen den Arpeggiator der im Fenster gewählten Kette direkt im Audio-Thread, auf das Sample genau und auch bei geschlossenem Fenster (dann spielt er auf der ersten Kette mit eingeschaltetem Arp). Ist der Arp an, werden die Tasten nicht zusätzlich durchgereicht
- `LiveArp` hält Tasten, Latch, Reihenfolge und Anschläge in festen Feldern statt in Mengen und Maps und fordert so keinen Speicher an. Ein Test spielt ihn gegen den Arpeggiator der App in allen fünf Modi, mit und ohne Latch, mit bis zu vier Oktaven und drei Ratchets: Note für Note gleich
- „Latch leeren“, weiche Panik und Panik aus dem Fenster erreichen auch den Arpeggiator
- Neuer Host-Test: Eine Taste am Eingang des geladenen Plug-ins startet den Arp genau an ihrem Sample, danach im Sechzehntelraster über zwei Oktaven
- Weiter offen für 2.0: „Frei laufen“ und die Installer-Option (folgen in Etappe 5)

### v2.0, Etappe 4 – Klaus spielt live mit

- Szenen live im Plug-in: Ein Klick in der Szenenleiste startet die Szene im Audio-Thread, sofort bei stehender DAW, sonst an der nächsten Grenze nach der Szenen-Quantisierung des Projekts, genau im Takt der DAW. Das Fenster zieht Szenenwechsel nach, auch die aus einem laufenden Song
- Automatisierbare Regler für die DAW: „Szene“ (0 = nichts tun, 1 bis 32 startet die Szene), „Transposition“ (±24 Halbtöne für Melodie-Reihen) und „Stumm“ für jede der acht Reihen. Stummschalten und Transponieren ändern das Projekt nicht, An und Aus einer Note bleiben auch beim Umschalten während einer Note zusammen
- Noten vom Eingang der DAW erreichen das offene Fenster: Akkordeingabe, Step-Aufnahme und quantisierte Live-Aufnahme funktionieren im Plug-in. MIDI-Thru der Oberfläche ist dort aus, weil die DAW den Eingang ohnehin durchreicht
- Auch dabei kein Speicher im Audio-Thread; ein Test startet im Wechsel Szenen, schaltet Reihen stumm und transponiert
- clap-validator prüft jetzt auch die Parameter; der Szenen-Regler versteht „-“ als Eingabe
- Noch offen: Arpeggiator aus dem Noten-Eingang (folgt in Etappe 4b)

### v2.0, Etappe 3 – Klaus zeigt Gesicht

- Das Plug-in hat ein Fenster: die gewohnte K.L.A.U.S.-Oberfläche über nice-plug-egui (egui 0.37, dieselbe Version wie die App). Ports, MIDI-Clock, MIDI-Leiste und Transportknöpfe sind im Plug-in ausgeblendet; oben steht stattdessen, ob die DAW gerade spielt
- Bearbeiten im Fenster wirkt sofort im laufenden Plug-in und landet beim Speichern im DAW-Projekt. Lädt die DAW einen anderen Zustand, zeigt ein offenes Fenster das neue Projekt
- Lauflichter und Wiedergabestatus kommen vom Audio-Thread zurück; Panik und Vorhören aus dem Fenster gehen an den Noten-Ausgang
- `klaus-ui` braucht eframe nur noch für die App (Feature `eframe`, Standard): `KlausApp::new` nimmt einen egui-Kontext, `KlausApp::show` zeichnet ein Bild. Neue Host-Methoden `hosted_project` und `standalone`; im Plug-in speichert die Oberfläche keinen Autosave
- Noch nicht im Plug-in: Szenen live während der Wiedergabe starten, Arpeggiator und Aufnahme aus dem Noten-Eingang; das kommt mit Etappe 4

### v2.0, Etappe 2 – Klaus merkt sich, was er spielt

- Projekt im DAW-Projekt: Das Plug-in speichert sein Projekt im Zustand, den die DAW mit ihrem Projekt sichert, und lädt es beim Öffnen wieder. Der neue Player entsteht auf dem Hauptthread und wird dem Audio-Thread ohne Warten übergeben; der alte beendet vorher seine Noten
- Startprojekt für neue Plug-ins: in der Standalone-App unter Info → Plug-in wählbar („Dieses Projekt“ oder „Demo-Szene“)
- Songs im Takt der DAW: Hat das Projekt Song-Clips, spielt Klaus den Song ab Takt 1 der DAW, sonst loopt er die Szene. Sprünge spielen still vom Songanfang bis zur Zielposition, damit Szenen, Clips und Zufallsfolgen genau dort stehen, wo sie beim Durchspielen stünden
- Kein Speicher im Audio-Thread auch bei Songs mit Szenenwechseln: Patterns werden an Ort und Stelle kopiert, Szenen und Clips nicht mehr geklont, Statuszeilen schreiben in ihren vorhandenen Puffer, die Automations-Merkliste behält ihren Speicher
- Abgleich mit dem MIDI-Export: Die drei Beispielsongs spielen im Plug-in Note für Note wie in der exportierten MIDI-Datei
- Korrektur, auch in der Standalone-App: Ratchets teilen jetzt den Step so, wie er mit Swing tatsächlich dauert, statt die ungeswingte Länge. Bisher konnten Ratchets auf langen Swing-Steps zu früh enden und auf kurzen über den Step hinausragen; der MIDI-Export rechnete schon immer so. Gefunden hat das der neue Abgleich

### v2.0, Etappe 1 – Klaus hält die Luft an

- Kein Speicher mehr im Audio-Thread: Step-Engine und Transport bekommen Varianten, die in vorab reservierte Puffer schreiben (`update_into`, `drain_outputs_into`); die Zufallsrichtung wählt ihren Step ohne Zwischenliste; nach einem Stopp behält die Engine ihre Puffer; Sprünge spulen in 50-ms-Häppchen vor; Sortieren und Zusammenführen der Ereignisse kommen ohne Hilfsspeicher aus
- Test mit zählendem Allokator: Wiedergabe, Loop, Sprünge und Stopp fordern nach dem Aufwärmen keinen einzigen Speicherblock an
- Test-Host mit `clack-host`: lädt das gebaute Plug-in wie eine DAW, spielt eine Session mit sechs Blockgrößen, Loop mitten im Block, Sprung, Tempowechsel, Stopp und Neustart und vergleicht alle 500 Noten-Ereignisse mit dem `Player`; ein zweiter Test prüft, dass keine Taste doppelt angeschlagen wird und keine hängen bleibt

### v2.0-Prototyp – Klaus hört zu

- Neues Crate `crates/klaus-plugin`: K.L.A.U.S. als CLAP-Plug-in auf Basis von nice-plug, noch ohne Oberfläche. Spielt die Demo-Szene im Takt der DAW über einen Noten-Ausgang, jede Kette auf ihrem Kanal; eingehende Noten und Audio laufen unverändert durch
- Timing im Host-Takt: Noten sitzen auf ihrem Sample, unabhängig von der Blockgröße; endet ein Loop mitten im Block, wird der Block dort geteilt; bei Sprüngen und Stopp gehen hängende Noten zuerst aus, dann setzt Klaus still auf der neuen Position an; Tempo folgt der DAW
- Sieben Timing-Tests mit simuliertem Transport (Blockgrößen von 64 bis 4096, Start mitten im Takt, Loop auf und zwischen Blockgrenzen, Sprung, Tempo, Stopp)
- CI baut die `.clap`-Datei, prüft sie mit clap-validator (33 bestanden, 0 fehlgeschlagen) und legt sie als Artefakt ab
- Abgenommen in Reaper und Zrythm: lädt fehlerfrei und spielt im Takt der DAW
- Die Übersetzung von Steps in Noten (Mute, Solo, Probability, Bedingungen, Ratchets, Gate, Transposition) liegt jetzt als `render` in `klaus-core`; Sequencer-Thread und Plug-in nutzen dieselbe Funktion

### v1.2 – Klaus räumt auf (erscheint mit 2.0)

- egui und eframe von 0.32 auf 0.37, die Version, die auch der egui-Adapter des Plug-in-Frameworks nutzt
- Panels hängen jetzt an der Wurzel-Oberfläche statt am Kontext (`egui::Panel` statt `TopBottomPanel`/`SidePanel`), `App::ui` statt `App::update`
- Wischen scrollt Listen nur noch per Touch, nicht mehr mit gedrückter Maustaste (neuer egui-Standard); Malen per Maus über die Matrix klappt dadurch ohne Mitscrollen
- Szenenleiste: In schmalen Fenstern ist das Namensfeld kürzer, und die Szenentasten rücken bei Platzmangel in eine eigene Zeile, statt über den Rand zu ragen
- großes Piano-Roll-Fenster startet 20 Punkte höher, damit der Notenbereich so groß bleibt wie vorher
- mindestens Rust 1.95 (Vorgabe von egui 0.37), auch in der CI
- Linux-Build braucht zusätzlich die Wayland-Header (`libwayland-dev`, `wayland-devel` bzw. `wayland`), README und CI ergänzt
- Cargo-Workspace: Der musikalische Kern (Modell, Engine, Transport, Arpeggiator, Generatoren, MIDI-Dateien, Presets, Projektdateien) ist jetzt das eigene Crate `crates/klaus-core` ohne Oberfläche und MIDI-Ports; die App reicht ihn unter den gewohnten Modulnamen weiter
- Die Oberfläche ist jetzt das eigene Crate `crates/klaus-ui` und spricht nur noch über eine schmale Host-Schnittstelle (Ports, Senden, Panic, Ereignisse, Zustand pro Bild verleihen) mit ihrer Umgebung statt über rund 20 direkte Aufrufe an midir und den Sequencer-Thread; die Standalone-App erfüllt sie mit `StandaloneHost`, das Plug-in wird die zweite Umsetzung
- Der Sequencer-Thread wartet während eines Bildes nicht mehr an der Sperre, sondern sieht ein Flag und schläft eine Millisekunde; hörbar ändert sich nichts
- MIDI-Byte-Helfer und Verbindungsstatus liegen jetzt in `klaus-core` (`midi_message`)
- CI testet, prüft und formatiert den ganzen Workspace; die Version steht einmal in `[workspace.package]`

## 1.1.0 – Klaus bekommt Fingerspitzengefühl (Dezember 2026)

K.L.A.U.S. passt jetzt auch auf kleine Convertibles bei hoher Windows-Skalierung und lernt die üblichen Touch-Gesten.

### Skalierung und kompaktes Layout

- kompaktes Layout für kleine logische Fenster, etwa Convertibles mit 1920 × 1280 bei 150 und 200 %: Die MIDI-Leiste klappt unter 900 Punkten Höhe ein und lässt sich über **MIDI** zurückholen
- in schmalen Fenstern wandert die MIDI-Clock in die MIDI-Leiste, Reihentasten werden schmaler, Dateiname und Szenenstatus stehen im Tooltip
- korrigiert: Bei 200 % ragte das Piano-Roll unten aus dem Fenster, die Projektleiste rechts heraus, und M/S der Matrixzeilen waren abgeschnitten; die Stepbreite rechnet jetzt mit den echten Abständen des Themes
- das Piano-Roll startet so hoch, dass alle acht Matrixreihen sichtbar bleiben, unter 700 Punkten eingeklappt; neue Taste EINKLAPPEN/AUSKLAPPEN
- Mindestfenster 900 × 600 statt 1024 × 720, passt damit auch bei 200 %
- UI-Größe 80–150 % per Strg + / - / 0 oder im INFO-Fenster, gespeichert in `settings.klaus58.json`
- Layout-Test für 1920 × 1280 bei 100, 125, 150 und 200 % sowie für das Mindestfenster

### Touch-Gesten

- **Steps malen:** Wischen über eine Matrixzeile setzt alle berührten Steps auf denselben Zustand (aktiv oder still; im Perform-Modus Live-Skips); ein Tipp ohne Wischen bleibt ein Tipp, und während des Strichs scrollt die Matrix nicht
- **Langes Drücken** wirkt wie Rechtsklick: auf Matrix-Steps Skip, auf Stepnummern im Piano-Roll Auswahl erweitern
- **Spreizen** zoomt Composer und Take-Zeitleiste, im Piano-Roll werden die Notenzeilen bis aufs Doppelte größer; Touchpad-Spreizen und Strg + Mausrad wirken genauso
- **Doppeltipp** auf Lineal, Marker- oder Clipzeile im Composer und auf die Take-Zeitleiste passt den Zoom ein
- Tests spielen Wischen, langes Drücken, Doppeltipp und Spreizen als echte Eingaben ab

### Kleinigkeiten

- die Hinweiszeile der Matrix nennt die Gesten; rechts steht die echte aktive Szene und der Projekttitel statt eines festen Platzhalters
- das Infofenster zeigt die Version ohne „PROTOTYPE“

## 1.0.0 – Klaus geht auf Tour (Dezember 2026)

Die erste Version, die sich wie ein fertiges Programm installieren lässt. Musikalisch ist alles aus 0.13 an Bord; neu ist alles drumherum.

### Installer

- **Installer** (Inno Setup, deutsch und englisch): installiert pro Benutzer ohne Adminrechte nach `%LOCALAPPDATA%\Programs\KLAUS Sequencer 58`, Startmenü, optionale Desktop-Verknüpfung
- Dateizuordnung für `.klaus58`: Doppelklick auf ein Projekt öffnet es
- drei Beispielprojekte nach `Dokumente\KLAUS Sequencer 58\Beispiele`: „Night Drive“, „Kosmische Kadenz“ und „Pendel in A-Moll“; sie werden nie überschrieben und bei der Deinstallation nicht gelöscht
- Updates installieren über die vorhandene Version; die Deinstallation lässt Projekte, Beispiele und Autosave stehen
- die portable EXE bleibt zusätzlich im Release
- Programmsymbol: die orangefarbene 58-Plakette in EXE, Fenster, Taskleiste und Installer

### Projektbrowser

- **PROJEKTE** in der Projektleiste (ersetzt ÖFFNEN): Zuletzt-Liste mit zwölf Einträgen, Projektordner mit Karten für Titel, Tempo, Szenen, Clips und Alter, NEUES PROJEKT und DATEI ÖFFNEN
- erscheint auf Wunsch beim Start statt des Infofensters; „BEIM START ZEIGEN“ lässt sich abschalten
- Projektordner standardmäßig `Dokumente\KLAUS Sequencer 58` (auch nach OneDrive umgeleitet), änderbar; SPEICHERN UNTER schlägt ihn samt Dateinamen aus dem Titel vor
- Nachfrage bei ungesicherten Änderungen vor dem Öffnen oder Neuanlegen: speichern, verwerfen oder abbrechen
- eine Projektdatei als Startargument wird direkt geöffnet
- neue Datei `settings.klaus58.json` neben dem Autosave für Zuletzt-Liste, Projektordner und Startoption

### Projektdateien

- Projekte heißen jetzt `Name.klaus58`, weil Windows Dateien nur nach der letzten Endung zuordnet; ältere `.klaus58.json`-Projekte öffnen weiterhin und erscheinen im Browser
- Projektformat unverändert (9)

### Releases und Vertrauen

- Releases bleiben bewusst ohne Codesignierung; die Codesignierung ist aus dem Fahrplan gestrichen
- stattdessen erzeugt der Release-Job eine Build-Attestation von GitHub für Installer und EXE, prüfbar mit `gh attestation verify`, dazu SHA-256-Prüfsummen in jeder Release-Info
- Releases entstehen vollständig in der CI aus Tag und `release-notes/`; der Job prüft, dass Tag und Version zusammenpassen
- README: Abschnitt „Unsigniert, aber nachprüfbar“ mit SmartScreen-Hinweis

### Fahrplan

- Touch-Gesten und Skalierungstests sind ein eigenes Paket: v1.1 „Klaus bekommt Fingerspitzengefühl“

## 0.13.0 – Klaus liest fremde Partituren (7. Dezember 2026)

Erstes Release seit 0.9.6. Es enthält alle Änderungen aus 0.10 bis 0.13; die Zwischenstände wurden nicht einzeln veröffentlicht.

### 0.13 – Klaus liest fremde Partituren

- MIDI-Export in drei Varianten, wählbar neben **MIDI EXPORT**: Type 1 mit einer Spur je Kette (wie bisher), Type 1 mit einer Spur je Reihe, Type 0 mit einer einzigen Spur
- Reihenspuren heißen „Kette · Reihe“; Programmwechsel und Automation stehen nur einmal pro Kette
- der interne Validator prüft jetzt auch das jeweilige Format
- **MIDI IMPORT** im Composer: Standard-MIDI-Dateien (Type 0 und 1) werden zu einer neuen Szene mit einem neuen Pattern je Kette
- Importdialog: Part je Kette wählen (Vorschlag: Kanal 10 in Drumketten), Starttakt, Szenenname, Tempo optional; Live-Vorschau, wie viele Noten passen
- Raster nach der Step-Teilung der Kette; Velocity, Gate und Akkorde bleiben erhalten
- Drumnoten werden über das Geräteprofil der Kette umgelegt, mit Ersatz aus derselben Instrumentenfamilie
- Leser robust gegen kaputte Dateien: Running Status, Velocity-0-Note-Offs, SysEx, unbekannte Chunks; SMPTE-Zeitbasis wird abgelehnt
- Test: exportierte Szene kommt nach dem Import Step für Step zurück
- **Szenengenerator** (GANZE SZENE … im Generatorfenster): erzeugt alle Reihen auf einmal mit abgestimmten Rollen
- gemeinsame Akkordfolge aus Skalen-Dreiklängen: Bordun, Pendel, Kadenz, Aufstieg; Bass auf Grundtönen, Akkord-Puls spielt den Akkord, Melodien landen auf schweren Zählzeiten auf Akkordtönen
- rhythmische Abstimmung: Bass weicht der Kick aus (außer auf 1 und 3), die Gegenmelodie antwortet dem Ostinato
- Energieregler für Dichte und Hitze aller Rollen; einzelne Reihen lassen sich behalten und zählen trotzdem mit
- Live-Vorschau aller acht Reihen; Ergebnis als neue Szene mit neuen Pattern
- Energie und Akkordfolge im Projekt gespeichert, ältere Projekte laden mit Standardwerten
- README auf den Stand von v0.13 gebracht, Roadmap bis v0.13 als erledigt markiert
- Releases entstehen automatisch: Ein Versions-Tag veröffentlicht die EXE aus dem CI-Build mit SHA-256 und der Notiz aus `release-notes/`

### 0.12 – Klaus zeichnet Kurven

- Composer-Fahrplan als zeitproportionale Zeitleiste mit Taktlineal, Cursor und Abspielposition
- Zoom mit **-**, **+** und **EINPASSEN**; die Linealbeschriftung passt sich dem Zoom an
- benannte Abschnittsmarker im Composer, gespeichert im Projekt; setzen, umbenennen, verschieben, löschen
- Songwiedergabe **AB CURSOR** und **AB MARKER**: aktiviert den Clip an dieser Stelle und holt Take-Ereignisse bis dorthin nach
- CC-Automationsspuren im Composer: beliebig viele Spuren, je Kette und CC-Nummer, mit Punkten und linearen Verläufen über den ganzen Song
- Punkte per Tipp setzen (auf Sechzehntel gerastet), ziehen, genau einstellen und löschen; Ziehen nur in den Spuren, damit die Zeitleiste per Wischen scrollbar bleibt
- Wiedergabe pulsgenau über den Sequencer-Thread, nur bei Wertänderung; beim Start erhält jedes Ziel sofort seinen aktuellen Wert
- MIDI-Export schreibt die Automation als Control-Change-Ereignisse in die Spur der jeweiligen Kette
- Performance-Takes taktweise bearbeiten: Bereich wählen (von/bis, = BLOCK, = GANZER TAKE), **KOPIEREN**, **BEREICH ENTFERNEN**
- **EINFÜGEN** schiebt den Rest des Takes samt Stop und Wiederholungsblock nach hinten; **ÜBERLAGERN** mischt ohne Verschieben und ohne Dubletten
- die Take-Zwischenablage gilt über Takes hinweg; Transport-Start und -Stop werden nie mitkopiert
- Zoom für die Take-Zeitleiste (**-**, **+**, **EINPASSEN**), bei Vergrößerung waagerecht scrollbar

### 0.11 – Klaus würfelt mit Bedingungen

- Oberfläche aus der 4.200 Zeilen langen `src/app.rs` in 14 Module unter `src/app/` aufgeteilt, eins pro Panel bzw. Aufgabe; Code und Verhalten unverändert
- bedingte A:B-Trigger pro Step (B von 2 bis 8): Der Step spielt nur im A-ten von je B Durchläufen seiner Kette; wirkt gleich in Live-Wiedergabe und MIDI-Export
- Inspector mit **IMMER** / **A:B** und Reglern für A und B; die Matrix zeigt das Kürzel des Steps
- Projektformat 9; ältere Projekte laden ohne Bedingungen
- korrigiert: Die Live-Engine zählte Durchläufe für Probability über die volle Kettenlänge, der Export über die spielbaren Steps. Bei Ketten mit Skips würfelte Probability live dadurch anders als im Export. Beide zählen jetzt die spielbaren Steps
- Piano-Roll: Stepnummern-Zeile für Einzel- und Bereichsauswahl (Umschalttaste oder Touch-Knopf **BEREICH**)
- Kopieren, Ausschneiden, Einfügen und Leeren ganzer Steps samt Noten, Probability, Ratchets und Bedingungen; per Knopf oder Strg+C/X/V und Entf
- Transponieren der Auswahl um −12, −1, +1 und +12 Halbtöne in Melodiereihen; nichts wird aus dem MIDI-Bereich geschoben
- Piano-Roll startet 80 px höher, damit trotz neuer Werkzeugzeile mindestens vier Notenzeilen sichtbar bleiben
- Arp-Presets: sechs Werks-Presets und eigene Presets für Modus, Oktaven, Rate, Gate und Ratchets; Ein/Aus und Latch bleiben beim Laden unberührt
- eigene Presets gelten projektübergreifend und liegen in `presets.klaus58.json` neben dem Autosave
- Geräteprofile für Drumcomputer: eine benannte Notenbelegung pro Drum-Kette bestimmt Zeilen und Namen im Drum-Piano-Roll
- Werks-Profil ROLAND TR-8 nach der MIDI-Implementierungstabelle 1.10; Open Hi-Hat, Toms, Crash und Ride sind damit im Drum-Piano-Roll erreichbar
- weitere Werks-Profile: GENERAL MIDI (35–81), GENERAL MIDI · DRUMKIT (35–59), ROLAND TR-8S, ROLAND TR-06, KORG VOLCA BEATS und BEHRINGER RD-8, jeweils nach Spezifikation bzw. Herstellerunterlagen
- Belegungen lassen sich im Inspector bearbeiten und als eigene Profile in der Preset-Bibliothek sichern; die Kette speichert eine Kopie im Projekt
- Noten einer Drumreihe, die nicht im Profil stehen, erscheinen als zusätzliche Zeile `MIDI n`
- korrigiert: Notenzeilen im Piano-Roll waren durch zu klein angeforderte Touch-Felder rund 70 px statt 50 px hoch; jetzt passen auf derselben Fläche etwa 40 % mehr Zeilen

### 0.10 – Klaus bekommt ein eigenes Uhrwerk

- eigener Sequencer-Thread (`src/sequencer.rs`): plant Steps, Ratchets, Gates, Arpeggiator, MIDI-Clock und Panic 25 ms im Voraus mit exakten Zeitpunkten, unabhängig von der Bildwiederholung
- Transportlogik aus `app.rs` in das Modul `src/transport.rs` verlagert: Transportzeit, MIDI-Clock-Modi, Szenenquantisierung, Performance Capture sowie Take-, Song- und Timeline-Wiedergabe; ohne Fenster- und MIDI-Port-Abhängigkeit
- Live-Arpeggiator als eigenes Modul (`src/arpeggiator.rs`); Arp-Noten und Arp-Ratchets werden wie Steps vorausgeplant
- Engine-Trigger und Transportausgaben tragen ihren genauen Zeitpunkt innerhalb des Planungsfensters
- der Transport verarbeitet jeden Clock-Puls einzeln; Szenen-, Clip- und Take-Ereignisse liegen exakt auf ihrem Puls
- Master-Clock-Pulse werden einzeln und gleichmäßig verteilt statt gebündelt pro Frame gesendet
- Clipwechsel im Song senden ihr Panic genau auf der Taktgrenze
- Follower-Modus: Clock, Start, Continue und Stop gehen vom MIDI-Eingang direkt an den Sequencer-Thread; das Tempo wird aus den tatsächlichen Empfangszeitpunkten geschätzt
- MIDI-Worker schläft mit hochauflösenden Timern statt mit dem 15,6-ms-System-Timer, sobald Nachrichten anstehen
- nach einer Blockade, etwa durch einen Dateidialog, läuft die Zeit nahtlos weiter; verspätete Noten werden verworfen statt nachgeholt, verspätete Clock-Pulse sofort nachgereicht
- Patternwechsel im Inspector und Latch löschen beenden klingende Noten, ohne bereits geplante Steps zu verwerfen
- 33 neue Tests für Transport, Timing, Arpeggiator und Follower-Modus, unter anderem Noten und Clock-Pulse auf die Mikrosekunde genau bei unregelmäßigem Thread-Takt
- Projektformat unverändert (8)

## 0.9.6 – Klaus räumt die Fahrpläne auf

- Versionsfahrplan von v0.10 bis 1.0 und darüber hinaus in die Roadmap aufgenommen
- Roadmap-Tabelle auf den Stand v0.9.6 gebracht; bedingte Trigger, Timing-Thread und Plug-in-Voraussetzungen neu eingeordnet
- README-Hinweis korrigiert: bedingte Trigger sind noch nicht im Datenmodell enthalten, sondern für v0.11 geplant
- bekannte Grenze dokumentiert: Transport, Noten und MIDI-Clock laufen noch im Takt der Oberfläche; ein eigener Timing-Thread folgt in v0.10
- fehlenden Changelog-Eintrag für v0.9.4 ergänzt
- Modulübersicht um `src/midi_export.rs` erweitert
- Downloadhinweis an die Namen der CI-Build-Artefakte angepasst
- keine Änderungen am Programmverhalten oder am Projektformat

## 0.9.5 – Klaus prüft die Weichen

- Take-Ereignisse werden im Song und MIDI-Export an ihren tatsächlichen Pulspositionen ausgeführt
- Wiederholungsblöcke werden für Playback und Export über dasselbe Datenmodell expandiert
- Forward, Reverse, Ping-Pong und deterministisches Random werden im MIDI-Export berücksichtigt
- Swing wird als abwechselnde MIDI-Tick-Dauer gerendert, ohne die Länge eines Step-Paars zu verändern
- lokale und globale Live-Skips verändern den exportierten Ablauf zeitgenau
- Probability verwendet dieselben stabilen Reihen-, Step- und Zyklusparameter wie die Live-Engine
- Note-Offs werden an Clipgrenzen begrenzt; kein Export darf Noten in den nächsten Clip hängen lassen
- interner SMF-Validator prüft Header, Type 1, 480 PPQ, Spurzahl, Chunklängen und Trackenden vor dem Speichern
- deterministische Exporte und Take-Loop-Semantik werden automatisiert getestet

## 0.9.4 – Klaus ordnet die Szenen

- großer Piano-Roll-Arbeitsbereich: **GROSS ÖFFNEN** löst den Editor aus der geteilten Hauptansicht, frei skalierbar und innerhalb der App maximierbar
- direkter Wechsel zwischen allen acht Reihen im großen Arbeitsbereich; **FENSTER** stellt die vorherige Größe wieder her
- Szenen lassen sich in der Szenenleiste duplizieren und löschen
- Löschschutz für die letzte Szene sowie für Szenen, die von Performance-Takes, Composer-Clips oder der Szenen-Timeline verwendet werden
- persistente Szenen-Timeline mit Abschnitten von 1 bis 256 Takten, Verschieben, Duplizieren und Löschen
- **TIMELINE ABSPIELEN** wechselt Szenen automatisch an exakten Taktgrenzen
- Projektformat 8 speichert den Szenenfahrplan; ältere Projekte werden beim Laden ergänzt

## 0.9.3 – Klaus schafft Platz für mehr Töne

- der untere Piano-Roll-/Stepsequencer-Bereich lässt sich nun tatsächlich in der Höhe verändern
- bei ausreichender Fensterhöhe sind standardmäßig mindestens vier statt nur zwei Notenreihen sichtbar
- zusätzlicher Platz wird automatisch für weitere sichtbare Reihen genutzt
- die Chain Matrix behält beim Vergrößern des Piano-Rolls einen eigenen Mindestbereich
- Regressionstest für gespeicherte Panelhöhen und den wachsenden sichtbaren Reihenbereich

## 0.9.2 – Klaus hält alle Reihen in Reichweite

- die mittlere Chain Matrix ist bei niedrigen Fensterhöhen vertikal scrollbar
- Piano-Roll, Inspector und Matrix-Kopf bleiben beim Scrollen fest stehen
- Mausrad, sichtbarer Scrollbalken und Touch-Drag werden unterstützt
- Regressionstest für den Überlauf bei 1440 × 720 Pixeln

## 0.9.1 – Klaus bleibt auch im Dunkeln aufgeräumt

- einheitliches dunkles egui-Theme unabhängig vom Windows-Hell-/Dunkelmodus
- inhaltsabhängige Höhen und Zeilenumbrüche für Projekt-, MIDI- und Szenenleisten
- keine abgeschnittenen oder überlappenden Bedienelemente bei kleinen Fenstern und hoher DPI-Skalierung
- Regressionstests für Theme-Wechsel, 100–200 % Skalierung und mehrere Fensterbreiten
- Rust-Warnungen für aktuelle Toolchains bereinigt
- GitHub-Artefakt-Upload auf Node.js 24 aktualisiert

## 0.9.0 – Klaus baut den Fahrplan

- eigenständiger, vollbildfähiger Composer mit Bibliothek, Fahrplan und Clip-Inspector
- Performance-Takes und Szenen als gleichberechtigte Songclips
- nicht destruktive Clip-Länge, Wiederholungen, Duplizieren, Löschen und Umsortieren
- Legato-Übergänge als Standard sowie optionaler Neustart der Kettenphasen
- gemeinsame Cliptransposition von −24 bis +24 Halbtönen; Drumreihen bleiben unverändert
- Songwiedergabe verarbeitet Szenen-, Pattern- und Live-Skip-Ereignisse aus Takes
- Standard-MIDI-File-Type-1-Export mit 480 PPQ
- Tempo-/Taktspur und eine MIDI-Spur pro Kette
- MIDI-Export berücksichtigt Kanäle, Bank Select, Program Change, Probability und Ratchets
- Projektformat 7 speichert das vollständige Song-Arrangement

## 0.8.0 – Klaus schneidet die Zeit in handliche Scheiben

- mehrere benannte Performance-Takes pro Projekt
- neue Takes können leer angelegt oder vollständig dupliziert werden
- Take-Auswahl, Umbenennung und Löschen direkt im Performance-Fenster
- grafische 24-PPQN-Timeline mit Takt- und Beat-Raster
- Ereignismarker lassen sich per Maus oder Touch unmittelbar verschieben
- optionale Wiederholungsblöcke mit Start, Ende und 2–16 Durchläufen
- Wiederholungsblöcke werden im Take gespeichert und beim Playback ausgeführt
- bestehende v0.7-Timelines werden beim Laden automatisch zu `TAKE 01`
- Projektformat 6 bewahrt Takes, Namen, Ereignisse und Wiederholungsblöcke
- Performance-Bedienung bleibt während Aufnahme und Wiedergabe gegen strukturelle Änderungen geschützt

## 0.7.0 – Klaus erinnert sich an die Aufführung

- Performance Capture für Szenenwechsel, Patternwechsel sowie lokale und globale Live-Skips
- gemeinsame 24-PPQN-Timeline mit Takt-, Beat-, Tick- und Pulsanzeige
- Aufnahmebereitschaft schaltet automatisch in den Performance-Modus
- Transportstart und Take-Ende werden als eigene Ereignisse gespeichert
- reproduzierbares Take-Playback mit stabilen Szenen-, Ketten- und Pattern-IDs
- Live-Skip-Zustände werden beim Playback exakt wiederhergestellt
- scrollbare Ereignisliste mit einzeln löschbaren Einträgen
- Take-Fortschrittsanzeige und klare Zustände für Aufnahme und Wiedergabe
- Performance-Timeline wird vollständig in der Projektdatei gespeichert
- touchfreundliches, frei skalierbares Performance-Fenster
- Pause/Fortsetzung innerhalb eines Takes und grafische Ereignisbearbeitung bleiben für den erweiterten Songmodus vorgesehen

## 0.6.2 – Klaus respektiert unabhängige Reihen

- neue Projekte starten mit acht getrennten 16-Step-Ketten statt vorab verknüpfter Reihen 1+2 und 7+8
- **MIT NÄCHSTER REIHE VERKETTEN** direkt im Ketten-Inspector
- **KETTE TRENNEN** zerlegt die gewählte Kette wieder in unabhängige 16-Step-Reihen
- Verkettung bleibt strikt auf benachbarte Reihen desselben Typs begrenzt
- bestehende Projektdateien behalten ihre vorhandenen Verkettungen
- nicht betroffene Patterns und Szenenzuordnungen bleiben bei Strukturänderungen erhalten
- betroffene Ketten erhalten aus ihrem aktuellen musikalischen Zustand ein frisches `PATTERN 01`
- Transport und hängende MIDI-Noten werden vor Strukturänderungen sicher gestoppt

## 0.6.1 – Klaus verteilt Klangadressen

- Sound-Ziel pro Kette mit Bank Select MSB (`CC 0`), Bank Select LSB (`CC 32`) und Program Change
- MSB und LSB einzeln aktivierbar für unterschiedliche Herstellerkonventionen
- lesbare Programmnummern 1–128 mit korrekter MIDI-Übersetzung auf 0–127
- manueller Taster **SOUND JETZT SENDEN** im Ketten-Inspector
- optionales automatisches Senden aller aktivierten Sound-Ziele nach dem Verbinden des MIDI-Ausgangs
- Sound-Ziele werden in Projektdateien gespeichert; ältere Projekte erhalten sichere, deaktivierte Standardwerte
- Projektformat 5 mit automatischer Migration

## 0.6.0 – Klaus würfelt kontrolliert

- kreativer, Berlin-School-inspirierter Generator für die jeweils gewählte Reihe
- elf Tonleitern, frei wählbares Tonzentrum und begrenzbarer MIDI-Tonumfang
- acht musikalische Rollen von Bass-Puls und Ostinato bis Drum-Puls und Percussion-Satellit
- reproduzierbare Seeds: dieselben Einstellungen erzeugen dasselbe Motiv
- getrennte Regler für Motivlänge, effektive Länge, Dichte, Ordnung, Bewegung, Hitze, Drift und Mutation
- Vorschau mit explizitem Übernehmen oder Verwerfen statt ungefragter Projektmutation
- Varianten und anteilige Mutation bestehender Reihen
- Sperren für Noten, Rhythmus und Ausdruck
- rollenabhängige Polyphonie, Ratchets, Probability, Velocity und Gates
- Generatorplan für alle acht Reihen im Projektformat 4; szenenweite Erzeugung damit vorbereitet
- Piano-Roll passt seinen Tonumfang an Generatorprofil und vorhandene Noten an
- automatische Migration älterer Projektdateien

## 0.5.1 – Klaus räumt den Inspector auf

- Statusspruch im Inspector aus dem überlagernden Bottom-up-Layout gelöst
- „Klaus hat die Clock“ erscheint nun als normaler, mitscrollender Abschluss
- anfängliche Piano-Roll-Höhe für kompakte Fenster auf 220 Pixel reduziert
- mehr Platz für Matrix, achte Drumreihe und Arpeggiator-Inspector

## 0.5.0 – Klaus synchronisiert die Umlaufbahnen

- Szenen speichern die aktive Patternauswahl aller Ketten gemeinsam
- Szenen anlegen, umbenennen, aktualisieren und live vormerken
- quantisierte Szenenwechsel: sofort, nächster Step, Beat oder Takt
- gemeinsame 24-PPQN-Transportzeit für unabhängige Ketten
- MIDI-Clock als Internal, Master und Follower
- MIDI Start, Continue und Stop als echte einbyteige Realtime-Nachrichten
- geglättete Tempoerkennung und Clock-Timeout-Anzeige im Follower-Modus
- Öffnen, Speichern und Speichern unter mit nativen Dateidialogen
- Undo/Redo mit bis zu 64 vollständigen Projekt-Snapshots
- Performance-Timeline im Datenmodell vorbereitet
- Projektformat 3 mit automatischer Migration älterer Projekte
- GitHub Actions für Formatierung, Tests, Clippy und Windows-Release-Builds

## 0.4.0 – Klaus arpeggiert

- Live-Arpeggiator mit Aufwärts, Abwärts, Auf/Ab, Zufall und Spielreihenfolge
- Latch mit explizitem Leeren
- ein bis vier Oktaven mit MIDI-Grenzprüfung
- eigene Arp-Rate, Gate und ein bis acht Arp-Ratchets
- direkte MIDI-Ausgabe über den bestehenden Scheduler
- Rendern des laufenden Arpeggios in ein neues Kettenpattern
- mehrere Pattern pro Kette, aktive Pattern-IDs und Patternwechsel im Inspector
- aktive Bearbeitungen werden vor Wechsel und Autosave ins Pattern zurückgeschrieben
- Projektformat 2 mit automatischer Migration älterer Projekte
- scrollbarer Inspector für Touch- und Kleinbildschirme

## 0.3.0 – MIDI wird konkret

- MIDI-Ein- und -Ausgänge erkennen, aktualisieren, verbinden und trennen
- eigener Ausgangs-Scheduler für Note-On, Note-Off, Gate und Ratchets
- Live-Instrument, MIDI-Thru, Akkord-Capture, Step-Record und quantisierte Aufnahme
- echte Ketten-Playheads statt parallel laufender verketteter Reihen
- vier Laufrichtungen, individuelle Teilungen und Swing pro Kette
- MIDI-Kanal, Richtung, Teilung und Swing im Inspector editierbar
- temporäre Live-Skips beeinflussen die tatsächliche Kettenlänge
- atomisches Autosave mit Wiederherstellung und Migration unvollständiger Altprojekte
- PANIC sendet CC 123 und CC 120 auf allen MIDI-Kanälen

## 0.1.0 – Erster ausführbarer Prototyp

- 8 × 16 Step-Matrix
- polyphone Melodie- und Drum-Pianorolls
- Probability, Ratchets, Active, Rest und Skip
- Edit- und Performance-Modus
- lokaler und globaler temporärer Live-Skip
- kanonischer Klaus-Charakter und Splashscreen
