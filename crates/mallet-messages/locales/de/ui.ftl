### Texte, die nicht zu einer einzelnen Befundart gehören: Beschriftungen und
### Berichtszeilen für Kommandozeile und Desktop-App.

severity-error = Fehler
severity-warning = Warnung
severity-info = Hinweis

confidence-certain = sicher
confidence-likely = wahrscheinlich
confidence-hint = Vermutung

label-file = Datei
label-mod = Mod
label-remedy = Was tun
label-kind = Art
label-severity = Schwere
label-confidence = Sicherheit

location-game-dir = Spielordner
location-plugin-list = Liste der aktiven Plugins
location-extender-log = Protokoll des Script Extenders
location-deployment-manifest = Vortex' Liste der bereitgestellten Dateien
location-manager-state = Vortex' gespeicherter Zustand
location-downloads = Vortex' heruntergeladene Mod-Archive
location-unpacker = Programm zum Hineinsehen in Mod-Archive
location-masterlist = LOOTs Liste bekannter Plugin-Probleme (Masterliste)
location-crash-logs = Ordner mit Absturzberichten
location-mod-staging = Vortex' Ordner der installierten Mods (die Namen ihrer Dateien, und die Dateien der Dinge, die du unter Assets ansiehst)
origin-given = von dir angegeben
origin-registry = aus dem Eintrag, den der Launcher des Spiels in die Windows-Registry schreibt
origin-standard = am üblichen Ort
origin-steam = in einer deiner Steam-Bibliotheken gefunden
origin-gog = aus dem Eintrag, den GOG Galaxy in die Windows-Registry schreibt
origin-manager = genannt in Vortex' Liste der bereitgestellten Dateien
location-manager-instance = Mod Organizers Instanz (seine Einstellungen, das verwendete Profil und was er über jede Mod weiß)
location-manager-mods = Mod Organizers Ordner der installierten Mods (das Spiel sieht ihre Dateien dort, deshalb werden sie dort gelesen)
origin-manager-settings = genannt in Mod Organizers Einstellungen
location-not-found = nicht gefunden

report-game = { $name } { $version }
report-game-unknown-version = { $name } (Version unbekannt)
report-extender = Script Extender { $version }
report-plugins-checked =
    { $count ->
        [one] 1 Script-Extender-Plugin geprüft
       *[other] { $count } Script-Extender-Plugins geprüft
    }
report-files-read =
    { $plugins ->
        [one] 1 Plugin
       *[other] { $plugins } Plugins
    } und { $archives ->
        [one] 1 Archiv
       *[other] { $archives } Archive
    } gelesen
report-installers-read =
    { $count ->
        [one] 1 Mod-Installer gelesen
       *[other] { $count } Mod-Installer gelesen
    }
report-meshes-compared =
    { $count ->
        [one] 1 Ersatz-Modell mit dem Original verglichen
       *[other] { $count } Ersatz-Modelle mit dem Original verglichen
    }
report-no-extender-log = Der Script Extender hat kein Protokoll geschrieben, seine Plugins wurden deshalb nicht geprüft.
report-version-since =
    { $since ->
        [start] Seit dem letzten Spielstart
       *[scan] Seit dem letzten Scan
    }: { $changes }.
report-version-game = das Spiel ging von { $from } auf { $to }
report-version-extender = der Script Extender ging von { $from } auf { $to }
report-version-plugins =
    { $count ->
        [one] 1 Script-Extender-Plugin wurde aktualisiert
       *[other] { $count } Script-Extender-Plugins wurden aktualisiert
    }
report-version-mods =
    { $count ->
        [one] 1 Mod wurde aktualisiert
       *[other] { $count } Mods wurden aktualisiert
    }
report-version-unfit =
    { $count ->
        [one] 1 Plugin passt nicht mehr
       *[other] { $count } Plugins passen nicht mehr
    }: { $files }
report-version-foundation = der Script Extender oder die Address Library unterstützt die Spielversion noch nicht
report-no-findings = Keine Probleme gefunden.
report-totals =
    { $errors ->
        [one] 1 Fehler
       *[other] { $errors } Fehler
    }, { $warnings ->
        [one] 1 Warnung
       *[other] { $warnings } Warnungen
    }, { $notes ->
        [one] 1 Hinweis
       *[other] { $notes } Hinweise
    }
report-notes-hidden = Hinweise sind nicht aufgelistet. Mit --notes werden sie angezeigt.
report-explain-hint = Mehr zu einem Befund: mallet explain <Art>
report-no-scan = Es ist noch kein Scan gespeichert. Starte zuerst "mallet scan".

explain-unknown-kind = Eine Befundart namens "{ $kind }" gibt es nicht. "mallet kinds" listet alle auf.

## Aktionen: was sich gegen einen Befund tun lässt und was daraus wurde.

label-action = Von hier beheben

