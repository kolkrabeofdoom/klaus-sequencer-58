# Konzept: K.L.A.U.S. als Plug-in

Stand: 8. Dezember 2026 · Status: **Entwurf zur Diskussion**, noch kein Code

## Worum es geht

Bisher läuft K.L.A.U.S. als eigenständiges Programm. Er bringt seine eigene Uhr mit, öffnet MIDI-Ports und schickt Noten an Hardware oder an eine DAW, die über einen virtuellen MIDI-Port zuhört. Das bleibt so.

Neu dazu kommt K.L.A.U.S. **als Plug-in in einer DAW**: eine Spur in Bitwig, Reaper oder Studio One, auf der Klaus sitzt und Noten erzeugt. Die DAW gibt den Takt vor, speichert den Zustand im DAW-Projekt und leitet die Noten an ihre Instrumente weiter. Klaus muss dafür also keine Uhr mehr stellen, sondern im Takt mitspielen, den ihm jemand anders vorgibt.

Das Plug-in erzeugt **nur Noten und Controller**, kein Audio. In der CLAP-Sprache ist es ein *Note Effect*: Es nimmt Noten entgegen (für den Arpeggiator) und gibt Noten aus.

### Was ausdrücklich nicht dazugehört

- kein eingebauter Klangerzeuger
- kein Hosten fremder Plug-ins in K.L.A.U.S.
- vorerst kein macOS und kein Linux (siehe Ausblick)
- keine zweite Oberfläche: Das Plug-in zeigt dieselbe egui-Oberfläche wie die Standalone-App, nur ohne die Teile, die im Plug-in keinen Sinn ergeben

## Formate und DAWs

| Format | DAWs (Windows) | Rolle für K.L.A.U.S. |
|---|---|---|
| **CLAP** | Bitwig, Reaper, FL Studio, Studio One, Zrythm | **das Format von Klaus**: offener Standard ohne Besitzer, MIT-Lizenz, saubere Noten-Ports und Transportinfo |
| VST3 | zusätzlich Ableton Live, Cubase und die meisten anderen | **nicht geplant** (Entscheidung nach v2.0, siehe unten); notfalls über den clap-wrapper |
| AU, AAX, LV2 | Logic, Pro Tools, Linux-Hosts | nicht geplant |

