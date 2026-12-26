# Starlatch: Schnellstart

[繁體中文](USER_GUIDE.md) · [English](USER_GUIDE.en.md) · [简体中文](USER_GUIDE.zh-Hans.md) · [日本語](USER_GUIDE.ja.md) · Deutsch

Du brauchst weder die Hardware noch Entwicklerwerkzeuge. Lerne das Programm zuerst mit virtuellen Modulen kennen und entscheide dann, ob du ein echtes Gerät anschließt. Diese Anleitung gilt für die portable Version für Windows x64.

## In drei Schritten starten

**Am einfachsten**: Lade `MasterHub-Setup-x64.exe` von den [Releases](https://github.com/b22779200/starlatch/releases) herunter, schließe die Originalsoftware und doppelklicke darauf. Es wird nur für den aktuellen Benutzer installiert und braucht keine Administratorrechte. Zum Aktualisieren installierst du die neue Version genauso; deine Einstellungen bleiben. Zum Entfernen wählst du in Windows unter „Einstellungen → Apps“ „Starlatch“. Die Einstellungen bleiben in `%LOCALAPPDATA%\masterhub-rs`. Das Programm ist nicht signiert; Windows oder dein Virenschutz fragt vielleicht nach.

Ohne Installation oder zum Ausprobieren mit virtuellen Modulen nimm die portable Version:

1. Lade das Windows-ZIP und `SHA256SUMS.txt` von den [Releases](https://github.com/b22779200/starlatch/releases) dieses Projekts herunter. Führe im Download-Ordner in PowerShell diese Befehle aus und prüfe, ob beide Hashwerte gleich sind. **Entpacke dann das ganze ZIP** in einen eigenen Ordner; starte nichts direkt aus dem ZIP.

   ```powershell
   Get-FileHash .\masterhub-rs-windows-x64.zip -Algorithm SHA256
   Get-Content .\SHA256SUMS.txt
   ```

2. Mit Gerät: Schließe die Originalsoftware und doppelklicke auf „Start MasterHub.cmd“. Ohne Gerät: „Try without a device.cmd“. Das Programm läuft mit normalen Rechten und öffnet das Starlatch-Fenster, sobald es bereit ist (ohne WebView2 den Browser), meist nach wenigen Sekunden, höchstens nach 30. Es ist nicht signiert; Windows fragt beim ersten Mal vielleicht nach. Einstellungen einer Testversion werden beim ersten Start kopiert, die Originale bleiben unverändert.

   Die Demo lässt sich auch aus PowerShell starten:

   ```powershell
   powershell -NoProfile -File .\scripts\start-masterhub.ps1
   ```

3. Klicke im Bild auf eine Taste oder einen Drehknopf und wähle eine Aktion. Steht dort „Automatisch gespeichert“, bist du fertig. Zum Testen wechsle oben zu „Ausprobieren“.

**Sprache:** Das Programm startet in der Sprache von Windows. Neben der Weltkugel oben rechts wählst du eine andere: Deutsch, English, 繁體中文, 简体中文 oder 日本語. Fenster, Tastennamen, Menü im Infobereich und alle Meldungen wechseln gemeinsam. Namen, die du selbst eingegeben hast, bleiben.

**Das Fenster zu schließen ist nicht dasselbe wie zu beenden.** Beim ersten Klick auf das X wirst du gefragt. Mit „Neben der Uhr weiterlaufen“ arbeiten die Tasten weiter; ein Doppelklick auf das Symbol dort öffnet das Fenster wieder. „Ganz beenden“ schaltet die Tasten ab und gibt das Gerät an seinen eigenen Modus zurück. Deine Wahl bleibt und lässt sich unter „Einstellungen → Computer und Engine“ ändern. „Ganz beenden“ steht auch unten im Fenster, auf derselben Karte und im Menü des Symbols.

Beim Start aus PowerShell gibt es das Symbol mit `-Tray`:

```powershell
powershell -NoProfile -File .\scripts\start-masterhub.ps1 -Tray
```

Pro Anmeldung läuft nur ein Starlatch. Ein erneuter Start öffnet die vorhandene Konsole. Für einen anderen Modus wähle zuerst „Ganz beenden“ im Infobereich. Ohne Symbol nimm den angezeigten Befehl `taskkill /PID <PID>` mit der Nummer dieses Laufs. Das ist ein normales Ende: Einstellungen sind gespeichert, gehaltene Tasten werden losgelassen, die Module steuern sich wieder selbst. Hänge kein `/F` an; das erzwingt das Ende und ist nur für den Notfall.

## Das Fenster

- **Bearbeiten / Ausprobieren**: der große Schalter über dem Bild. Beim Bearbeiten öffnet ein Klick nur die Einstellungen. Beim Ausprobieren kannst du drücken, drehen und schieben; das Ergebnis folgt deinen Einstellungen, aber nur auf der Seite. Keine Aktion läuft, nichts wird auf ein Gerät geschrieben. Esc beendet es.
- **Einstellungen**: oben rechts. Sprache, Pause, verbundene Dienste, Teilen und Sichern, Computer und Engine sowie Infos zum Programm.
- **Beim ersten Mal**: Wähle, wofür du es nutzen möchtest (Büro, Programmieren und KI, Spiele, Streaming oder selbst belegen). Das Bild zeigt die Tasten, bevor sich etwas ändert; erst „Diesen Satz verwenden“ übernimmt sie. Wer schon Tasten belegt hat, sieht das nicht.
- **Licht der Basis**: Klicke im Bild auf den Lichtstreifen um die Basis. Er hat die gewählte Farbe.
- **Mit Licht erinnern**: weiter unten auf der Seite für das Licht der Basis. Der Streifen kann langsam atmen, wenn Claude Code auf deine Antwort wartet (violett), wenn Claude Code oder Codex fertig ist (grün) und wenn ein KI-Kontingent fast aufgebraucht ist (orange). Jedes lässt sich einzeln schalten und testen. Anfangs ist alles aus; erst eingeschaltet wird dafür etwas gelesen, und nur auf diesem Computer. Auch das rote Blinken am Ende eines Countdowns lässt sich hier abschalten.
- **Rückgängig**: nach Fehlern, Leeren, Löschen oder Importieren. Nach dem Schließen oder Neuladen der Seite geht es nicht weiter zurück.
- **Alle Tasten neu belegen**: belegt alle 15 Tasten auf einmal: Entwicklung, KI, PC-Monitor, Büro, Spiele, Streaming, Infotafel sowie Alltag, Meetings, Videoschnitt, Coden, Präsentation und Videos. Ein Klick zeigt, was jede Taste tut; wähle dann „Diese Seite ersetzen“ oder „Als neue Seite hinzufügen“. Auf einer neuen Seite blättert Halten der Taste unten rechts vor und unten links zurück.
- **Meine Panels**: Speichere die 15 Tasten dieser Seite unter einem Namen und nutze sie auf jeder Seite, bis zu 30 Stück. Sie bleiben auf diesem Computer und fehlen im exportierten Profil.
- **Diese Seite leeren**: ganz unten in „Alle Tasten neu belegen“. Entfernt Aktionen, Bilder, Namen und Werte der 15 Tasten dieser Seite. Andere Seiten, Drehknöpfe, Walzen, Regler und Licht bleiben. Es wird vorher gefragt und lässt sich rückgängig machen.
- **Seite oder Satz löschen**: unter „Alle Tasten neu belegen → Name, Seiten, Wechsel mit einem Programm“. Seite 1 allein und der letzte Satz lassen sich nicht löschen. Beides lässt sich rückgängig machen.
- **Tastensätze**: Du kannst mehrere haben. Trage unter „Programm folgen“ den Dateinamen eines Programms ein, dann wechselt der Satz von selbst, sobald es geöffnet wird.
- **Tasten tauschen und kopieren**: Ziehe eine Taste auf eine andere, um sie zu tauschen; mit Strg beim Loslassen wird kopiert. Oder wähle eine Taste, dann „Kopieren“ (Strg+C), und füge sie auf einer anderen ein (Strg+V). Aktion, Name, Bild und Aussehen gehen mit.

### Mehr als 15 Tasten: Seiten

Ein Satz hat bis zu 10 Seiten. Füge sie unter „Dieser Tastensatz → Seiten“ hinzu. Jede Seite hat eigene 15 Tasten; Drehknöpfe, Walzen, Regler und Licht sind überall gleich. Zum Blättern am Gerät lege „Vorige Seite“, „Nächste Seite“ oder „Zur ersten Seite“ auf Tasten. Möglich ist auch „Nach einem Tastendruck auf einer anderen Seite zu Seite 1 zurück“ oder eine Taste mit der Seitenzahl.

Symbole und Namen erscheinen von selbst auf dem 15-Tasten-Display, siehe [Symbole auf den Modulen](#symbole-auf-den-modulen). Die Lichtfarben im Bild sind nur ein Hinweis.

### Aufbau: die Basis Schritt für Schritt umbauen

Drücke „Aufbau“ und wähle die Module und wie die Basis liegt. Du siehst jede Anordnung, die passt und Strom bekommt, die beste zuerst: ohne Lücken und mit aufrechter Schrift, danach mit möglichst wenig Umbau.

- **Nachbauen**: Wähle eine Anordnung. Die Seite sagt, welches Modul als Nächstes kommt, auf welches Feld und wohin die violette Ecke zeigt. Am echten Gerät wird es grün und geht von selbst weiter; in der Demo drückst du „Liegt“.
- **Liegt, aber nichts passiert**: Ein Modul kann passen und trotzdem keinen Strom haben. Der Computer sieht es dann gar nicht, deshalb steht dort, was du prüfen kannst: violette Ecke, ein Feld daneben, nicht ganz heruntergedrückt.
- **Von Hand**: Beim Ziehen steht oben, ob es passt, ob es Strom bekommt und wohin es muss.
- **Meine**: Bis zu 20 Anordnungen. Wählst du dazu einen Tastensatz, wird er eingeschaltet, sobald du wirklich so aufbaust; jedes Modul braucht Strom und muss in Platz und Richtung stimmen. Tasteneinstellungen gehören zu den Modulen und gehen nicht verloren. Zwei Module desselben Modells teilen sich ihre Einstellungen.

Kontakte und Stifte sind aus veröffentlichten Maßen und Fotos abgeleitet. Weicht deine Basis ab, gilt die echte.

### Das Bild an deinen Schreibtisch anpassen

Die Konsole erkennt, welche Module angeschlossen sind, wo sie auf der Basis sitzen und wie sie gedreht sind. Umstecken, Verschieben oder Aufstellen der Basis zeigt sie nach wenigen Sekunden. Stimmt etwas nicht oder willst du ein nicht angeschlossenes Modul ansehen, ordne selbst an; das gilt, bis das Modul wirklich bewegt wird. Zurück zum Erkannten geht es mit „Wie in Wirklichkeit anordnen“ unter „Aufbau“ → „Von Hand“. Die Demo hat keine echte Basis, neue Module kommen an einen freien Platz.

- **Ziehen**: Beim Bearbeiten ziehst du ein Modul an einen anderen Platz oder von der Basis herunter. Module daneben ziehst du auf die Basis. Plätze mit passenden Kontakten leuchten: Ein gefüllter Punkt ist frei, ein leerer Kreis ist belegt und lässt sich tauschen.
- **Klicken**: Klicke auf ein Modul neben der Basis und dann auf einen Punkt.
- **Drehen**: „Drehen“ unter „Aufbau“ → „Von Hand“ oder der runde Pfeil unten rechts am Modul. Es dreht nur in passende Richtungen. Passt es dort nicht, rückt es an den nächsten freien Platz und du erfährst es.
- **Tastatur**: Enter auf einem Modul neben der Basis, Platz mit den Pfeiltasten wählen, wieder Enter; Esc bricht ab. Module auf der Basis wählst du unter „Aufbau“ → „Von Hand“: Enter verschiebt, R dreht, Entf nimmt herunter. R geht auch bei der Platzwahl.

**Wo das USB-Kabel steckt**: Die Basis meldet es nicht, deshalb markierst du es einmal. Klicke unter „Aufbau“ den Anschluss im Bild an oder wähle ihn darunter. Er leuchtet und bleibt gemerkt. Bei einem Wechsel den neuen anklicken; ein zweiter Klick auf denselben entfernt die Markierung.

Auf eine Basis passen nicht alle Module. Ist etwas im Weg, erklärt die Seite den Grund und bietet einen Tausch an. Die Basis kann liegen oder stehen; die Module drehen sich mit.

Ein Modul passt nur, wo die Kontakte sich treffen, also nicht überall und nicht in jeder Richtung. Die Lage der Kontakte stammt aus cmh-sdk; weicht deine Basis ab, gilt die echte. Angeboten werden nur Plätze, die ganz auf der Basis liegen. Ragt ein echtes Modul über den Rand, wird es am nächsten Platz gezeichnet und du erfährst es. Die Nummern von Drehknöpfen, Walzen und Reglern gehören zum Modul: Drehen ändert weder Nummern noch Einstellungen.

Auch nicht angeschlossene Module lassen sich auflegen, einstellen und ausprobieren; sie tragen „Nur Vorschau“. Klappt die Erkennung nicht, steht dort „Unbekannt“; das heißt nicht, dass sie fehlen. Die Anordnung bleibt nur in diesem Browser und gehört nicht zum Profil.

## Echte Module anschließen

Speichere deine Arbeit, beende die originale Steuersoftware, schließe das Gerät an und starte:

```powershell
powershell -NoProfile -File .\scripts\start-masterhub.ps1 -Mode native -Tray
```

15-Tasten-Display und Display-Drehknopf melden Tasten erst, wenn diese Engine übernommen hat. Dabei **werden die Displays zuerst schwarz, das ist normal**. Nach Sekunden erscheinen die Symbole. Beim Beenden über den Infobereich gehen die Module zurück in ihren eigenen Modus. Bleiben sie nach einem erzwungenen Ende schwarz, stecke das USB-Kabel der Basis neu ein. Es müssen nicht alle Module da sein; Ein- und Ausstecken wird erkannt. Läuft die Originalsoftware, rührt diese Engine die Module nicht an.

Der echte Modus führt Aktionen wirklich aus. Teste zuerst mit harmlosen Tasten; beim Bearbeiten hilft „Bearbeitungsschutz“ unter „Einstellungen → Computer und Engine“.

An echten Geräten geprüft: Tasten und Bilder des 15-Tasten-Displays, Drehen, Drücken und Lage der drei Drehknöpfe, Doppelwalze, Stellung der fünf Schieberegler, Drehen, Drücken, Bilder und Helligkeit des Display-Drehknopfs sowie erkannte Plätze und Richtungen bei liegender Basis. Noch nicht bestätigt: eine stehende Basis. Andere Firmware kann sich anders verhalten; sieh dies nicht als vollen Ersatz für die Originalsoftware. Beende diese Engine, bevor du zur Originalsoftware zurückkehrst. Im Alltag sind keine Administratorrechte nötig, und das Programm fordert sie nie von selbst an.

## Kopfhörer, Lautsprecher und einzelne Lautstärken

Wähle eine Taste und unter „Ton“ eines davon:

- **Zu Kopfhörer oder Lautsprecher**: Gerät wählen und „Übernehmen“ drücken. Die Taste wechselt immer zu diesem Gerät.
- **Lautsprecher oder Kopfhörer**: Zwei Geräte wählen; jeder Druck wechselt zum anderen. Es wird geprüft, was gerade läuft, ein Wechsel an anderer Stelle stört also nicht. Fehlt ein Gerät, erfährst du es.
- **Lauter, Leiser, Bestimmte Lautstärke ändern**: für Computer, Mikrofon, das Programm im Vordergrund, ein bestimmtes Programm oder Gerät; lauter, leiser, feste Lautstärke oder stumm. Beim Programm nur den Dateinamen eintragen, etwa `Spotify.exe`.

Fehlt ein gerade angeschlossenes Gerät, aktualisiere die Liste. Zwei Geräte mit gleichem Namen lassen sich nicht unterscheiden und sind gesperrt; benenne eines in den Soundeinstellungen von Windows um. Die Demo zeigt erfundene Geräte und ändert den Ton des Computers nie.

### Drehknöpfe und Walzen: je Richtung eine Aktion

Klicke auf einen Drehknopf und wähle, was das Drehen bewirken soll: Lautstärke, Bildschirmhelligkeit oder die Ansicht am Display-Drehknopf. Ein Klick stellt alles ein; bei der Lautstärke ist rechts lauter, links leiser, Drücken stumm. Sollen „Rechtsdrehung“, „Linksdrehung“ und „Drücken“ Verschiedenes tun, öffne „Mehr“; bei Walzen heißt es „Nach oben rollen“ und „Nach unten rollen“. Dasselbe erreichst du, wenn du „Lauter“ oder „Leiser“ auf einen Drehknopf ziehst.

Frühere Einstellungen bleiben: Lautstärke wird jetzt immer nach rechts lauter und nach links leiser; andere Aktionen tun in jede Richtung dasselbe, bis du sie trennst. Ein Drehknopf hat einen Namen und ein übliches Bild.

### Mehrere Funktionen für einen Drehknopf

Die drei Drehknöpfe und der Display-Drehknopf können je bis zu 4 Funktionen haben, etwa Lautstärke, Helligkeit und Titelwechsel. Füge nach einem Klick eine Funktion hinzu; danach **wechselt Drücken zur nächsten**, und der Display-Drehknopf zeigt, welche aktiv ist. Drehen stellst du je Funktion ein, der Rest gilt für alle. Ab zwei Funktionen dient „Drücken“ nur dem Wechsel; nimm für anderes „Halten“ oder „Doppelt drücken“.

Auch für Drehen bei gedrücktem Knopf ist eine eigene Aktion möglich, etwa normal Lautstärke und gedrückt Titelwechsel.

### Halten, doppelt drücken, abwechseln

Tasten und Drehknöpfe können für „Drücken“, „Halten“ und „Doppelt drücken“ eigene Aktionen haben. Nur mit „Drücken“ läuft es sofort; sonst wird kurz gewartet, um sie zu unterscheiden.

„Zwei Aktionen im Wechsel“ tut beim ersten Mal das eine, beim zweiten Mal das andere. Klappt eines nicht, wird es beim nächsten Mal erneut versucht.

Schlägt eine Aktion fehl, blinkt die Taste zwei Sekunden rot und die Seite nennt den Grund.

### Licht von Drehknöpfen und Reglern

Klicke auf einen Drehknopf oder Regler und wähle unter „Licht“:

- **Nicht festlegen**: Starlatch lässt das Licht in Ruhe. Es leuchtet, wie das Modul will, nach dem Einstecken meist im Regenbogen.
- **Eine feste Farbe, Atmen**: Farbe wählen oder im letzten Feld selbst mischen.
- **Langsamer Farbwechsel, Regenbogen**: Das Modul wechselt die Farben selbst.
- **Aus**.

Jeder Tastensatz kann eigenes Licht haben, oder ein ganzes Modul ist gleich. Nichts davon wird im Modul gespeichert; Starlatch stellt es beim Anschließen neu ein. Nach dem Beenden bleibt der letzte Stand, bis du neu einsteckst.

### Schieberegler

Klicke auf einen Regler und wähle, was er steuert: den Ton des Computers, das Mikrofon, ein Programm oder die Bildschirmhelligkeit. Die Stellung ist der Wert, und jeder der fünf kann ein anderes Programm steuern. Das Programm muss gerade Ton ausgeben. Bei anderen Aktionen, etwa Wiedergabe, löst jedes Schieben einmal aus.

### Was der Display-Drehknopf zeigt

Klicke auf den Display-Drehknopf. Oben wählst du Symbol der Aktion, eigenes Bild, Uhr, Lautstärke, Temperatur oder Auslastung von CPU und GPU, Speicher, Netzwerk, laufenden Titel, Datum, Wetter oder Status und Limits von Claude Code und Codex. Jeder Satz kann anders sein, oder du drückst „In jedem Tastensatz so anzeigen“. Beim Ändern von Lautstärke oder Helligkeit erscheint die Zahl und nach 1,5 Sekunden wieder das übliche Bild; hast du für die Aktion ein eigenes Bild gewählt, erscheint dieses.

Die CPU-Temperatur ist die, die Windows für die Hauptplatine nennt, nicht die je Kern. Bei Grafikkarten ist nur NVIDIA lesbar. „--“ heißt: kein Wert.

- **Laufender Titel**: Cover und Name; lange Namen laufen durch, das Tempo ist wählbar. Ohne Musik erscheint das Symbol der Aktion.
- **Wetter**: Wähle zuerst einen Ort; vorher geht nichts online. Solange Wetter angezeigt wird, kommt etwa alle 20 Minuten eine Anfrage, nur mit den ungefähren Koordinaten. Quelle: Open-Meteo.com (CC BY 4.0). „Kein Wetter abrufen“ beendet das.
- **Claude Code und Codex**: arbeitet, wartet auf dich, fertig, ruht oder aus. Gelesen wird nur der Status, den diese Programme auf dem Computer hinterlassen, nie die Chats; ihre Einstellungen bleiben unberührt. Wartet eines auf dich, blinkt Taste oder Drehknopf orange, bis du antwortest.
- **KI-Limits**: der Rest der 5 Stunden und der Woche für Claude, Codex und Antigravity, auch zusammen. Die Zahl ist, **was übrig ist**: ab 30 % orange, ab 10 % rot. Der Drehknopf zeigt auch, wie lange es bis zum Reset dauert. Das gibt es auch einzeln: `5D14H` sind 5 Tage und 14 Stunden, `3H07M` 3 Stunden und 7 Minuten, `45M` 45 Minuten. Gefragt wird direkt das offizielle Programm jedes Dienstes (Claude Code, Codex CLI, Antigravity CLI); es muss installiert und angemeldet sein. Auf der Seite „KI-Limits“ kannst du dich anmelden, ein weiteres Konto hinzufügen, das gezeigte Konto wählen, Unbenutztes abschalten und das Intervall festlegen: 1 bis 60 Minuten oder nur auf Knopfdruck; Antigravity höchstens alle 2 Minuten und vorerst mit einem Konto. Die Anmeldung läuft im offiziellen Programm; dieses Programm sieht und speichert weder Passwort noch Zugangsdaten. Nach einem Fehler bleibt die letzte Zahl, und die Seite nennt ihren Stand; ist ein Limit zurückgesetzt, erscheint „--“ statt einer alten Zahl.
- **Mehrere Konten**: Ist unter „KI-Limits“ ein zweites Konto hinzugefügt, kann jede Taste und jede Anzeige des Display-Drehknopfs unter „Welches Konto?“ ein eigenes zeigen. Ohne Auswahl gilt die Seite „KI-Limits“. Jedes Konto hat einen Namen und eine Farbe; den Namen änderst du auf dieser Seite, bis zu acht Buchstaben sind am besten lesbar. Alle Konten zusammen, höchstens drei, gibt es ebenfalls als Anzeige.
- **Freier Speicherplatz**: des Laufwerks mit Windows, in GB.

### Mehrere Anzeigen auf dem Display-Drehknopf

Nach der ersten Auswahl fügt „Anzeige hinzufügen“ weitere hinzu, bis zu 10. Die Reihenfolge lässt sich ändern.

- **Mit Drehknopf oder Walze**: anklicken und „Zum Wechseln der Anzeige am Display-Drehknopf“ wählen. Im Uhrzeigersinn kommt die nächste, gegen den Uhrzeigersinn die vorige; nach der letzten folgt die erste. Der Display-Drehknopf selbst kann weiter die Lautstärke regeln.
- **Automatisch**: wählen, nach wie vielen Sekunden (3 bis 60) die nächste kommt, oder „Nicht automatisch wechseln“. Nach dem Drehen beginnt die Zeit dort neu.
- Auch eine Taste kann das; die Aktionen stehen unter „Mehr“.

### Werte auf Tasten und die Ruheanzeige

Klicke auf eine Taste und wähle, was ein Druck auslösen soll: Häufiges steht gleich da, alles andere ist nach Arten sortiert, oder du tippst einfach. Halten, doppelt drücken, Bild und Name stehen unter „Mehr“. Soll eine Taste ständig Uhrzeit, Temperatur oder KI-Limit zeigen, wähle „Infos anzeigen“; jede Auswahl ist so gezeichnet, wie sie aussehen wird. Drücken führt weiter die Aktion aus. Eine leere Taste bekommt eine passende: Task-Manager bei Werten des Computers, die Nutzungsseite bei Claude und Codex, Explorer beim Laufwerk, Kalender beim Datum, eine Wetterseite beim Wetter, Stumm bei der Lautstärke; die Uhr bekommt keine.

Unter „Ruheanzeige“ auf der ersten Seite wählst du, was jede der 15 Tasten zeigt, wenn sie eine Weile niemand nutzt; die übrigen bleiben schwarz. Dann **holt der erste Druck nur die Symbole zurück**, erst der nächste führt aus. Drehknöpfe, Walzen und Regler sind nicht betroffen.

### Timer

„Countdown oder Pomodoro“: Drücken startet, die Taste zeigt die Restzeit, am Ende blinkt das Licht. „Stoppuhr“: Drücken startet oder pausiert, Halten setzt zurück.

### Ein Programm öffnen

Wähle „Programm öffnen“ und nimm ein Programm aus der Liste des Startmenüs oder füge den ganzen Pfad eines Programms, einer Datei oder eines Ordners ein. Die Taste bekommt sein Symbol, das du ändern kannst. In importierten Profilen laufen solche Tasten erst nach deiner Zustimmung.

### Text eintippen

Wähle „Text eintippen“ und gib den Text ein. Ein Druck tippt ihn ins vordere Fenster, ohne die Zwischenablage zu berühren. Höchstens 500 Zeichen; ein Zeilenumbruch drückt Enter. Beim bereinigten Export wird der Text geleert. **Gib nie ein Passwort ein.**

### Helligkeit

„Helligkeit und Ausrichtung“ auf der ersten Seite gilt für 15-Tasten-Display und Display-Drehknopf und dafür, wann und wie weit sie bei Nichtgebrauch dunkler werden. Jede Berührung macht sie wieder hell und zählt trotzdem. Auf derselben Seite stellst du alle Bildschirme des Computers gemeinsam ein; externe brauchen DDC/CI, das manche erst in ihrem Menü einschalten müssen. Auch Drehknöpfe, Walzen, Regler und Tasten können das.

Ist der Computer gesperrt, im Energiesparmodus oder sind seine Bildschirme aus, gehen auch Displays und Licht des Geräts aus und kommen von selbst zurück; das lässt sich dort abschalten. „Displays und Licht aus“ passt auch auf eine Taste; jede Berührung holt sie zurück.

Bilder werden passend zur Lage des Moduls aufrecht gedreht. Ist eines auf dem Gerät noch schief, drücke dort „Bilder um 90 Grad drehen“; „Zurück auf automatisch“ macht es rückgängig. Das ändert nur das Bild auf dem Gerät, die Vorschau ist immer aufrecht.

Tasten merken sich Geräte nach Namen, und ein Export enthält ihn. Steht dein Name darin, benenne das Gerät um oder entferne die Taste vor dem Teilen. Fehlt auf einem anderen Computer ein Gerät dieses Namens, muss es neu gewählt werden.

## Symbole auf den Modulen

15-Tasten-Display und Display-Drehknopf zeigen Symbole und Namen von selbst, genau wie das Bild auf der Seite. Änderungen folgen nach Sekunden, ohne Senden. Nicht belegte Tasten sind schlicht dunkel.

Für ein eigenes Bild wähle eine Taste oder den Display-Drehknopf und drücke „Eigenes Bild wählen“.

- PNG, JPG, WebP, GIF und BMP in jeder Größe bis 20 MB. Fotos werden aufrecht gedreht und nie verzerrt.
- „Füllen und zuschneiden“ füllt die Taste und schneidet den Rest ab; „Ganz zeigen“ zeigt alles und füllt Lücken mit einer Farbe.
- Ziehen verschiebt, das Mausrad zoomt; auch Pfeiltasten, + und − gehen.
- Der Name steht auf dem Bild. Ohne ihn: Haken bei „Namen auf dem Tastenbild zeigen“ entfernen, auch beim üblichen Symbol.
- Ohne eigenes Bild ändert „Symbol, Hintergrund und Schrift“ Symbol, Hintergrund sowie Größe und Platz der Schrift oder zeigt nur eines davon. „Hintergrund und Schrift für alle Tasten dieser Seite“ gilt für die ganze Seite.
- Änderungen werden von selbst gespeichert und gesendet. „Zurück zum Standardsymbol“ geht zurück.
- Ein bewegtes Bild auf einer Taste darf 1,5 MB haben. Durchsichtige Stellen bekommen eine Farbe. Für ein Video über alle Tasten gibt es die Bildwand weiter unten.
- Beim Drehen oder Drücken zeigt der Display-Drehknopf 1,5 Sekunden das Symbol dieser Aktion. Für ein eigenes Bild wähle zuerst die Aktion und dann ihr Bild.

Bitte beachte:

- „Gesendet“ heißt, dass der Computer das Bild geschickt hat. Das Modul meldet nicht, ob es erscheint; sieh am Gerät nach.
- Klappt das Senden nicht, wird es einige Male wiederholt. Prüfe sonst das Kabel und drücke „Erneut senden“.
- Nach Schließen der Seite, Neustart, Umstecken oder Pause kommen die Bilder von selbst zurück.
- Bilder liegen im Einstellungsordner dieses Computers. Ein exportiertes Profil enthält sie nicht; andere sehen die üblichen Symbole.
- Der Display-Drehknopf ist rund, die Ecken fehlen. Der Kreis beim Zuschneiden zeigt, was zu sehen ist.

### Symbolstil

Drücke „Symbolstil“ und wähle einen von 30. Tasten und Drehknopf-Bildschirm ändern sich zusammen, im Bild und am Gerät, samt Hintergrund, Symbolen, Schriftfarbe und Ring. Beim ersten Mal braucht ein Stil einige Sekunden.

- **Bewegt (10)**: Sternverschluss, Gezeiten, Equalizer, Uhrwerk, Blütezeit, Sternenweg, Tonband, Stromstoß, Blende und Papierflieger. Die Tasten bewegen sich sanft. Auf dem Drehknopf haben Lautstärke, Helligkeit, Temperaturen, KI-Limits und Rücksetzzeiten je eine eigene Szene. Rechts drehen, links drehen, einmal drücken, zweimal drücken, halten und gehalten drehen haben je eine eigene Bewegung.
- **Unbewegt (20)**: Platine, Stahl, Zweifarbig, Titan, Arcade, Zirkel, Monsterchen, Sturm, Instrument, Faltlicht, Starlatch, Register, Sashiko, Diner, Neonröhre, Pudding, Rotes Siegel, Bergdunst, Theater und Vinyl.
- **Wie bisher**: das frühere Aussehen.

Wer keine Bewegung möchte oder Leistung sparen will, schaltet „Bewegte Stile bewegen“ aus. Das Schließen des Fensters hält sie nicht an.

Jeder Stil zeichnet alle 153 Symbole auf seine Art. Eigene Bilder, Namen und gewählte Farben bleiben.

**Figuren hinter den KI-Limits**: Hinter den Zahlen steht blass eine eigens gezeichnete Figur, eine je Dienst. Am Ende derselben Seite kannst du „Eigenes Bild“ oder „Keine“ wählen. Das eigene Bild bleibt auf diesem Computer und ist nicht Teil eines Exports.

## 15-Display-Bildwand

„15-Display-Bildwand“ auf der ersten Seite verteilt ein Bild oder Video über alle 15 Tasten-Displays. Es wird mittig zugeschnitten; du kannst ziehen, zoomen oder alles einpassen und drückst dann „Auf die 15 Displays“.

- Bis zu 8 Bildwände. Sie können sich abwechseln oder nur bei einem bestimmten Satz laufen; ein Satz ohne eigene spielt die für alle Sätze.
- Jede Taste holt die Symbole zurück. **Der erste Druck tut nur das**, erst der nächste führt aus. Drehknöpfe, Walzen und Regler sind nicht betroffen.
- Nach 30 Sekunden ohne Druck läuft sie wieder; die Zeit ist änderbar oder abschaltbar. Auch beim Bearbeiten kommen die Symbole zurück.
- Videos dauern bis 30 Sekunden, haben keinen Ton und wiederholen sich. Wähle 10, 15 oder 20 Bilder pro Sekunde; 15 reichen meist, mehr belastet den Computer stärker. Bei längeren Videos wählst du den Anfang.
- Was der Browser nicht lesen kann (WMV, AVI und andere), wandelt Windows um: die ersten 5 Minuten, Dateien bis 1 GB; Zwischendateien werden danach gelöscht. Fehlt Windows der Decoder, geht es nicht, und die Seite sagt es.
- Jedes Display hat nur 72 × 72 Punkte, und die Lücken verdecken etwas; kleine Schrift ist schwer lesbar.
- Der Computer sendet ständig, daher stoppt das Video im Energiesparmodus oder wenn Starlatch endet. Viele Stunden Dauerbetrieb sind nicht getestet.
- Wird das Modul später gedreht, wähle die Datei neu.
- Mit „Bearbeitungsschutz“ oder Pause holen Tasten die Symbole nicht zurück; drücke „Zurück zu den Symbolen“ auf der Seite.

## Hat sich die Lautstärke geändert?

Ändert eine Taste oder ein Drehknopf die Lautstärke des Computers, erscheint die Anzeige von Windows. In diesen Fällen nicht, die Lautstärke ändert sich trotzdem:

- Der Computer ist stumm und bleibt es.
- Die feste Lautstärke ist schon eingestellt.
- Strg, Umschalt, Alt oder die Windows-Taste ist gedrückt.
- Es ging um ein Programm oder das Mikrofon; das zeigt Windows nie.

Bei geöffneter Seite steht unter dem Bild, was benutzt wurde, was es tat und wie laut es jetzt ist.

## Aktionen aufzeichnen: einmal vormachen, dann mit einer Taste wiederholen

Wähle eine Taste und dann „Aktionen aufzeichnen“. Die bisherige Aktion wird der erste Schritt. Schritte lassen sich aufzeichnen oder von Hand hinzufügen, auch gemischt.

Statt aufzuzeichnen kannst du „Fertige Vorlage verwenden“ öffnen: ganze Seite kopieren, in ein anderes Fenster kopieren, einfügen und senden, speichern und Seite ansehen, Dauerklicken, langsam scrollen, regelmäßig neu laden. Danach lässt sich jeder Schritt ändern.

### Aufzeichnen

1. Drücke „Aufzeichnung starten“. Oben am Bildschirm erscheint ein rotes Schild „● Aufzeichnung“. Bis es verschwindet, wird alles mit Tastatur und Maus aufgezeichnet, auch in anderen Programmen.
2. Tu, was aufgezeichnet werden soll.
3. Drücke **Strg+F12** oder klicke auf das rote Schild. Zurück auf der Seite sind die Schritte da.

- Nur die Tastatur: vorher den Haken bei „Auch die Maus aufzeichnen“ entfernen.
- Normalerweise entstehen lesbare Schritte wie „Ctrl + C drücken“. Soll auch zählen, wie lange jede Taste gehalten wurde, etwa bei Spielen oder beim Zeichnen, setze den Haken dafür.
- Die Pausen dazwischen: wie bei dir, immer 0,1 Sekunden oder keine.
- Klicks gehen auf **eine feste Stelle des Bildschirms**. Wird das Fenster verschoben oder anders groß, gehen sie daneben. Ein Tastenkürzel ist zuverlässiger.
- Höchstens fünf Minuten oder 1.000 Aktionen, dann endet es von selbst.
- Fenster mit Administratorrechten lässt Windows normale Programme weder aufzeichnen noch bedienen.
- Das Aufgezeichnete steht als Text in den Einstellungen. **Zeichne nie ein Passwort auf.**

### Selbst bauen

- **Schritt hinzufügen**: eine Aktion, warten, Taste halten oder loslassen, Maus oder Wiederholung. Öffne vorher einen Schritt, um den neuen dahinter einzufügen.
- **Schritt ändern**: anklicken. Ziehe die Punkte links für die Reihenfolge oder nutze ↑ ↓. Jeder Schritt lässt sich kopieren und entfernen.
- **Stelle für die Maus**: „Immer an derselben Stelle“ wählen, „Mausposition in 3 Sekunden übernehmen“ drücken und die Maus dorthin bewegen.
- **Wiederholen**: das Ganze einmal, mehrmals oder endlos. Für einen Teil füge eine Wiederholung hinzu und ziehe die Schritte hinein; bis zu vier Ebenen.

### Anhalten

**Dieselbe Taste noch einmal drücken stoppt sofort.** Alle gehaltenen Tasten und Maustasten werden losgelassen. Auch der Stopp-Knopf der Seite, Pause im Infobereich und Ausstecken halten an. Während eines langen Ablaufs gehen die anderen Tasten weiter. Es läuft nur ein langer Ablauf; ein neuer beendet den vorigen.

### Bausteine

Speichere häufige Schritte unter einem Namen und nutze sie in den Abläufen anderer Tasten. Änderst du den Baustein, ändern sich alle mit. Löschst du ihn, behalten die Abläufe seine Schritte. Ein Baustein kann keinen anderen enthalten.

Ein Ablauf hat höchstens 512 Schritte und insgesamt fünf Minuten Wartezeit, ohne Wiederholungen gerechnet; es gibt höchstens 100 Bausteine. „Ausprobieren“ zeigt alles nur auf der Seite und bewegt weder Tastatur noch Maus. Eine Suche nach Bildern oder Farben auf dem Bildschirm gibt es nicht.

## Sicherung und frühere Einstellungen

Unter „Einstellungen → Teilen und sichern“:

- **Vollständige Sicherung**: Tasten, Bilder und Bildwände in einer Datei, etwa für einen neuen Computer. Sie ist nur für dich; **gib sie nicht weiter**. Zum Teilen gibt es den bereinigten Export.
- **Zu früheren Einstellungen zurück**: Bevor du etwas änderst, wird der Stand aufgehoben, die letzten 10 Male. Auch der Stand vor dem Zurückgehen bleibt. Das umfasst Tasten und Bilder, keine Bildwände.

## Mit Windows starten

Schalte „Tasten nach der Anmeldung automatisch bereitmachen“ unter „Einstellungen → Computer und Engine“ ein. Ab der nächsten Anmeldung startet Starlatch im echten Modus im Hintergrund, ohne schwarzes Fenster; bedient und beendet wird es über das Symbol im Infobereich. Das ist anfangs aus und braucht keine Administratorrechte.

Nach einem Update oder Verschieben des Ordners wirst du gebeten, es neu einzuschalten. Schaltest du es im Task-Manager aus, meldet Windows das nicht, und die Konsole zeigt es weiter als eingeschaltet.

## Profile anderer sicher nutzen

Hole ein JSON-Profil für dieses Programm (unter 256 KB) aus einer Quelle, der du vertraust. Sichere unter „Einstellungen → Teilen und sichern“ zuerst deine Einstellungen mit „Bereinigte Profildatei exportieren“, drücke dann „Profildatei sicher importieren“ und wähle die Datei.

Du siehst, welche Tasten sicher sind, welche deine Zustimmung brauchen und welche nicht gehen. Nimm beim ersten Mal „Nur sichere Tasten importieren“. „Alle bestätigen und importieren“ nur, wenn du jedes Programm, jeden Befehl und jede Steuerung anderer Software verstehst und vertraust. Im Zweifel schließe es; die Wahl der Datei ändert nichts. Die Prüfung gilt zehn Minuten.

Ein Import fügt Tastensätze hinzu. Gleichnamige werden umbenannt, deine bleiben alle. Zum Teilen nur „Bereinigte Profildatei exportieren“ verwenden. Gib nie den Einstellungsordner, Passwörter, Token, private Pfade, Seriennummern oder Screenshots mit persönlichen Daten weiter. Nicht teilbare Aktionen können im Export fehlen.

## Ein Plugin prüfen

Öffne das Manifest (JSON) eines Plugins, füge alles unter „Einstellungen → Über → Plugin-Manifest prüfen“ ein und drücke „Dieses Manifest prüfen“.

Du siehst Name, Zahl der Aktionen, verlangte Rechte und ob es riskant ist. Das gilt für Plugins, die das Netzwerk nutzen, Programme starten oder Dateien lesen oder schreiben. Falsches Format, Zugriff auf andere Ordner und verschwiegene Risiken werden blockiert.

Geprüft wird nur der Text. Nichts wird geladen, installiert oder ausgeführt, und Starlatch kann noch keine Plugins ausführen. Das Manifest stammt vom Autor, daher **macht eine bestandene Prüfung ein Plugin nicht sicher**. Nutze nur Quellen, denen du vertraust.

## OBS auf diesem Computer

Schalte in OBS unter „Werkzeuge → WebSocket-Server-Einstellungen“ Server und Authentifizierung ein. OBS braucht WebSocket v5. Notiere Port (meist `4455`) und Passwort. Router oder Firewall musst du dafür nicht öffnen.

Trage beides unter „Einstellungen → Verbundene Dienste“ bei „OBS-Verbindung auf diesem Computer“ ein und drücke „Speichern und verbinden“, kurz darauf „Verbindung prüfen“. Steht die Verbindung, gib einer Taste eine OBS-Aktion. Wähle Szene oder Tonquelle aus der Liste dessen, was OBS hat; ist OBS zu, kannst du auch genau denselben Namen eingeben. Wird OBS später oder erneut geöffnet, verbindet sich Starlatch von selbst wieder.

Die Demo simuliert das nur. Für echte Steuerung nimm den echten Modus und teste zuerst mit einer harmlosen Szene. Der Port von OBS hat nichts mit `17890` der Konsole zu tun.

Das Passwort liegt in der Anmeldeinformationsverwaltung dieses Windows-Kontos, getrennt von allem, was du teilst. Ein leeres Feld behält es; zum Entfernen setze den Haken bei „Gespeichertes Passwort löschen“ und speichere. Verbunden wird nur mit `127.0.0.1`.

## Streamlabs Desktop auf diesem Computer

1. Öffne Streamlabs Desktop.
2. Drücke unter „Einstellungen → Verbundene Dienste“ bei „Streamlabs-Verbindung auf diesem Computer“ auf „Speichern und verbinden“. Meist ist kein Token nötig.
3. Steht die Verbindung, gib einer Taste eine Streamlabs-Aktion: Szene, Stream, Aufnahme oder Stumm. Namen müssen genau wie in Streamlabs sein.

Wird Streamlabs später geöffnet oder zwischendurch geschlossen, versucht Starlatch es alle 10 Sekunden erneut. „Trennen“ beendet das.

## Discord auf diesem Computer

Discord schränkt die Sprachsteuerung stark ein. Lies das zuerst:

- Du brauchst die ID einer Anwendung, die du auf der Discord-Entwicklerseite angelegt hast, und ein Token mit `rpc`, `rpc.voice.read` und `rpc.voice.write`. Starlatch besorgt das Token nicht für dich.
- Nur von Discord zugelassene Partner dürfen das allen anbieten. Jede andere Anwendung geht nur für Konten auf ihrer Testerliste.
- Token laufen ab. Dann meldet die Konsole, dass Discord es nicht akzeptiert, und du speicherst ein neues.

Trage beides unter „Einstellungen → Verbundene Dienste“ bei „Discord-Sprachverbindung“ ein und drücke „Speichern und verbinden“. Danach können Tasten Mikrofon und Ton stummschalten und den Sprachmodus wechseln.

**Ohne Token:** Lege in Discord unter „Benutzereinstellungen → Tastenkürzel“ ein Kürzel fest und gib in Starlatch einer Taste „Eigenes Tastenkürzel“ mit demselben Kürzel. Dafür ist keine Verbindung nötig.

Beide Verbindungen nutzen nur Programme auf diesem Computer. Token liegen in der Anmeldeinformationsverwaltung, nie in Profil oder Export, und werden nicht wieder angezeigt. Beides wurde mit simulierten Programmen getestet, noch nicht mit dem echten Discord und Streamlabs; Berichte ohne persönliche Daten sind willkommen.

## Einstellungen und Probleme

Die Einstellungen liegen in `%LOCALAPPDATA%\masterhub-rs\<mode>-<port>\`; die Demo nutzt `virtual-17890`. Ein anderer Modus oder Port hat andere Einstellungen; verloren ist nichts. Zum Umziehen der Tasten nimm bereinigten Export und Import. Beende die Engine, bevor du den Ordner sicherst, und veröffentliche nie Verbindungsdaten.

| Problem | Was tun |
| --- | --- |
| Es läuft angeblich schon | Das ist normal, die Konsole öffnet sich. Für Neustart oder anderen Modus zuerst „Ganz beenden“ im Infobereich. `-AllowMultipleInstances` mit anderem `-Port` nur, wenn du wirklich zwei willst. |
| Engine nicht gefunden | Das ganze ZIP entpacken; `hub-daemon.exe` muss neben `scripts` liegen und darf nicht in Quarantäne sein. Quelle und Hash erneut prüfen. Den Virenscanner nicht abschalten. |
| PowerShell-Skripte nicht erlaubt | Quelle, Hash und Inhalt prüfen und die Datei in ihren Eigenschaften freigeben, falls deine Organisation das erlaubt. Sind Skripte verboten, frage die Administration; ändere nicht die Richtlinie des Computers. Auch der direkte Start unten geht. |
| Port belegt | Ein anderes Programm nutzt ihn. Nimm `-Port 17891`. Unbekannte Dienste werden nie geöffnet. |
| Kein Browser öffnet sich | Ist alles bereit, öffne `http://127.0.0.1:17890` selbst, mit deinem Port. |
| Engine endet oder braucht zu lange | Starte sie wie unten direkt, um den Fehler zu sehen, nicht als Administrator. Melde Version, Modus und Fehlertext ohne persönliche Daten. |
| OBS nicht verbunden oder Passwort falsch | Prüfe, ob OBS läuft und Port und Passwort stimmen, und speichere neu. Das Passwort nie in einen Bericht schreiben. |
| Streamlabs nicht verbunden | Prüfe, ob Streamlabs Desktop läuft und beide als normaler Benutzer laufen. Wurde ein Token abgelehnt, Haken bei „Gespeichertes Token löschen“ setzen und speichern. |
| Discord akzeptiert ID oder Token nicht | Prüfe ID, Ablauf, die drei Rechte und die Testerliste. Sonst nimm ein Tastenkürzel. |
| Die Seite sagt, dass die Engine nicht läuft | Starte sie neu; die Seite verbindet sich in zehn Sekunden und sagt, ob die letzte Änderung fehlt. |
| Module am falschen Platz | Die Anordnung liegt im Browser. Nach Wechsel von Browser oder Port oder Löschen der Daten neu anordnen. |
| Module tun nichts | Standard ist die Demo; nimm `-Mode native -Tray`. Prüfe Pause, Bearbeitungsschutz und Originalsoftware. Programme mit Administratorrechten kann Windows sperren. |
| Licht, Bilder oder Richtung falsch | Engine beenden, Einstellungen behalten. Modell und Firmware-Version melden, nie Seriennummer oder vollen Gerätepfad. |

Ohne Skript startest du in PowerShell im entpackten Ordner so und öffnest den Browser selbst. Gespeichert wird im aktuellen Ordner, der beschreibbar sein muss:

```powershell
.\hub-daemon.exe --serve --mode virtual --port 17890
```

Fehler stehen in diesem Fenster. `Strg+C` beendet es; Schließen des Fensters beendet auch die Engine. Läuft Starlatch schon, erklärt das die zweite Kopie und endet. Die Dateien sind noch nicht signiert. Fragt Windows nach, prüfe zuerst Quelle und Hash; ein Hash ersetzt keine vertrauenswürdige Quelle.

## Mehr

Für den Alltag musst du die Bestandteile von Starlatch nicht kennen. Falls du neugierig bist:

- [Alle Bestandteile](https://github.com/b22779200/starlatch/blob/main/README.md)
- [`hub-probe`, Hardwaredaten aufzeichnen](https://github.com/b22779200/starlatch/blob/main/docs/HARDWARE_CAPTURE_GUIDE.md): ein Werkzeug für die Kommandozeile, nicht in der portablen Version
- [`hub-plugins`, das Format der Plugins](https://github.com/b22779200/starlatch/blob/main/docs/plugin-sdk.md)
- [Die lokale API](https://github.com/b22779200/starlatch/blob/main/docs/daemon-ipc.md)