action-reinstall-mod = In Vortex neu installieren
    .description = Vortex öffnet den Installer von { $mod } erneut, mit deiner früheren Auswahl vorbelegt. Geh ihn Seite für Seite durch und kreuze die hier aufgeführten Optionen an; das passiert nicht von selbst. Es ändert sich nichts, bis du den Installer dort abschließt.

action-reinstall-mod-leave-out = { $mod } ohne { $count ->
        [one] den Patch
       *[other] diese Patches
    } neu installieren
    .description = Vortex öffnet den Installer von { $mod } erneut mit deiner früheren Auswahl, { $count ->
        [one] die hier aufgeführte Option
       *[other] die { $count } hier aufgeführten Optionen
    } abgewählt{ $tickCount ->
        [0] {""}
       *[other] , { $tickCount ->
            [one] die Option
           *[other] die Optionen
        } an ihrer Stelle angekreuzt
    }. Geh ihn Seite für Seite durch und schließe ab; bis dahin ändert sich nichts. Stelle danach bereit, wenn Vortex fragt.

guide-page = Seite { $page } von { $pages }

action-hide-objects = Patch „{ $name }“ in Vortex installieren
    .description = Mod Mallet schreibt den Patch als eigene kleine Mod, und Vortex installiert sie. Im Spiel ersetzt sie { $count ->
        [one] 1 Objekt
       *[other] { $count } Objekte
    } durch einen unsichtbaren Marker{ $moved ->
        [0] {""}
        [one] , verschiebt 1 Objekt
       *[other] , verschiebt { $moved } Objekte
    }{ $paths ->
        [0] {""}
        [one] und repariert die Wege an 1 Ort
       *[other] und repariert die Wege an { $paths } Orten
    }. Zum Ausblenden braucht es Base Object Swapper. Schaltest du die Mod in Vortex aus, ist alles wieder wie vorher; deine Entscheidungen bleiben in Mod Mallet.

action-load-after = { $plugin } gewinnen lassen
    .description = Vortex bekommt eine Regel, { $plugin } nach { $after } zu laden, und sortiert deine Plugins neu. Was beide ändern, kommt dann aus { $plugin }; was nur { $after } ändert, bleibt. Die Regel findest du in Vortex' Plugin-Liste und kannst sie dort wieder entfernen.

action-disable-mod = { $mod } deaktivieren
    .description = Vortex schaltet { $mod } im verwendeten Profil ab und bittet ums Bereitstellen. Gelöscht wird nichts; schalte die Mod in Vortex wieder ein, um es rückgängig zu machen.

action-disable-plugins = { $plugin } ausschalten
    .description = Vortex schaltet { $plugin } in seiner Plugin-Liste aus{ $otherCount ->
        [0] {""}
        [one] , zusammen mit dem Plugin, das darauf aufbaut ({ $others })
       *[other] , zusammen mit den { $otherCount } Plugins, die darauf aufbauen ({ $others })
    }, und zeigt dir die Liste. Das Spiel lädt { $plugin } dann nicht mehr, auch nicht das Archiv mit demselben Namen. Gelöscht wird nichts; setz den Haken bei { $plugin } in Vortex' Plugin-Liste wieder, um es rückgängig zu machen.

action-enable-mod = { $mod } einschalten
    .description = Vortex schaltet { $mod } im verwendeten Profil ein und bittet ums Bereitstellen. Schalte die Mod in Vortex wieder ab, um es rückgängig zu machen.

action-file-overrides = Fassung von { $mod } nehmen
    .description = Vortex lässt { $count } { $count ->
        [one] Datei
       *[other] Dateien
    } dieses Gegenstands bei den anderen Mods weg, die sie mitbringen, sodass die von { $mod } ins Spiel kommen, und stellt neu bereit. Nur diese Dateien wechseln. In Vortex findest du es unter den Dateikonflikten der Mods und kannst es dort zurücknehmen.

action-file-overrides-archives = Fassung aus den Archiven nehmen
    .description = Vortex lässt { $count } { $count ->
        [one] Datei
       *[other] Dateien
    } dieses Gegenstands bei den Mods weg, die sie lose mitbringen, sodass die Fassung aus den Archiven zu sehen ist, und stellt neu bereit. In Vortex findest du es unter den Dateikonflikten der Mods und kannst es dort zurücknehmen.

action-file-overrides-reset = Wahl zurücknehmen
    .description = Vortex stellt { $count } { $count ->
        [one] Datei
       *[other] Dateien
    } dieses Gegenstands wieder von allen Mods bereit, die sie mitbringen; dann entscheidet wieder die Reihenfolge der Mods.

action-deploy = Jetzt in Vortex bereitstellen
    .description = Vortex stellt bereit, wie mit seinem eigenen Knopf „Deploy“: Was sich dort geändert hat, kommt in den Data-Ordner des Spiels, und die Dateien abgeschalteter Mods verschwinden daraus. Mod Mallet prüft danach erneut.