Die großen Lücken bei CLAP sind Ableton Live und Cubase. Seit VST 3.8 (Oktober 2025) steht das VST3-SDK zwar unter der MIT-Lizenz, lizenzrechtlich wäre es also kein Problem mehr. Trotzdem bleibt Klaus bei CLAP: Es ist ein offener Standard, den keine einzelne Firma verwaltet, es deckt alle DAWs ab, mit denen wir arbeiten, und ein einziges Format hält Tests, Installer und Fehlersuche schlank (KISS). Wer Ableton oder Cubase nutzt, schickt MIDI aus der Standalone-App über einen virtuellen Port in die DAW. Sollte das einmal nicht reichen, verpackt der [clap-wrapper](https://github.com/free-audio/clap-wrapper) der CLAP-Leute das fertige CLAP-Plug-in als VST3, ohne eigenen VST3-Code.

## Framework: womit bauen?

| Kandidat | Was es ist | Für uns |
|---|---|---|
| **nice-plug** (Fork von NIH-plug, RustAudio, ISC-Lizenz) | höheres Framework: CLAP und VST3 aus einem Code, Noten- und CC-Ein-/Ausgabe, egui-Adapter, Standalone-Modus | **Favorit**: deckt CLAP und VST3 ab und spricht egui |
| **clack** (clack-plugin 0.2) | sichere, schlanke Rust-Hülle um die CLAP-C-API | Plan B für CLAP, falls nice-plug zu viel vorgibt; VST3 bräuchte dann zusätzlich den clap-wrapper |
| **truce** | Framework für CLAP, VST3, LV2, AU, AAX mit eigenem Cargo-Werkzeug | interessant für spätere Formate; mehr Vorgaben, weniger Erfahrung damit |
| clap-sys direkt | rohe C-Bindings | zu viel Handarbeit |

Das ursprüngliche NIH-plug wird nicht mehr gepflegt. Die Community führt es als nice-plug weiter, das ist inzwischen die empfohlene Wahl für Rust-Plug-ins.

**Zwei Haken bei nice-plug, die vorher geklärt sein müssen:**

1. **egui-Version:** nice-plug-egui 0.6 nutzt egui **0.37**, K.L.A.U.S. läuft auf egui/eframe **0.32**. Plug-in und Standalone sollen dieselbe Oberfläche teilen, also muss die ganze App vorher auf egui 0.37 umziehen. Das sind fünf Versionssprünge mit API-Änderungen, ein eigener Arbeitsschritt mit eigenem PR.
2. **VST3-Bindings:** Die VST3-Bindings von nice-plug stehen unter GPLv3. Das ist mit der AGPL vereinbar, beide Lizenzen erlauben ausdrücklich die Kombination. Es muss nur in der Lizenzdoku stehen. *Erledigt:* Klaus baut nice-plug ohne das Feature `vst3`, die Bindings sind gar nicht eingebunden.

## Architektur

### Heute

Alles steckt in einem Crate. Die gute Nachricht: Der Kern ist schon sauber getrennt. `model`, `engine`, `transport`, `arpeggiator`, `generator`, `scene_generator`, `midi_export` und `midi_import` kennen weder egui noch MIDI-Ports noch die Uhrzeit. Sie rechnen in Pulsen (24 pro Viertel) und Sekunden-Offsets. Nur `sequencer.rs` (Zeitplanung mit `Instant`), `midi.rs` (midir) und `app/` (eframe) hängen an der Standalone-Welt.

### Morgen: ein Workspace mit vier Crates

```
klaus-core     Modell, Engine, Transport, Arpeggiator, Generatoren,
               MIDI-Datei-Import/-Export, Presets – ohne GUI, ohne Ports
klaus-ui       die egui-Oberfläche, gegen ein schmales
               „Host“-Interface statt direkt gegen MIDI-Ports
klaus-app      Standalone: eframe-Fenster, midir, eigener Sequencer-Thread,
               Installer – also das heutige Programm
klaus-plugin   cdylib für CLAP, nice-plug, nice-plug-egui
```

`klaus-ui` spricht über ein kleines Interface mit seiner Umgebung: Ports auflisten, Transport starten oder stoppen, Panic senden, Datei-Dialoge. Die Standalone-App erfüllt es mit midir und dem eigenen Takt. Im Plug-in sind Ports und eigener Transport ausgeblendet, denn der Host spielt.

**Stand v1.2:** umgesetzt. `klaus-app` ist dabei einfach das Wurzel-Crate `klaus-sequencer-58` geblieben, damit Installer und CI-Artefakte ihre Namen behalten. Die Schnittstelle `klaus_ui::host::Host` hat zehn Methoden: Ports abfragen, verbinden, trennen, Ereignisse abholen, kurze Nachrichten senden, harte und weiche Panic sowie `begin_frame`/`end_frame`/`shutdown`, mit denen die Oberfläche Projekt, Transport und Arpeggiator pro Bild vom Klangerzeuger ausleiht. Transport und Datei-Dialoge bleiben in der Oberfläche; was das Plug-in davon ausblendet, entscheidet v2.0.

### Timing im Plug-in

Die Standalone-App plant 25 ms im Voraus nach der Wanduhr. Im Plug-in gibt es keine Wanduhr, sondern **Audio-Blöcke**. Der Host ruft `process` für jeden Block auf (zum Beispiel 256 Samples) und liefert dazu Tempo, Taktart, die Position in Vierteln und ob gerade gespielt wird.

Pro Block läuft dann Folgendes ab:

1. Aus der Host-Position in Vierteln wird die Pulsposition: Viertel × 24.
2. Für jede Pulsgrenze innerhalb des Blocks läuft der bestehende `Transport::step_one_pulse`. Der Sekunden-Offset, den die Engine schon heute pro Trigger kennt, wird zu einem **Sample-Offset** im Block: Offset × Samplerate. Die Noten landen damit sample-genau.
3. Note-Offs, Ratchets und Gates, die über das Blockende hinausreichen, warten in einer vorab reservierten Warteschlange auf ihren Block.
4. **Sprünge** erkennt das Plug-in an einer Positionsabweichung von mehr als einem Puls. Das sind Loops, Spulen und Klicks ins Lineal. Dann kommt All Notes Off, und Klaus springt mit dem vorhandenen `start_song_playback_at(pulse)` an die neue Stelle, inklusive Clip, Take-Ereignissen und Automationsstartwerten.
5. **Tempo** kommt vom Host. Die BPM-Anzeige in K.L.A.U.S. zeigt im Plug-in nur an, statt einzustellen.
6. **Host stoppt:** Ohne „Frei laufen“ gehen alle hängenden Noten aus, und Klaus wartet. Mit **„Frei laufen“** (kommt gleich in v2.0) spielt er mit eigenem Takt weiter: Das Plug-in zählt dann selbst Samples statt der Host-Position, im zuletzt gemeldeten Host-Tempo oder im Projekttempo. Startet die DAW wieder, übernimmt sie, und Klaus springt auf ihre Position. Praktisch für Jams und zum Ausprobieren von Szenen, ohne den DAW-Transport anzufassen.

Der Arpeggiator bekommt seine gehaltenen Noten künftig aus den **Noten-Eingängen des Plug-ins**, also von der DAW-Spur: Keyboard, Clip oder ein anderes Plug-in. Heute kommen sie vom MIDI-Eingang.

### Echtzeit-Regeln

Im Audio-Thread darf nichts blockieren und möglichst nichts Speicher anfordern. Daraus folgt:

- **Projektdaten:** Der Audio-Thread besitzt den Sequencer-Kern. Die Oberfläche schickt Änderungen nicht per Mutex, sondern als **fertiges Projekt über eine lock-freie Warteschlange**. Alte Projekte gehen zum Aufräumen zurück an den UI-Thread. Ein Projekt zu klonen kostet wenige Mikrosekunden und passiert nur bei Änderungen.
  *Stand Etappe 3:* umgesetzt in `bridge.rs`. Die Oberfläche vergleicht nach jedem Bild ihre Kopie mit dem zuletzt gesendeten Stand; nur bei einer Änderung geht eine Kopie hinüber (ein Platz, `try_lock` im Audio-Thread), und der DAW-Zustand bekommt das neue JSON. Eine Szene spielt mit dem neuen Projekt einfach weiter, ein Song setzt sich still auf die aktuelle Position neu. Alte Projekte kommen über eine `ArrayQueue` zurück und werden im Fensterthread freigegeben.
- **Rückmeldungen:** Laufposition, aktive Szene und Statusmeldungen gehen auf demselben Weg zurück an die Oberfläche.
- **Speicher:** Die Engine legt heute pro Aufruf kleine `Vec`s an. Für das Plug-in werden sie vorab reserviert und wiederverwendet. Die Debug-Builds von nice-plug schlagen Alarm, wenn im Audio-Thread doch Speicher angefordert wird.
  *Stand v2.0, Etappe 1:* umgesetzt für Wiedergabe, Loop, Sprung und Stopp der Szene. Statt nice-plugs Alarm zählt ein eigener Test mit einem zählenden Allokator jede Anforderung im `Player` nach dem Aufwärmen; er muss bei null bleiben. Szenenwechsel, Songs und Takes kommen mit Etappe 2 dazu, dort formatiert der Transport noch Statuszeilen.
  *Stand Etappe 2:* Songs aus Szenen-Clips laufen ohne Speicheranforderung, auch über Szenenwechsel und Sprünge (Statuszeilen schreiben in ihren vorhandenen Puffer, Patterns werden an Ort und Stelle kopiert). Offen sind Song-Clips aus aufgenommenen Takes: Deren Aktionen werden pro Puls noch als Liste aufgebaut.

### MIDI-Ausgabe und Kanäle

In der Standalone-App hat jede Kette einen eigenen Port und Kanal. Im Plug-in gibt es zunächst **einen Noten-Ausgang**, und jede Kette behält ihren **MIDI-Kanal**. In der DAW verteilt man die Kanäle dann auf Instrumente:

- **Bitwig:** Note Receiver auf der Instrumentenspur, Quelle K.L.A.U.S., Kanal filtern
- **Reaper:** MIDI-Send von der K.L.A.U.S.-Spur, pro Instrument ein Kanal
- **Zrythm:** K.L.A.U.S. sitzt im MIDI-FX-Platz einer Instrumentenspur und spielt dort das Instrument. Wie sich Plug-in-Noten auf mehrere Instrumentenspuren verteilen lassen, prüft der Prototyp zuerst, weil Zrythm unsere Test-DAW ist
- **Studio One und FL Studio:** im Prototyp prüfen, wie gut die Weiterleitung von Plug-in-Noten klappt; das ist der unsicherste Punkt

Mehrere Noten-Ausgänge, einer pro Kette, erlaubt CLAP grundsätzlich. Wie gut die einzelnen DAWs damit umgehen, ist sehr unterschiedlich. Deshalb ist das eine spätere Ausbaustufe.

### Zustand und Projekte

- **Im DAW-Projekt:** Das Plug-in speichert sein komplettes Projekt-JSON im Zustand, den der Host mit dem DAW-Projekt sichert. Wer das DAW-Projekt öffnet, hat Klaus genau so wieder.
- **Dateien:** `.klaus58`-Projekte lassen sich ins Plug-in laden und aus ihm speichern. Die Projekte der Standalone-App wandern also in die DAW und zurück.
- **Presets:** Arp-Presets und Geräteprofile liest das Plug-in aus derselben `presets.klaus58.json` wie die App.
- **Kein Autosave:** Im Plug-in ist die DAW für das Speichern zuständig.

### Automation durch den Host

Für den Anfang ein kleines Set von **Host-Parametern**, die die DAW automatisieren kann:

- Szene wählen (wie der Szenenwechsel per Tipp, im Quantisierungsraster)
- Mute je Reihe
- Generator-Energie

Weitere Parameter kommen dazu, wenn sie im Alltag fehlen. CLAP und VST3 verlangen eine feste Parameterliste. Deshalb kommen nur Dinge in Frage, die es in jedem Projekt gibt, also keine Parameter „pro Clip“.

### Oberfläche im Plug-in

Es bleibt dieselbe egui-Oberfläche in einem Plug-in-Fenster (baseview), mit diesen Unterschieden:

- Die MIDI-Leiste (Ports, Clock-Modus) entfällt.
- Transport-Tasten zeigen „Host steuert“, und PLAY/STOP gehen an die DAW-Transportsteuerung, soweit der Host das erlaubt.
- Projektbrowser, UI-Größe und das kompakte Layout aus v1.1 bleiben, denn Plug-in-Fenster sind oft klein. Die DAW bekommt eine verstellbare Fenstergröße mitgeteilt.

## Installation

Der bestehende Installer bekommt ein Häkchen **„CLAP-Plug-in installieren“**. Der CLAP-Standard sieht unter Windows zwei Orte vor: `%COMMONPROGRAMFILES%\CLAP` (braucht Adminrechte) und `%LOCALAPPDATA%\Programs\Common\CLAP` (pro Benutzer). Unser Installer läuft ohne Adminrechte, nimmt also den zweiten. Den finden Bitwig, Reaper und Studio One.

Zwei Stolpersteine sind bekannt: FL Studio und Zrythm 1.x unter Windows durchsuchen laut Forum bzw. Scan-Protokoll nur den systemweiten Ordner `C:\Program Files\Common Files\CLAP`. Weil Zrythm unsere Test-DAW ist, bekommt der Installer deshalb für das Plug-in eine zweite Möglichkeit: **„Plug-in für alle Benutzer installieren“**. Nur dafür fragt Windows nach Adminrechten, das Programm selbst bleibt eine Installation pro Benutzer. Ob sich in Zrythm zusätzliche Suchpfade eintragen lassen, prüfe ich im Prototyp; dann ginge es auch ohne Admin.

Die Dateien bleiben unsigniert und bekommen wie Installer und EXE eine Prüfsumme und eine Build-Attestation.

## Testen ohne DAW-Zoo

- **clap-validator** (offizielles Prüfwerkzeug der CLAP-Leute) läuft in der CI gegen jede gebaute `.clap`-Datei.
- **Ein kleiner Test-Host** auf Basis von `clack-host` lädt das Plug-in in der CI, spielt einen simulierten Transport ab (Tempo, Position, Sprünge, Stopp) und vergleicht die ausgegebenen Noten mit dem, was der MIDI-Export für denselben Song erzeugt. Stimmen beide überein, stimmt das Timing.
  *Stand v2.0, Etappe 1:* Der Test-Host steht (`crates/klaus-plugin/tests/clap_host.rs`). Er lädt die frisch gebaute Bibliothek mit `clack-host`, spielt eine Session mit wechselnden Blockgrößen, Loop mitten im Block, Sprung, Tempowechsel, Stopp und Neustart und vergleicht jede Note mit dem `Player`. Der Abgleich mit dem MIDI-Export folgt in Etappe 2, wenn Songs im Plug-in laufen.
  *Stand Etappe 2:* `tests/song_export.rs` spielt die drei Beispielsongs aus dem Installer und vergleicht sie Note für Note mit dem MIDI-Export (Anschlag auf einen Tick genau, Loslassen auf zwei, weil der Export Swing auf ganze Ticks rundet). Ein weiterer Host-Test lädt einen gespeicherten Plug-in-Zustand mit einem anderen Projekt, prüft, dass genau dieses spielt, und dass es beim Speichern unverändert wieder herauskommt.
  *Abnahme Prototyp (8. Dezember 2026):* lädt in Reaper fehlerfrei und spielt im Raster, Gegenprobe in Zrythm ebenfalls erfolgreich.
- **Von Hand:** **Zrythm** ist die Haupt-Test-DAW. Zrythm 1.x lädt CLAP über das eingebaute Carla, die 2.0-Alpha kann CLAP direkt, ist aber ausdrücklich noch eine Testversion. Die freie Testversion von Zrythm begrenzt unter anderem die Spurenzahl, für unsere Tests reicht das.
- **Gegenprobe:** Die voll funktionsfähige Testversion von Reaper dient als zweite DAW. Spielt etwas in Zrythm falsch und in Reaper richtig, liegt es eher am Host oder an Carla als an Klaus.

## Fahrplan

| Version | Name | Inhalt | fertig, wenn … |
|---|---|---|---|
| **v1.2** ✅ (kein eigenes Release) | Klaus räumt auf | egui/eframe 0.32 → 0.37; Workspace mit `klaus-core`, `klaus-ui`, `klaus-app`; Host-Interface für die UI | Standalone-App läuft unverändert, alle Tests grün, CI baut den Workspace |
| **v2.0-Prototyp** ✅ | Klaus hört zu | minimales CLAP-Plug-in: Engine im Host-Takt, ein Noten-Ausgang, noch ohne Oberfläche, mit Test-Host und clap-validator in der CI | eine Demo-Szene spielt in Zrythm sample-genau mit, auch über Loop und Sprünge; Gegenprobe in Reaper |
| **v2.0** ✅ | Klaus zieht ins Studio | vollständiges CLAP-Plug-in: Oberfläche, Zustand im DAW-Projekt, Arpeggiator aus Noten-Eingang, Host-Parameter, „Frei laufen“, Installer-Option; erscheint zusammen mit dem Umbau aus v1.2 | ein K.L.A.U.S.-Projekt aus der Standalone-App läuft im Plug-in genauso; DAW-Projekt speichern und laden klappt |
| ~~v2.1~~ | ~~Klaus lernt Steinberg~~ | gestrichen: Klaus bleibt bei CLAP | |
| später | | mehrere Noten-Ausgänge; CLAP unter Linux und macOS; VST3 nur über den clap-wrapper, falls jemand es braucht | |

v1.2 ist ein Umbau ohne sichtbare neue Funktion und erscheint deshalb nicht als eigenes Release, sondern zusammen mit v2.0. Er lohnt sich trotzdem, auch ohne Plug-in: Die neue egui-Version bringt Verbesserungen bei Touch und Text, und der getrennte Kern macht Tests schneller und den Code übersichtlicher.

## Risiken

| Risiko | Wahrscheinlichkeit | Gegenmittel |
|---|---|---|
| egui-Sprung 0.32 → 0.37 bricht viel in der Oberfläche | mittel | eigener Schritt (v1.2), Layout- und Gestentests aus v1.1 als Sicherheitsnetz |
| baseview-Fenster unter Windows (Skalierung, Fokus, Tastatur) | mittel | nice-plug hat gerade mehrere DPI-Korrekturen bekommen; früh im Prototyp mit Oberfläche testen |
| DAWs leiten Plug-in-Noten unterschiedlich gut weiter | hoch bei FL Studio, gering bei Bitwig und Reaper | CLAP zuerst für Bitwig und Reaper; FL und Studio One dokumentiert prüfen |
| Echtzeit-Fehler (Knackser, hängende Noten) | mittel | lock-freie Übergabe, keine Allokation im Audio-Thread, Test-Host mit Sprüngen und Stopps |
| nice-plug ist jung als Community-Projekt | gering bis mittel | clack als Plan B für CLAP; der Kern bleibt framework-unabhängig |
| Ableton- und Cubase-Nutzer bekommen kein Plug-in | sicher | offen kommunizieren; die Standalone-App mit virtuellem MIDI-Port ist ihr Weg; notfalls clap-wrapper |

## Lizenzen

- K.L.A.U.S.: AGPL-3.0-or-later
- CLAP: MIT
- nice-plug und nice-plug-egui: ISC (ohne die VST3-Bindings, die nicht eingebunden sind)
- clack-host (nur für Tests): MIT/Apache-2.0

Alles ist mit der AGPL vereinbar. Die Lizenzübersicht im README bekommt dafür einen Absatz.

Ein Hinweis am Rand: Die Rust-Audio-Community, die nice-plug pflegt, hat Regeln zu KI-Unterstützung. Sie betreffen Beiträge zu ihren eigenen Repositories und ihren Discord, nicht die Nutzung der Crates. Sollten wir dort Fehler melden oder Korrekturen beisteuern, gilt ihre Richtlinie.

## Entschieden

- **Test-DAWs:** Zrythm (freie Version) und Reaper. Beide laden CLAP.
- **Nur CLAP (entschieden nach dem Release 2.0):** Kein eigenes VST3, v2.1 ist gestrichen. CLAP ist der offene Standard ohne Besitzer und deckt unsere DAWs ab. Für Ableton und Cubase bleibt die Standalone-App; als Notausgang gibt es den clap-wrapper.
- **Ein Noten-Ausgang:** Jede Kette behält ihren MIDI-Kanal. Getrennte Ausgänge je Kette kommen später, falls sie fehlen.
- **„Frei laufen“ kommt gleich in v2.0:** Steht die DAW, spielt Klaus auf Wunsch mit eigenem Takt weiter, im zuletzt gemeldeten Host-Tempo oder im Projekttempo. Startet die DAW wieder, übernimmt sie den Takt.
- **v1.2 ist kein eigenes Release:** Der Umbau erscheint zusammen mit v2.0. Bis dahin bleibt v1.1 die aktuelle Version.
