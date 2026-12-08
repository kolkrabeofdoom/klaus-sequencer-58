# Release-Notizen

Für jedes Release liegt hier eine Datei `vX.Y.Z.md`. Der CI-Job „Publish GitHub release“ nimmt sie, sobald der Tag `vX.Y.Z` existiert:

- Die erste Überschrift `## …` wird zum Titelzusatz: „K.L.A.U.S. Sequencer 58 vX.Y.Z – …“.
- `__SHA__` wird durch die SHA-256 der portablen EXE ersetzt, `__SHA_SETUP__` durch die des Installers, `__SHA_CLAP__` durch die des CLAP-Plug-ins (ab v2.0).
- Der Tag muss zur Version in `Cargo.toml` passen, sonst bricht der Job ab.

Ablauf für ein Release: Version in `Cargo.toml` erhöhen, CHANGELOG-Abschnitt benennen, Notiz hier anlegen, mergen, Tag setzen. Den Rest erledigt die CI: EXE, Plug-in und Installer bauen, Plug-in prüfen, Build-Attestation, Prüfsummen, Release.