action-enable-plugins = { $plugin } einschalten
    .description = Vortex schaltet { $plugin } in seiner Plugin-Liste ein{ $otherCount ->
        [0] {""}
        [one] , zusammen mit { $others }
       *[other] , zusammen mit { $otherCount } weiteren ({ $others })
    }. Das Spiel lädt { $plugin } dann wieder. Nimm den Haken in Vortex' Plugin-Liste wieder heraus, um es rückgängig zu machen.

action-sort-plugins = Plugins mit LOOT sortieren
    .description = Vortex sortiert deine Plugins wie mit seinem eigenen „Sort now“: LOOT bringt sie in eine Reihenfolge, die funktioniert, und hält sich an die Regeln, die du oder Mod Mallet ihm gegeben habt. Ein Sortieren wird nicht rückgängig gemacht; Vortex sortiert jedes Mal genauso.

action-load-last = { $plugin } zuletzt laden
    .description = Vortex bekommt Regeln, { $count ->
        [one] { $plugin }
       *[other] die { $count } Plugins des Patches
    } nach jedem anderen eingeschalteten Plugin zu laden, außer denen, die Werkzeuge wie DynDOLOD aus der ganzen Ladereihenfolge gemacht haben, und sortiert neu. Kein später geladenes Plugin kann dann rückgängig machen, was der Patch ändert. Die Regeln findest du in Vortex' Plugin-Liste und kannst sie dort entfernen.

action-stop-load-last = { $plugin } nicht mehr zuletzt laden
    .description = Vortex entfernt die Regeln, die { $count ->
        [one] { $plugin }
       *[other] die { $count } Plugins des Patches
    } nach den anderen gehalten haben, und sortiert neu.

action-remove-load-after = Regel für { $plugin } zurücknehmen
    .description = Vortex entfernt die Regel, { $plugin } nach { $after } zu laden, und sortiert deine Plugins neu.

## Dieselben Aktionen für Mod Organizer 2, der keine Anfragen von außen
## annimmt: Sie sagen, was dort von Hand zu tun ist (ADR 0064).

action-reinstall-mod-mo2 = In Mod Organizer neu installieren
    .description = Mod Mallet kann Mod Organizer nicht darum bitten, deshalb sind es ein paar Klicks für dich: Klicke in Mod Organizers Mod-Liste links mit der rechten Maustaste auf { $mod } und installiere die Mod dort neu. Geh den Installer Seite für Seite durch und kreuze die hier aufgeführten Optionen an. Prüfe danach noch einmal.

action-reinstall-mod-leave-out-mo2 = { $mod } in Mod Organizer neu installieren
    .description = Mod Mallet kann Mod Organizer nicht darum bitten, deshalb sind es ein paar Klicks für dich: Klicke in Mod Organizers Mod-Liste links mit der rechten Maustaste auf { $mod } und installiere die Mod dort neu. Geh den Installer Seite für Seite durch und wähle die hier aufgeführten Optionen ab{ $tickCount ->
        [0] {""}
       *[other] ; kreuze die stattdessen aufgeführten an
    }. Prüfe danach noch einmal.

action-hide-objects-mo2 = Patch für Mod Organizer schreiben
    .description = Mod Mallet schreibt eine kleine Mod, die im Spiel { $count ->
        [one] 1 Objekt
       *[other] { $count } Objekte
    } durch eine unsichtbare Markierung ersetzt, in seinen eigenen Ordner. Mod Organizer kann nicht gebeten werden, sie zu installieren: Installiere sie oben in Mod Organizer als neue Mod aus einem Archiv, wähle die Datei und hake die neue Mod an. Sie braucht Base Object Swapper. Hake die Mod ab oder entferne sie, um die Objekte zurückzuholen.

action-load-after-mo2 = { $plugin } gewinnen lassen
    .description = Mod Mallet kann Mod Organizer nicht darum bitten. Zieh in Mod Organizers Plugin-Liste rechts { $plugin } unter { $after }. Was beide ändern, kommt dann aus { $plugin }; was nur { $after } ändert, bleibt. Sortieren mit LOOT kann es zurückschieben; gib LOOT dann dieselbe Regel.

action-disable-mod-mo2 = { $mod } in Mod Organizer abhaken
    .description = Mod Mallet kann Mod Organizer nicht darum bitten. Nimm in Mod Organizers Mod-Liste links den Haken bei { $mod } heraus. Gelöscht wird nichts; setz den Haken wieder, um es rückgängig zu machen.

action-disable-plugins-mo2 = { $plugin } in Mod Organizer abhaken
    .description = Mod Mallet kann Mod Organizer nicht darum bitten. Nimm in Mod Organizers Plugin-Liste rechts den Haken bei { $plugin } heraus{ $otherCount ->
        [0] {""}
       *[other] , ebenso bei { $others }, die darauf aufbauen
    }. Gelöscht wird nichts; setz den Haken wieder, um es rückgängig zu machen.

action-enable-mod-mo2 = { $mod } in Mod Organizer anhaken
    .description = Mod Mallet kann Mod Organizer nicht darum bitten. Setz in Mod Organizers Mod-Liste links den Haken bei { $mod }. Nimm ihn wieder heraus, um es rückgängig zu machen.

action-file-overrides-mo2 = Fassung von { $mod } nehmen
    .description = Mod Mallet kann Mod Organizer nicht darum bitten. Zieh in Mod Organizers Mod-Liste links { $mod } unter die anderen Mods, die { $count ->
        [one] diese Datei
       *[other] diese { $count } Dateien
    } mitbringen: Die Mod weiter unten gewinnt. Das verschiebt alle ihre Dateien; um nur diese zu ändern, öffne stattdessen jede andere Mod per Doppelklick und verstecke sie im Reiter mit den Konflikten.

action-file-overrides-archives-mo2 = Fassung aus den Archiven nehmen
    .description = Mod Mallet kann Mod Organizer nicht darum bitten. Öffne in Mod Organizer jede Mod, die { $count ->
        [one] die Datei
       *[other] die { $count } Dateien
    } lose mitbringt, per Doppelklick und verstecke sie im Reiter mit den Konflikten, damit die Fassung aus den Archiven zu sehen ist. Hol sie dort wieder hervor, um es rückgängig zu machen.

action-file-overrides-reset-mo2 = Wahl zurücknehmen
    .description = Mod Mallet kann Mod Organizer nicht darum bitten. Öffne in Mod Organizer jede Mod, in der du { $count ->
        [one] die Datei
       *[other] die { $count } Dateien
    } versteckt hast, per Doppelklick und hol sie im Reiter mit dem Dateibaum wieder hervor; dann entscheidet wieder die Reihenfolge der Mods.

action-deploy-mo2 = Nichts bereitzustellen
    .description = Mod Organizer zeigt dem Spiel seine Mods, während es läuft; bereitstellen musst du dort nichts. Prüfe einfach erneut.

action-enable-plugins-mo2 = { $plugin } in Mod Organizer anhaken
    .description = Mod Mallet kann Mod Organizer nicht darum bitten. Setz in Mod Organizers Plugin-Liste rechts den Haken bei { $plugin }{ $otherCount ->
        [0] {""}
       *[other] , ebenso bei { $others }
    }. Nimm ihn wieder heraus, um es rückgängig zu machen.

action-sort-plugins-mo2 = In Mod Organizer mit LOOT sortieren
    .description = Mod Mallet kann Mod Organizer nicht darum bitten. Klick über Mod Organizers Plugin-Liste rechts auf „Sortieren“; LOOT sortiert und hält sich an deine Regeln.

action-load-last-mo2 = { $plugin } ans Ende schieben
    .description = Mod Mallet kann Mod Organizer nicht darum bitten. Zieh in Mod Organizers Plugin-Liste rechts { $count ->
        [one] { $plugin }
       *[other] die { $count } Plugins des Patches
    } ans Ende, nur vor die Plugins, die Werkzeuge wie DynDOLOD gemacht haben. Sortieren mit LOOT kann { $count ->
        [one] es
       *[other] sie
    } zurückschieben; gib LOOT dann eine Regel.

action-stop-load-last-mo2 = { $plugin } wieder von LOOT einordnen lassen
    .description = Mod Mallet kann Mod Organizer nicht darum bitten. Entferne die Regeln, die du LOOT für { $plugin } gegeben hast, und sortiere neu.

action-remove-load-after-mo2 = Regel für { $plugin } zurücknehmen
    .description = Mod Mallet kann Mod Organizer nicht darum bitten. Entferne die Regel, die du LOOT gegeben hast, { $plugin } nach { $after } zu laden, und sortiere neu.

## Duelle: alles, worin zwei Mods sich uneins sind.

duel-topic-faces = { $count ->
    [one] 1 Gesicht
   *[other] { $count } Gesichter
}
duel-topic-textures = { $count ->
    [one] 1 Textur
   *[other] { $count } Texturen
}
duel-topic-meshes = { $count ->
    [one] 1 Mesh
   *[other] { $count } Meshes
}
duel-topic-objects = { $count ->
    [one] 1 Objekt
   *[other] { $count } Objekte
}
duel-topic-contained = { $count ->
    [one] 1 enthaltenes Plugin
   *[other] { $count } enthaltene Plugins
}
duel-topic-files = { $count ->
    [one] 1 andere Datei
   *[other] { $count } andere Dateien
}
duel-subject-faces = Gesichter
duel-subject-textures = Texturen
duel-subject-meshes = Meshes
duel-subject-objects = platzierte Objekte
duel-subject-contained = Plugins
duel-subject-files = andere Dateien
duel-suggest-built-on = { $winner } baut auf { $other } auf: Es wurde gemacht, um es zu ändern, und sollte gewinnen.
duel-suggest-specialist = Bei { $winner } dreht sich fast alles um { $subject }, bei { $other } sind sie nur ein kleiner Teil. Der Spezialist kann sein Thema meist besser.
duel-suggest-technical = Hier geht es nicht um Geschmack: Es sind Menütexte, Einstellungen und Skripte, und { $winner } bringt das Plugin mit, zu dem sie gehören, oder wird zuletzt geladen. { $winner } sollte gegen { $other } gewinnen.

## Was die Wahl einer Seite im Spiel bewirkt (ADR 0115).

duel-step-leave-out = Vortex lässt { $count ->
        [one] 1 Datei
       *[other] { $count } Dateien
    } von { $loser } weg und stellt bereit, sodass { $count ->
        [one] die Kopie
       *[other] die Kopien
    } von { $winner } ins Spiel { $count ->
        [one] kommt
       *[other] kommen
    }. Sonst ändert sich nichts an { $loser }. Du findest das, und kannst es zurücknehmen, bei den Dateikonflikten von { $loser } in Vortex.
duel-step-leave-out-mo2 = Öffne in Mod Organizer { $loser } per Doppelklick, geh in den Reiter „Conflicts“ und verstecke dort { $count ->
        [one] die hier genannte Datei
       *[other] die { $count } hier genannten Dateien
    }, damit { $count ->
        [one] die Kopie
       *[other] die Kopien
    } von { $winner } zu sehen { $count ->
        [one] ist
       *[other] sind
    }. Die Reihenfolge der Mods links hilft hier nicht: Eine lose Datei schlägt immer eine Datei in einem Archiv. Hol sie dort wieder hervor, um es rückgängig zu machen.
duel-step-load-after = Vortex bekommt eine Regel, { $plugin } nach { $after } zu laden, und sortiert deine Plugins neu. Was beide mitbringen, kommt dann von { $plugin }: die Dateien in seinen Archiven und seine Änderungen, wo beide Plugins dasselbe ändern. Du findest die Regel, und kannst sie entfernen, in der Plugin-Liste von Vortex.
duel-step-load-after-mo2 = Zieh in der Plugin-Liste von Mod Organizer rechts { $plugin } unter { $after }. Was beide mitbringen, kommt dann von { $plugin }: die Dateien in seinen Archiven und seine Änderungen, wo beide Plugins dasselbe ändern. Sortieren mit LOOT kann das wieder verschieben; gib LOOT dann dieselbe Regel.
duel-pick-wins-already = { $name } gewinnt im Spiel schon. Die Wahl hält deine Entscheidung fest; ändern muss sich nichts.
duel-pick-recorded = Diese Wahl kann Mod Mallet nicht an deinen Mod-Manager weitergeben: Sie wird nur hier festgehalten, und das Spiel zeigt weiter, was die Ladereihenfolge und die Regeln des Mod-Managers sagen.

outcome-applied = Vortex hat die Änderung vorgenommen. Stelle bereit, falls Vortex darum bittet; Mod Mallet scannt danach erneut.
outcome-deploying = Vortex stellt bereit. Mod Mallet prüft erneut, sobald sich der Ordner des Spiels geändert hat.
outcome-installing = Vortex installiert den Patch. Stelle bereit, falls Vortex das nicht von selbst tut; Mod Mallet scannt danach erneut.
outcome-started = Vortex hat den Installer geöffnet. Mach dort weiter und scanne danach erneut.
outcome-link-missing = Dafür braucht es eine kleine Erweiterung in Vortex, die noch nicht installiert ist.
outcome-manager-not-running = Vortex antwortet nicht. Starte Vortex, oder starte es neu, falls die Erweiterung gerade erst installiert wurde, und versuche es noch einmal.
outcome-no-answer = Vortex hat nicht rechtzeitig geantwortet. Prüfe, ob Vortex geöffnet ist und nicht in einem Dialog wartet, und versuche es noch einmal.
outcome-wrong-game = Vortex verwaltet gerade ein anderes Spiel. Stelle Vortex auf dieses Spiel um und versuche es noch einmal.
outcome-unknown-mod = Vortex kennt diese Mod nicht mehr. Scanne erneut.
outcome-archive-missing = Vortex hat das Archiv nicht mehr, aus dem diese Mod installiert wurde. Lade die Mod zuerst in Vortex erneut herunter.
outcome-unsupported = Die Erweiterung, die in Vortex läuft, ist für diese Anfrage zu alt, deshalb ist nichts geschehen. Aktualisiere die Erweiterung und starte Vortex neu, dann versuche es noch einmal.
outcome-failed = Das hat nicht geklappt: { $detail }
outcome-by-hand = Mod Organizer lässt sich nicht von außen bitten. Nimm die Änderung dort wie beschrieben vor und prüfe dann noch einmal.
outcome-by-hand-patch = Mod Mallet hat den Patch nach { $detail } geschrieben. Installiere ihn in Mod Organizer als neue Mod aus einem Archiv, hake die neue Mod an und prüfe dann noch einmal.

link-ready = Die Vortex-Erweiterung ist installiert und Vortex antwortet.
link-not-running = Die Vortex-Erweiterung ist installiert, aber Vortex antwortet nicht. Starte Vortex, oder starte es neu, falls die Erweiterung gerade erst installiert wurde.
link-restart-needed = In Vortex läuft noch eine ältere Fassung der Erweiterung. Starte Vortex neu, damit die neue geladen wird.
link-missing = Die Vortex-Erweiterung ist nicht installiert.
link-other-version = Vortex antwortet, aber über eine andere Version der Erweiterung als die, die dieses Mod Mallet mitbringt. Installiere die Erweiterung neu, um sie zu ersetzen, und starte Vortex dann neu.
link-explanation = Mod Mallet verändert deine Mods nicht selbst. Damit Vortex das übernehmen kann, legt Mod Mallet eine kleine Erweiterung in Vortex' Plugin-Ordner. Die Erweiterung handelt nur, wenn du in Mod Mallet einen Knopf drückst, und tut dann dasselbe wie Vortex' eigener Menüeintrag.
link-installed = Die Erweiterung wurde nach { $path } installiert. Starte Vortex neu, damit sie geladen wird.

## Der Werkzeugkasten: was das Setup neben den Mods braucht.

tool-vortex-name = Vortex
tool-vortex-purpose = Der Mod-Manager. Mod Mallet liest, welche Mod welche Datei mitgebracht hat, und überlässt jede Änderung Vortex.
tool-mallet-link-name = Mod-Mallet-Verbindung in Vortex
tool-mallet-link-purpose = Eine kleine Vortex-Erweiterung. Über sie können die Knöpfe in Mod Mallet Vortex bitten, eine Mod neu zu installieren oder einen Patch zu installieren.
tool-skse-name = Skyrim Script Extender (SKSE)
tool-skse-purpose = Erlaubt Mods, dem Spiel Programmcode hinzuzufügen. Braucht eine Fassung genau für deine Spielversion; Steam-Updates legen ihn lahm, bis SKSE nachzieht.
tool-address-library-name = Address Library for SKSE Plugins
tool-address-library-purpose = Sagt SKSE-Plugins, wo in deiner Spielversion was liegt, damit sie kleine Spielupdates überstehen. Die meisten SKSE-Plugins brauchen sie.
tool-extender-plugins-name = Script-Extender-Plugins
tool-extender-plugins-purpose = Die Plugins (DLL-Dateien), die deine Mods über den Script Extender mitbringen, und wie viele davon jetzt zur Spielversion passen. Eines, das nicht passt, wird beim Start des Spiels abgeschaltet; die Aufgabenliste sagt, welches und was zu tun ist.
tool-papyrus-util-name = PapyrusUtil
tool-papyrus-util-purpose = Eine Bibliothek, mit der die Skripte vieler Mods Daten speichern und nachschlagen. Mods, die sie brauchen, funktionieren nicht mehr, wenn sie nicht zur Spielversion passt.
tool-papyrus-extender-name = powerofthree's Papyrus Extender
tool-papyrus-extender-purpose = Eine Bibliothek, die den Skripten von Mods viele weitere Funktionen gibt. Viele Mods brauchen sie und funktionieren nicht mehr, wenn sie nicht zur Spielversion passt.
tool-jcontainers-name = JContainers
tool-jcontainers-purpose = Eine Bibliothek, mit der die Skripte von Mods Listen und Tabellen von Daten führen. Mods, die sie brauchen, funktionieren nicht mehr, wenn sie nicht zur Spielversion passt.
tool-vc-runtime-name = Microsoft Visual C++ Redistributable
tool-vc-runtime-purpose = Ein Windows-Baustein, mit dem fast jedes Script-Extender-Plugin gebaut ist. Ohne ihn laden diese Plugins nicht.
tool-base-object-swapper-name = Base Object Swapper
tool-base-object-swapper-purpose = Ein SKSE-Plugin, das Objekte austauscht, während das Spiel läuft. Die Patches von Mod Mallet blenden damit kollidierende Objekte aus.
tool-creation-kit-name = Creation Kit
tool-creation-kit-purpose = Bethesdas Editor. Mod Mallet repariert die Wege, auf denen Figuren laufen (Navigationsnetze), dort, wo sein eigener Patch etwas versteckt oder verschoben hat oder wo die Wege zweier Mods nicht mehr zusammentreffen, und baut Wege für Dinge, die ein Mod ohne welche aufgestellt hat, Ort für Ort und als Versuch. Für Wege, die er nicht sicher herstellen kann (wo beide Mods dieselbe Stelle geändert haben), um Wege so abzuschließen wie der Editor des Spiels, um einen Ort so anzusehen, wie das Spiel ihn baut, mit seinem Licht, und um eigene Mods zu bauen, brauchst du das Creation Kit. Zum Spielen und für Mod Mallet nicht nötig.
tool-skse-vr-name = Skyrim VR Script Extender (SKSEVR)
tool-skse-vr-purpose = Erlaubt Mods, Skyrim VR Programmcode hinzuzufügen. Braucht eine Fassung genau für deine Spielversion.
tool-skse-classic-name = Skyrim Script Extender (SKSE)
tool-skse-classic-purpose = Erlaubt Mods, dem Skyrim von 2011 Programmcode hinzuzufügen. Das Spiel ändert sich nicht mehr, also passt eine Fassung.
tool-f4se-name = Fallout 4 Script Extender (F4SE)
tool-f4se-purpose = Erlaubt Mods, dem Spiel Programmcode hinzuzufügen. Braucht eine Fassung genau für deine Spielversion; Steam-Updates legen ihn lahm, bis F4SE nachzieht.
tool-f4se-vr-name = Fallout 4 VR Script Extender (F4SEVR)
tool-f4se-vr-purpose = Erlaubt Mods, Fallout 4 VR Programmcode hinzuzufügen. Braucht eine Fassung genau für deine Spielversion.
tool-nvse-name = New Vegas Script Extender (xNVSE)
tool-nvse-purpose = Erlaubt Mods, dem Spiel Programmcode hinzuzufügen. Die meisten größeren Mods für New Vegas brauchen ihn.
tool-fose-name = Fallout Script Extender (FOSE)
tool-fose-purpose = Erlaubt Mods, Fallout 3 Programmcode hinzuzufügen. Viele größere Mods brauchen ihn.
tool-obse-name = Oblivion Script Extender (OBSE)
tool-obse-purpose = Erlaubt Mods, Oblivion Programmcode hinzuzufügen. Viele größere Mods brauchen ihn.
tool-obse64-name = Oblivion Remastered Script Extender (OBSE64)
tool-obse64-purpose = Erlaubt Mods, dem alten Spiel in Oblivion Remastered Programmcode hinzuzufügen. Läuft nur mit der Steam-Version und braucht eine Version, die genau zu deiner Spielversion passt.
tool-ue4ss-name = UE4SS
tool-ue4ss-purpose = Lädt Mods für die Unreal-Engine-Seite von Oblivion Remastered: die im Ordner LogicMods und Mods mit Skripten. Mods, die nur Bilder oder Modelle ersetzen, brauchen es nicht.
tool-address-library-vr-name = VR Address Library for SKSEVR
tool-address-library-vr-purpose = Sagt Plugins, die für Skyrim Special Edition gebaut sind, wo in Skyrim VR was liegt, damit viele von ihnen auch dort laufen.
tool-address-library-f4se-name = Address Library for F4SE Plugins
tool-address-library-f4se-purpose = Sagt F4SE-Plugins, wo in deiner Spielversion was liegt, damit sie kleine Spielupdates überstehen. Die meisten F4SE-Plugins brauchen sie.
tool-geck-name = G.E.C.K.
tool-geck-purpose = Bethesdas Editor für Fallout 3 und New Vegas. Du brauchst ihn, um die Wege zu reparieren, auf denen Figuren laufen (Navigationsnetze), um einen Ort mit seinem Licht anzusehen und um eigene Mods zu bauen. Zum Spielen und für Mod Mallet nicht nötig.
tool-construction-set-name = Construction Set
tool-construction-set-purpose = Bethesdas Editor für Oblivion. Du brauchst ihn, um einen Ort mit seinem Licht anzusehen und um eigene Mods zu bauen. Zum Spielen und für Mod Mallet nicht nötig.
tool-loot-name = LOOT
tool-loot-purpose = Sortiert Plugins und führt eine Liste bekannter Probleme mit ihnen. Vortex hat LOOT eingebaut und hält diese Liste aktuell; Mod Mallet liest sie, um deine Plugins zu prüfen. Ohne Vortex leistet LOOT als eigenes Programm dasselbe.
tool-seven-zip-name = 7-Zip
tool-seven-zip-purpose = Öffnet Mod-Archive. Mod Mallet liest damit die Installer deiner Mods; Vortex bringt eines mit.
tool-xedit-name = xEdit (SSEEdit)
tool-xedit-purpose = Schaut in Plugins hinein und kann sie reparieren. Die geführten Varianten säubern ein Plugin von Überresten, die das Spiel abstürzen lassen, oder bauen einen Patch, mit dem zwei Mods zusammenarbeiten. Starte es über Vortex' Übersicht, damit es deine Mods sieht.
tool-xedit-clean-name = xEdit Quick Auto Clean
tool-xedit-clean-purpose = Säubert ein Plugin mit wenigen Klicks von Überresten, die das Spiel abstürzen lassen können. Mod Mallet weist darauf hin, wenn LOOT sagt, dass ein Plugin gesäubert werden muss. Starte es über Vortex' Übersicht, damit es deine Mods sieht.
tool-wrye-bash-name = Wrye Bash
tool-wrye-bash-purpose = Fasst die kleinen Änderungen vieler Mods in einem Plugin zusammen (ein Bashed Patch), damit sie zusammenspielen und du unter der Plugin-Grenze bleibst.
tool-fnis-name = Fores New Idles in Skyrim (FNIS)
tool-fnis-purpose = Macht dem Spiel die neuen Animationen bekannt, die Mods mitbringen, etwa neue Geh- oder Kampfstile. Es muss nach dem Hinzufügen oder Entfernen solcher Mods erneut laufen, sonst stehen die Figuren steif da.
tool-bodyslide-name = BodySlide
tool-bodyslide-purpose = Baut die Körper und Kleidung von Mods, die in mehreren Formen kommen, nach deinem Geschmack. Das Ergebnis entsteht bei jeder Änderung neu.
tool-mod-mallet-tool-name = Mod Mallet
tool-mod-mallet-tool-purpose = Lässt dich Mod Mallet über Vortex' Übersicht starten, neben deinen anderen Werkzeugen. Vortex ändert seine Liste nur, wenn du hier den Knopf drückst.
tool-vortex-tool-purpose = Ein Programm, das Vortex unter deinen Werkzeugen aufführt. Mod Mallet weiß nicht, wofür es gut ist; starte es über Vortex' Übersicht.

tool-state-ready = Bereit
tool-state-missing = Fehlt
tool-state-outdated = Braucht ein Update
tool-state-stopped = Läuft nicht
tool-reason-files-older = Die in Vortex installierten Dateien ({ $installed }) sind älter als die, die Mod Mallet mitbringt. Aktualisiere die Erweiterung und starte Vortex neu.
tool-reason-files-newer = Die in Vortex installierten Dateien ({ $installed }) sind neuer als die, die Mod Mallet mitbringt. Aktualisiere Mod Mallet oder installiere die Erweiterung passend dazu neu.
tool-reason-files-differ = Die in Vortex installierten Dateien ({ $installed }) sind nicht die, die Mod Mallet mitbringt, auch wenn die Version gleich aussieht. Aktualisiere die Erweiterung, damit sie übereinstimmen.
tool-reason-restart-needed = Vortex führt noch Version { $running } der Verbindung aus, installiert ist aber Version { $installed }. Starte Vortex neu, um sie zu nutzen.
tool-need-required = Nötig
tool-need-recommended = Empfohlen
tool-need-optional = Optional
tool-provided-by = In { $tool } eingebaut

## Ein Bericht zum Weitergeben, in einem Forenbeitrag oder einem Fehlerbericht (ADR 0091).

share-title = Mod-Mallet-Bericht
share-removed = Dein Benutzername, der Name deines Computers und die Ordner deines Benutzerkontos und deines Setups sind durch Platzhalter wie %USERPROFILE% und <game> ersetzt; Mods, Plugins und Befunde sind unverändert.
share-manager =
    Mod-Manager: { $manager ->
        [vortex] Vortex
        [mo2] Mod Organizer 2
       *[other] { $manager }
    }
share-placeholders = Platzhalter
share-placeholder-game = der Ordner, in dem das Spiel installiert ist
share-placeholder-staging = der Ordner, in dem der Mod-Manager die installierten Mods aufbewahrt
share-placeholder-instance = der Ordner der Mod-Organizer-2-Instanz
share-placeholder-downloads = der Ordner der heruntergeladenen Mod-Archive
share-placeholder-documents = der Dokumente-Ordner, in dem das Spiel Spielstände und Protokolle ablegt
share-placeholder-local-app-data = die lokalen Anwendungsdaten des Benutzerkontos
share-placeholder-app-data = die servergespeicherten Anwendungsdaten des Benutzerkontos (Roaming)
share-placeholder-user-profile = der Ordner des Benutzerkontos
share-placeholder-user = ein Benutzername
share-placeholder-machine = der Name des Computers
share-placeholder-profile = ein Profil des Mod-Managers
share-places = Gelesene Orte
share-problems = Fehler und Warnungen
share-notes = Hinweise
share-load-order =
    Ladereihenfolge ({ $count ->
        [one] 1 Plugin
       *[other] { $count } Plugins
    })
