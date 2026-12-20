### Texte für jede Befundart aus `mallet-core/src/kinds.rs`.
###
### Die Regeln stehen in `locales/en/findings.ftl`. Englisch ist die
### Ausgangssprache: Dort kommt eine neue Befundart zuerst hinein.

extender-plugin-incompatible = Script-Extender-Plugin passt nicht zur Spielversion
    .headline = { $gameVersion ->
        [unknown] { $file } passt nicht zu deiner Spielversion
       *[other] { $file } passt nicht zur Spielversion { $gameVersion }
    }
    .summary = { $gameVersion ->
        [unknown] { $file } wurde abgeschaltet, weil es nicht für deine Spielversion gebaut ist.
       *[other] { $file } wurde abgeschaltet, weil es nicht für die Spielversion { $gameVersion } gebaut ist.
    }
    .explanation = Der Script Extender lädt native Plugins (DLL-Dateien), mit denen Mods Funktionen nachrüsten, die das Spiel allein nicht bietet. Jedes Plugin gibt an, welche Spielversionen es unterstützt. Dieses unterstützt deine Version nicht, deshalb hat der Script Extender es nicht geladen. Das Spiel startet trotzdem, aber alles, was das Plugin bereitstellt, fehlt. Andere Mods, die darauf aufbauen, können sich falsch verhalten.
    .remedy = Sieh auf der Seite der Mod nach, ob es eine Version für deine Spielversion gibt, und installiere sie. Gibt es noch keine, deaktiviere die Mod, bis sie aktualisiert wurde.

extender-plugin-not-loaded = Script-Extender-Plugin wurde nicht geladen
    .headline = { $file } wurde nicht geladen
    .summary = { $file } wurde nicht geladen. Der Script Extender meldet: { $reason }
    .explanation = Der Script Extender wollte dieses native Plugin (eine DLL-Datei) laden und hat abgebrochen. Das Spiel startet trotzdem, aber alles, was das Plugin bereitstellt, fehlt. Der Grund ist wörtlich aus dem Protokoll des Script Extenders übernommen. Häufige Ursachen sind ein Plugin für eine andere Spielversion, eine fehlende Voraussetzung wie die Address Library oder ein beschädigter Download.
    .remedy = Prüfe, ob die Voraussetzungen der Mod installiert sind und ob die Mod zu deiner Spielversion passt, und installiere sie dann neu. Hilft das nicht, deaktiviere die Mod und melde dem Autor den zitierten Grund.

extender-plugin-no-version-data = Datei im Plugin-Ordner ist kein Script-Extender-Plugin
    .headline = { $file } ist kein Script-Extender-Plugin
    .summary = { $file } liegt im Plugin-Ordner des Script Extenders, gibt sich aber nicht als Plugin zu erkennen und wurde übersprungen.
    .explanation = Manche Mods liefern neben ihrem Plugin Hilfsbibliotheken mit. Der Script Extender prüft jede DLL in seinem Plugin-Ordner und überspringt alle ohne Plugin-Angaben. Das ist harmlos. Ein Problem ist es nur, wenn die Datei eigentlich ein Plugin sein sollte: Dann ist sie beschädigt oder für ein anderes Spiel gebaut.
    .remedy = Nichts zu tun, wenn die Datei eine Hilfsbibliothek einer deiner Mods ist. Sollte sie ein Plugin sein, installiere die zugehörige Mod neu.

versions-extender-lacks-game = Der Script Extender unterstützt diese Spielversion noch nicht
    .headline = { $extender } { $extenderVersion } unterstützt die Spielversion { $gameVersion } noch nicht
    .summary = Das Spiel hat jetzt die Version { $gameVersion }, und der installierte { $extender } { $extenderVersion } reicht nur bis { $newest }. Über { $extender } gestartet läuft das Spiel nicht, und keines seiner { $plugins } Plugins wird geladen. Seine Autoren bringen nach einem Update des Spiels meist innerhalb weniger Tage eine passende Version; du kannst das Spiel auch auf { $newest } zurücksetzen.
    .explanation = Der Script Extender muss genau zur Version des Spiels passen: Er bringt für jede unterstützte Spielversion eine eigene Datei mit. Wenn Steam das Spiel aktualisiert, veröffentlichen seine Autoren meist innerhalb von einem bis wenigen Tagen eine neue Version. Bis dahin startet das Spiel nur ohne ihn, und dann fehlt alles, was Mods über ihn nachrüsten: Menüs, Anpassungen, Fehlerbehebungen und neue Funktionen.
    .remedy = Warte auf den neuen Script Extender und installiere ihn von seiner Seite; das dauert meist Tage, nicht Wochen. Bis dahin kannst du ohne die Mods spielen, die ihn brauchen. Willst du jetzt mit ihnen spielen, setze das Spiel auf die neueste Version zurück, die der Script Extender unterstützt: Bietet Steam diese Version in den Eigenschaften des Spiels unter Betas an, wähle sie dort; sonst erledigt das ein Downgrade-Patcher von Nexus Mods. Damit Steam das Spiel nicht überraschend aktualisiert, stelle bei Updates „Dieses Spiel nur beim Starten aktualisieren“ ein und starte das Spiel über den Loader des Script Extenders.

versions-address-library-lacks-game = Die Address Library hat keine Datei für diese Spielversion
    .headline = Die Address Library hat keine Datei für die Spielversion { $gameVersion }
    .summary =
        { $count ->
            [one] 1 Script-Extender-Plugin findet seinen Weg ins Spiel über die Address Library
           *[other] { $count } Script-Extender-Plugins finden ihren Weg ins Spiel über die Address Library
        }, die noch keine Datei für die Spielversion { $gameVersion } hat: { $examples }. Sie brechen beim Start des Spiels mit einer Fehlermeldung ab oder funktionieren nicht. Ihr Autor ergänzt die Datei meist wenige Tage nach einem Update des Spiels.
    .explanation = Die meisten Script-Extender-Plugins enthalten die Stellen im Code des Spiels, die sie ändern, nicht selbst. Sie schlagen sie in der Address Library nach, einer Mod mit einer Datei je Spielversion. Deshalb funktionieren diese Plugins nach einem Update des Spiels weiter, ohne neu gebaut zu werden: Nur die Address Library braucht eine neue Datei, und die veröffentlicht ihr Autor meist wenige Tage nach einem Update.
    .remedy = Aktualisiere die Address Library for SKSE Plugins von Nexus Mods, sobald sie eine Datei für deine Spielversion hat; das dauert meist Tage, nicht Wochen. Bis dahin setze das Spiel über die Betas von Steam oder einen Downgrade-Patcher zurück, oder spiele ohne diese Plugins.

versions-address-library-missing = Die Address Library ist nicht installiert
    .headline =
        Die Address Library ist nicht installiert, und { $count ->
            [one] 1 Plugin braucht sie
           *[other] { $count } Plugins brauchen sie
        }
    .summary =
        { $count ->
            [one] 1 Script-Extender-Plugin findet seinen Weg ins Spiel über die Address Library
           *[other] { $count } Script-Extender-Plugins finden ihren Weg ins Spiel über die Address Library
        }, die nicht installiert ist: { $examples }. Sie brechen beim Start des Spiels mit einer Fehlermeldung ab oder funktionieren nicht.
    .explanation = Die meisten Script-Extender-Plugins enthalten die Stellen im Code des Spiels, die sie ändern, nicht selbst. Sie schlagen sie in der Address Library nach, einer Mod mit einer Datei je Spielversion. Ohne sie finden diese Plugins ihren Weg ins Spiel nicht.
    .remedy = Installiere die Address Library for SKSE Plugins von Nexus Mods (die Datei „All in one“) mit deinem Mod-Manager.

versions-plugin-wrong-game = Script-Extender-Plugin ist für eine andere Spielversion gebaut
    .headline = { $file } ist für die Spielversion { $builtFor } gebaut, nicht für { $gameVersion }
    .summary =
        { $file } nennt nur die Spielversion { $builtFor }, und das Spiel hat jetzt die Version { $gameVersion }. { $confirmed ->
            [yes] Der Script Extender hat es beim letzten Spielstart abgeschaltet.
           *[other] Der Script Extender wird es beim Start des Spiels abschalten.
        } { $updateKnown ->
            [yes] Dein Mod-Manager kennt eine neuere Version der Mod, { $update }: Installiere sie zuerst, vielleicht passt sie schon.
           *[other] Meist veröffentlicht der Autor innerhalb weniger Tage eine neu gebaute Version.
        }
    .explanation = Dieses Plugin enthält die Stellen im Code des Spiels, die es ändert, genau für die Versionen, die es nennt. Nach einem Update des Spiels funktioniert es deshalb erst wieder, wenn sein Autor es neu baut. Bei beliebten Mods kommt das meist wenige Tage nach dem Update. Das Spiel startet trotzdem, aber alles, was das Plugin bereitstellt, fehlt, und Mods, die darauf aufbauen, können sich falsch verhalten.
    .remedy = Sieh auf der Seite der Mod nach einer Version für deine Spielversion und installiere sie; meist kommt sie innerhalb weniger Tage. Bis dahin schalte die Mod ab, damit nichts auf eine halbe Mod baut, oder setze das Spiel auf die Version zurück, für die das Plugin gebaut ist: über die Betas von Steam in den Eigenschaften des Spiels, wenn Steam diese Version anbietet, oder mit einem Downgrade-Patcher von Nexus Mods.

versions-plugin-needs-newer-game = Script-Extender-Plugin braucht eine neuere Spielversion
    .headline = { $file } ist für die Spielversion { $builtFor } gebaut, neuer als { $gameVersion }
    .summary =
        { $file } nennt nur die Spielversion { $builtFor }, und das Spiel hat die Version { $gameVersion }. { $confirmed ->
            [yes] Der Script Extender hat es beim letzten Spielstart abgeschaltet.
           *[other] Der Script Extender wird es beim Start des Spiels abschalten.
        } Seine Mod wurde wohl für ein Update des Spiels aktualisiert, das du noch nicht hast.
    .explanation = Mod-Autoren bringen ihre Plugins für jede neue Spielversion heraus und lassen ältere manchmal fallen. Ein Plugin für eine neuere Spielversion als deine wird nicht geladen. Das Spiel startet trotzdem, aber alles, was das Plugin bereitstellt, fehlt, und Mods, die darauf aufbauen, können sich falsch verhalten.
    .remedy = Aktualisiere das Spiel über Steam, oder installiere wieder die vorige Version der Mod, die für deine Spielversion gemacht ist. Ältere Dateien einer Mod stehen auf ihrer Seite unter Files, oft als „Old files“.

versions-plugin-before-anniversary = Script-Extender-Plugin ist für das Spiel vor Version 1.6 gemacht
    .headline = { $file } ist für das Spiel vor Version 1.6 gemacht
    .summary =
        { $file } funktioniert nur mit dem Spiel vor dem Anniversary-Update von 2021 (Version 1.5.97 und älter). Der Script Extender für die Spielversion { $gameVersion } lädt es nicht. { $updateKnown ->
            [yes] Dein Mod-Manager kennt eine neuere Version der Mod, { $update }, die vielleicht für das neuere Spiel gemacht ist.
           *[other] Ein Neubau reicht hier nicht: Die Mod braucht eine echte Änderung durch ihren Autor.
        }
    .explanation = Seit der Spielversion 1.6 beschreiben sich Script-Extender-Plugins auf eine neue Art, und der Script Extender lädt keine Plugins mehr, die das nicht tun. Ein Neubau reicht hier nicht: Der Autor der Mod muss das Plugin für das neue Spiel ändern, und viele alte Mods wurden nie geändert. Das Spiel startet trotzdem, aber alles, was das Plugin bereitstellt, fehlt.
    .remedy = Sieh auf der Seite der Mod nach einer Version für die Anniversary Edition (oft „AE“ oder „1.6.x“ genannt) oder nach einer neueren Mod, die dasselbe tut. Gibt es keine, schalte die Mod ab. Für sie auf die Spielversion 1.5.97 zurückzugehen geht mit einem Downgrade-Patcher, aber dann funktionieren stattdessen viele neuere Plugins nicht mehr.

versions-plugin-needs-newer-extender = Script-Extender-Plugin braucht einen neueren Script Extender
    .headline = { $file } braucht Script Extender { $required } oder neuer
    .summary = { $file } verlangt mindestens den Script Extender in Version { $required }, installiert ist { $extenderVersion }. Der Script Extender lädt es nicht.
    .explanation = Plugins können auf etwas angewiesen sein, das der Script Extender erst ab einer bestimmten Version bietet, und sagen das. Den Script Extender zu aktualisieren ist unbedenklich, solange die neue Version deine Spielversion unterstützt.
    .remedy = Installiere den neuesten Script Extender für deine Spielversion von seiner Seite. Seine Dateien gehören in den Ordner des Spiels, neben das Programm des Spiels.

versions-master-updated = Ein Plugin baut auf einer Mod auf, die darunter aktualisiert wurde
    .headline =
        { $plugin }: { $count ->
            [one] ein Plugin, auf dem es aufbaut, wurde aktualisiert
           *[other] { $count } Plugins, auf denen es aufbaut, wurden aktualisiert
        }
    .summary = Seit deinem letzten Scan wurde die Mod dessen, worauf { $plugin } aufbaut, aktualisiert, { $mod } aber nicht: { $masters }.
    .explanation = Ein Patch oder eine Erweiterung ist für die Plugins gemacht, auf denen sie aufbaut, so wie sie damals waren. Nach deren Update lädt sie meist weiter, kann aber Änderungen des Updates rückgängig machen oder auf Dinge zeigen, die es nicht mehr gibt. Viele Autoren schreiben auf ihre Seite, für welche Version der anderen Mod ihr Patch gemacht ist. Das ist nur ein Hinweis: Oft ist alles in Ordnung.
    .remedy = Sieh auf der Seite des Patches nach, für welche Version der anderen Mod er gemacht ist und ob es einen neueren Patch gibt. Bringt das Update einen eigenen Patch mit, schalte den alten ab.

versions-loot-warning = LOOT warnt vor den Versionen in deinem Setup
    .headline =
        LOOT hat { $count ->
            [one] eine Warnung
           *[other] { $count } Warnungen
        } zu Versionen
    .summary = LOOT sagt, in seinen eigenen Worten: { $messages }
    .explanation = LOOT, das Werkzeug, das Plugins sortiert, weiß auch, welche Versionen des Spiels und seines Script Extenders aktuell sind und welche zusammenpassen. Mod Mallet zitiert seine Warnungen so, wie LOOT sie schreibt, auf Englisch, und nur die, deren Bedingungen für dein Setup gelten.
    .remedy = Lies die Meldung und folge ihr: Meist bittet sie, den Script Extender oder das Spiel zu aktualisieren.


plugins-master-missing = Ein Plugin baut auf einem Plugin auf, das nicht installiert ist
    .headline =
        { $plugin }: { $count ->
            [one] 1 benötigtes Plugin fehlt
           *[other] { $count } benötigte Plugins fehlen
        }
    .summary =
        { $plugin } baut auf { $count ->
            [one] einem Plugin auf, das nicht installiert ist
           *[other] { $count } Plugins auf, die nicht installiert sind
        }: { $masters }. { $wayOut ->
            [reinstall] Es kam mit einer Option des Installers von { $wayOutMod } ({ $options }). Wird { $wayOutMod } ohne diese Option neu installiert, fällt es weg, und deine übrigen Entscheidungen bleiben.
            [patch-mod] { $wayOutMod } ist nur ein Patch für das, was fehlt: Jedes seiner Plugins braucht es. Schaltest du { $wayOutMod } ab, geht sonst nichts verloren.
            [plugin] Schaltest du nur dieses Plugin ab, bleibt der Rest seiner Mod.
           *[other] {""}
        }
    .explanation = Ein Plugin kann auf anderen Plugins aufbauen, seinen Mastern, und nennt sie in seiner Datei. Das Spiel lädt die Master zuerst. Fehlt einer davon, schließt sich das Spiel beim Start ohne Meldung, meist direkt nach dem Logo. Das passiert typischerweise, wenn ein Patch für zwei Mods installiert ist, eine der beiden aber nicht, oder wenn eine Mod entfernt wurde und ihre Patches geblieben sind.
    .remedy = Hast du die Mod mit Absicht entfernt, nimm auch ihre Patches heraus. Mod Mallet bietet zuerst den Weg an, der zu diesem Plugin passt: die Mod, deren Installer den Patch eingebracht hat, ohne den Patch neu installieren; eine Mod abschalten, die nur ein Patch für das Entfernte ist; oder nur dieses Plugin abschalten. Willst du die fehlende Mod zurück, installiere sie wieder oder schalte sie in deinem Mod-Manager ein.

plugins-generated-outdated = Ein erzeugtes Plugin ist älter als die Ladereihenfolge
    .headline = { $plugin } wurde für eine ältere Ladereihenfolge erzeugt
    .summary =
        { $tool } hat { $plugin } erzeugt, bevor sich die Ladereihenfolge geändert hat. { $count ->
            [one] Ein Plugin, aus dem es erzeugt wurde, lädt jetzt
           *[other] { $count } Plugins, aus denen es erzeugt wurde, laden jetzt
        } an einer anderen Stelle: { $examples }.
    .explanation = Manche Werkzeuge schauen sich alle deine Plugins an und schreiben aus dem, was sie finden, ein eigenes Plugin: DynDOLOD für die Fernsicht, Synthesis und Wrye Bash für Patches, die die Änderungen vieler Mods zusammenführen. So ein Plugin ist eine Momentaufnahme. Ändert sich danach die Ladereihenfolge, weil eine Mod dazukam, entfernt oder neu sortiert wurde, enthält die Momentaufnahme noch den alten Stand. Objekte in der Ferne passen dann womöglich nicht zu dem, was du aus der Nähe siehst, und Änderungen neu sortierter Mods können verloren gehen.
    .remedy = Lass das Werkzeug, das das Plugin erzeugt hat, noch einmal laufen und ersetze seine alte Ausgabe durch die neue. Hältst du die Ausgabe als Mod in deinem Mod-Manager, installiere die neue Ausgabe in dieselbe Mod.

plugins-requirement-missing = Ein Plugin braucht eine Datei, die im Spiel fehlt
    .headline =
        { $plugin }: { $count ->
            [one] 1 benötigte Datei fehlt
           *[other] { $count } benötigte Dateien fehlen
        }
    .summary =
        Laut LOOT braucht { $plugin } { $count ->
            [one] eine Datei, die in deinem Spiel fehlt oder nicht eingeschaltet ist
           *[other] { $count } Dateien, die in deinem Spiel fehlen oder nicht eingeschaltet sind
        }: { $files }.
    .explanation = LOOT, das Werkzeug, das Plugins sortiert, führt eine Liste darüber, was Tausende Plugins brauchen und womit sie nicht zusammen funktionieren. Mod-Manager wie Vortex laden diese Liste von selbst herunter. Viele Mods funktionieren nur zusammen mit einer anderen Mod, oft einem Script-Extender-Plugin oder einer Bibliothek wie PapyrusUtil. Fehlt sie, tun Teile der Mod nichts, ihre Skripte schlagen fehl, oder das Spiel schließt sich, sobald es das fehlende Stück braucht.
    .remedy = Installiere die Mod, die die fehlende Datei mitbringt; auf der Seite der Mod steht, was sie braucht. Ist die fehlende Datei ein installiertes Plugin, schalte es in deinem Mod-Manager ein. Willst du die andere Mod nicht, deaktiviere die Mod, zu der dieses Plugin gehört.

plugins-incompatible = Zwei Mods funktionieren nicht zusammen
    .headline = { $plugin } funktioniert nicht zusammen mit { $other }
    .summary = Laut LOOT kann { $plugin } nicht zusammen mit { $other } benutzt werden, und beide sind in deinem Spiel.
    .explanation = Manche Mods ändern dasselbe auf eine Art, die sich gegenseitig ausschließt: zwei Fassungen derselben Fehlerkorrektur, zwei Überarbeitungen desselben Teils des Spiels oder eine alte Mod, deren Arbeit eine neuere schon enthält. LOOTs Liste nennt solche Paare. Sind beide installiert, macht die eine die andere rückgängig, Funktionen gehen kaputt oder das Spiel wird instabil.
    .remedy = Entscheide, welche der beiden du willst, und deaktiviere die andere in deinem Mod-Manager. Ersetzt die eine die andere, behalte die neuere. Auf den Seiten der Mods steht oft, welche du wählen solltest.

plugins-needs-cleaning = Ein Plugin löscht Dinge, auf die das Spiel und andere Mods angewiesen sind
    .headline = { $plugin } sollte bereinigt werden
    .summary = LOOT kennt genau diese Fassung von { $plugin }. Mit { $utility } gezählt: gelöschte Objekte: { $deleted }, gelöschte Navigationsnetze: { $navmeshes }, unveränderte Kopien von Einträgen: { $identical }.
    .explanation = Manche Plugins löschen Objekte des Spiels, statt sie auszuschalten, ein Überbleibsel davon, wie sie gebaut wurden. Verweist eine andere Mod oder ein Skript des Spiels auf ein gelöschtes Objekt, kann das Spiel abstürzen. Am schwersten wiegen gelöschte Navigationsnetze, die Wege, auf denen Figuren laufen: Sie können das Spiel abstürzen lassen und lassen sich nicht automatisch reparieren. LOOTs Liste hält fest, welche veröffentlichten Fassungen eines Plugins solche Löschungen enthalten. Sie erkennt eine Fassung an der Prüfsumme der Datei, es geht also genau um deine Datei.
    .remedy = Installiere eine neuere Fassung der Mod, wenn es eine gibt. Sonst lässt sich das Plugin mit „Quick Auto Clean“ von SSEEdit bereinigen, das gelöschte Objekte stattdessen ausschaltet; die Anleitungen von LOOT und SSEEdit erklären die Schritte. Lege vorher eine Kopie des Plugins an. Mit Vortex bereinigst du die Datei im Ordner der Mod in Vortex' Staging-Ordner, damit die bereinigte Datei bleibt. Gelöschte Navigationsnetze lassen sich nicht automatisch entfernen: Gibt es welche, such auf der Seite der Mod nach einer korrigierten Fassung oder einem Patch.

plugins-identical-records = Ein Plugin enthält unveränderte Kopien von Einträgen
    .headline =
        { $plugin } enthält { $count ->
            [one] 1 unveränderte Kopie
           *[other] { $count } unveränderte Kopien
        } von Einträgen des Spiels
    .summary =
        LOOT kennt genau diese Fassung von { $plugin }: Mit { $utility } gezählt enthält sie { $count ->
            [one] 1 Eintrag
           *[other] { $count } Einträge
        }, unverändert kopiert aus einem Plugin, auf dem sie aufbaut.
    .explanation = Ein Eintrag, den ein Plugin unverändert kopiert, bewirkt für sich nichts. Er zählt erst, wenn eine andere Mod, die früher lädt, denselben Eintrag ändert: Die unveränderte Kopie stellt dann still das Original wieder her. Das ist meist harmlos, kann aber die Änderung einer anderen Mod verdecken. LOOTs Liste hält fest, welche veröffentlichten Fassungen eines Plugins solche Kopien enthalten; sie erkennt eine Fassung an der Prüfsumme der Datei.
    .remedy = Meist ist nichts zu tun. Zeigt sich die Änderung einer anderen Mod nicht im Spiel, bereinige dieses Plugin mit „Quick Auto Clean“ von SSEEdit oder lass es vor dieser Mod laden.

plugins-loot-warning = LOOT warnt vor einem Plugin
    .headline = LOOT warnt vor { $plugin }
    .summary = LOOT sagt zu { $plugin }, in eigenen Worten (auf Englisch): { $messages }
    .explanation = LOOT, das Werkzeug, das Plugins sortiert, führt Hinweise zu Tausenden Plugins und zeigt sie, wenn sie auf ein Setup zutreffen: ein fehlender Kompatibilitätspatch, eine Mod, die nicht zusammen mit einer anderen benutzt werden sollte, ein Plugin, das gelöscht werden sollte, weil eine andere Mod es schon enthält. Mod-Manager wie Vortex zeigen diese Hinweise ebenfalls in ihrer Plugin-Liste. Mod Mallet zitiert sie so, wie LOOT sie schreibt, auf Englisch, und nur die, deren Bedingungen für dein Setup gelten.
    .remedy = Lies die Meldung und folge ihr. Ein fehlender Patch liegt meist auf der Seite, die die Meldung nennt, oder wird vom Installer einer der beiden Mods angeboten. Sagt die Meldung, ein Plugin solle gelöscht oder abgeschaltet werden, deaktiviere die Mod, zu der es gehört, in deinem Mod-Manager.

plugins-loot-note = LOOT hat einen Hinweis zu einem Plugin
    .headline =
        LOOT hat { $count ->
            [one] einen Hinweis
           *[other] { $count } Hinweise
        } zu { $plugin }
    .summary = LOOT sagt zu { $plugin }, in eigenen Worten (auf Englisch): { $messages }
    .explanation = LOOT, das Werkzeug, das Plugins sortiert, führt Hinweise zu Tausenden Plugins und zeigt sie, wenn sie auf ein Setup zutreffen: ein Update-Patch, der die Mod korrigiert, eine Patch-Sammlung für sie, lesenswerte Kompatibilitätshinweise oder dass die Mod einen neuen Spielstand braucht. Mod Mallet zitiert sie so, wie LOOT sie schreibt, auf Englisch, und nur die, deren Bedingungen für dein Setup gelten.
    .remedy = Es ist nichts zu tun. Sieh dir den Hinweis an, wenn du an dieser Mod etwas änderst oder sie sich nicht wie erwartet verhält.


npcs-face-mismatch = Charaktere mit dunklen oder unpassenden Gesichtern
    .headline =
        { $winnerPlugin } verändert { $count ->
            [one] 1 Gesicht
           *[other] { $count } Gesichter
        }, die für { $facePlugin } gemacht sind
    .summary =
        { $winnerPlugin } wird nach { $facePlugin } geladen und beschreibt für { $count ->
            [one] 1 Charakter ein anderes Gesicht
           *[other] { $count } Charaktere andere Gesichter
        } als die verwendeten Gesichtsdateien. Diese stammen aus { $faceOrigin ->
            [game] dem Spiel selbst
           *[mod] { $faceMod }
        }. Zum Beispiel: { $examples }.
    .explanation = Das Spiel baut das Gesicht eines Charakters nicht beim Spielen zusammen. Es lädt ein Gesichtsmodell, das vorab aus dem Eintrag des Charakters erzeugt wurde. Beschreibt der Eintrag, der in der Ladereihenfolge gewinnt, ein anderes Gesicht als das, für das dieses Modell erzeugt wurde, zeichnet das Spiel den Kopf in falschen Farben, meist deutlich dunkler als den Körper. Das passiert, wenn eine Mod die Gesichtsdateien liefert und ein später geladenes Plugin einer anderen Mod dieselben Charaktere ändert. Die Prüfung vergleicht die Einträge, wie sie geschrieben sind. Sie kann deshalb auch ein Plugin melden, dessen Änderung im Spiel nicht sichtbar ist.
    .remedy = Willst du das Aussehen der Gesichtsdateien, lade deren Plugin nach dem anderen oder suche einen Kompatibilitäts-Patch für die beiden Mods. Willst du die Charaktere so, wie das andere Plugin sie beschreibt, muss dessen Mod passende Gesichtsdateien mitliefern.

installer-options-now-recommended = Empfohlene Installer-Optionen sind nicht installiert
    .headline =
        { $mod }: { $count ->
            [one] 1 empfohlene Option fehlt
           *[other] { $count } empfohlene Optionen fehlen
        }
    .summary =
        Der Installer von { $mod } würde jetzt { $count ->
            [one] 1 Option ankreuzen, die bei der Installation nicht gewählt wurde
           *[other] { $count } Optionen ankreuzen, die bei der Installation nicht gewählt wurden
        }: { $examples }. Angegeben ist jeweils Schritt › Gruppe › Option.
    .explanation = Viele Mods bringen einen Installer mit, der Patches für andere Mods anbietet und diejenigen ankreuzt, die zu dem passen, was in diesem Moment installiert ist. Der Dialog erscheint nur einmal. Wird eine Mod, die so einen Patch braucht, erst danach installiert, bietet ihn niemand mehr an, und die beiden Mods laufen ungepatcht nebeneinander: Objekte stehen ineinander, Änderungen einer Mod gehen verloren, oder Licht und Texturen passen nicht zusammen. Mod Mallet spielt die Regeln des Installers gegen das aktuelle Setup durch und meldet die Optionen, die er jetzt ankreuzen würde. Eine Option, die du bewusst weggelassen hast, wird ebenfalls gemeldet.
    .remedy = Installiere die Mod in deinem Mod-Manager neu, gehe ihren Installer noch einmal durch und kreuze die oben genannten Optionen an. In Vortex: Mod auswählen und "Reinstall" wählen. Danach bereitstellen und die Plugins sortieren.

installer-options-no-longer-fit = Installer-Optionen passen nicht mehr
    .headline =
        { $mod }: { $count ->
            [0] Patches für eine Mod, die fehlt
            [one] 1 Installer-Option passt nicht mehr
           *[other] { $count } Installer-Optionen passen nicht mehr
        }
    .summary =
        { $count ->
            [0] Der Installer von { $mod } hat von sich aus Patches für eine Mod eingebracht, die nicht mehr aktiv ist.
            [one] 1 im Installer von { $mod } gewählte Option passt nicht mehr: { $examples }.
           *[other] { $count } im Installer von { $mod } gewählte Optionen passen nicht mehr: { $examples }.
        } { $needCount ->
            [0] {""}
            [one] Sie war für { $needs } gedacht, das nicht aktiv ist.
           *[other] Sie waren für { $needs } gedacht, die nicht aktiv sind.
        } { $pluginCount ->
            [0] {""}
            [one] Der Patch, den er eingebracht hat, { $plugins }, hat seinen Master verloren: Mit ihm startet das Spiel nicht.
           *[other] Die Patches, die er eingebracht hat, { $plugins }, haben ihre Master verloren: Mit ihnen startet das Spiel nicht.
        } { $reinstall ->
            [1] { $stuckCount ->
                [0] Eine Neuinstallation von { $mod } lässt sie weg und behält deine übrigen Entscheidungen.
               *[other] Eine Neuinstallation von { $mod } lässt die anderen weg und behält deine übrigen Entscheidungen.
            }
           *[other] {""}
        } { $stuckCount ->
            [0] {""}
            [one] Eine davon lässt sich nicht weglassen: Ihre Gruppe braucht eine Option, und keine andere passt.
           *[other] { $stuckCount } davon lassen sich nicht weglassen: Ihre Gruppen brauchen eine Option, und keine andere passt.
        }
    .explanation = Viele Mods bringen in ihrem Installer Patches für andere Mods mit, als Optionen zum Ankreuzen oder als Dateien, die er von sich aus einbringt, wenn die andere Mod da ist. Wird die andere Mod später entfernt oder abgeschaltet, bleiben diese Patches. Ein Patch, dessen Master fehlt, hält das Spiel beim Start an; einer, der nur die andere Mod erwartet hat, nützt nichts mehr. Mod Mallet spielt die Regeln des Installers gegen das aktuelle Setup durch und nennt die gewählten Optionen, die nicht mehr passen: solche für ein Plugin, das nicht mehr aktiv ist, und solche, die ein Plugin eingebracht haben, dessen Master fehlt. Angegeben ist jeweils Schritt › Gruppe › Option.
    .remedy = Wo diese Meldung eine Neuinstallation anbietet: Vortex öffnet den Installer mit deinen früheren Entscheidungen, die oben genannten Optionen abgewählt. Gehe die Seiten durch und schließe ab. In einem anderen Mod-Manager oder ohne die Verbindung von Mod Mallet installiere die Mod dort neu und wähle diese Optionen selbst ab. Optionen, die sich nicht weglassen lassen, bleiben angekreuzt: Eine Neuinstallation hilft bei ihnen nicht, und du musst nichts tun, solange das Spiel sich normal verhält.

plugins-contained = Eine Mod steckt schon in einer anderen
    .headline = { $plugin } steckt schon in { $container }
    .summary =
        { $container } stellt { $count } der { $total } Objekte von { $plugin } an dieselben Stellen. { $plugin } ist darin also schon enthalten, und das Spiel zeigt diese Objekte doppelt. { $dependentCount ->
            [0] Kein anderes Plugin baut auf { $pluginFile } auf.
           *[other] Auf { $pluginFile } bauen diese Plugins auf: { $dependents }.
        }
    .explanation = Sammelpakete ("all in one") enthalten oft Mods, die es auch einzeln gibt. Sind beide installiert, stehen ihre Objekte doppelt an derselben Stelle: Oberflächen flimmern, Türen und Behälter können doppelt vorhanden sein. Oft braucht ein Patch die Einzel-Mod als Master. Dann lässt sie sich nicht einfach abschalten, sonst schließt sich das Spiel beim Start.
    .remedy = Baut kein anderes Plugin auf die enthaltene Mod auf, deaktiviere sie in deinem Mod-Manager. Baut ein Patch darauf auf, sieh auf der Seite des Patches nach einer Fassung für das Sammelpaket; viele Patches gibt es einmal für die Einzel-Mod und einmal für das Sammelpaket. Gibt es keine, lass vorerst beides aktiv und nimm die doppelten Objekte in Kauf.

objects-duplicated = Zwei Mods stellen dasselbe Objekt doppelt auf
    .headline =
        { $first } und { $second } stellen { $count ->
            [one] 1 Objekt
           *[other] { $count } Objekte
        } doppelt auf
    .summary =
        { $first } und { $second } stellen { $count ->
            [one] dasselbe Objekt
           *[other] dieselben { $count } Objekte
        } fast an dieselbe Stelle, das Spiel zeigt { $count ->
            [one] es
           *[other] sie
        } also doppelt. Zum Beispiel: { $examples }. Angegeben ist jeweils der Ort: ein Innenraum mit seinem internen Namen, draußen Weltraum und Zelle.
    .explanation = Mods, die dieselbe Stadt oder dieselbe Gegend verändern, fügen oft dieselben Dinge hinzu, etwa einen Zaun, einen Marktstand oder ein Haus, das dem Spiel selbst fehlt. Jede Mod stellt ihre eigene Kopie auf. Das Spiel zeigt beide Kopien an derselben Stelle: Wo sich die Oberflächen treffen, flimmert es, und Türen oder Behälter können doppelt erscheinen. Mod-Manager zeigen das nicht, weil die beiden Mods verschiedene Einträge ändern.
    .remedy = Sieh auf den Seiten beider Mods nach einem Kompatibilitäts-Patch; für bekannte Kombinationen gibt es meist einen. Installiere ihn zu beiden Mods dazu und scanne erneut. Gibt es keinen, entscheide, welche der beiden Mods du für diesen Ort behalten willst, oder nimm die doppelten Objekte in Kauf.

objects-overlapping = Objekte zweier Mods stehen ineinander
    .headline =
        { $first } und { $second }: { $count ->
            [one] 1 Objekt steht
           *[other] { $count } Objekte stehen
        } in einem anderen
    .summary =
        { $first } und { $second } stellen jeweils Objekte ähnlicher Größe an dieselbe Stelle, sodass sie an { $count ->
            [one] 1 Ort
           *[other] { $count } Orten
        } größtenteils ineinander stehen. Zum Beispiel: { $examples }. Angegeben ist jeweils der Ort: ein Innenraum mit seinem internen Namen, draußen Weltraum und Zelle.
    .explanation = Zwei Mods, die denselben Ort verändern, stellen jeweils eigene Gebäude, Bäume oder andere Objekte dorthin, ohne voneinander zu wissen. Wo sie sich treffen, wächst ein Baum durch ein Dach, zwei Häuser verschmelzen zu einem oder ein Weg führt in eine Wand. Wo sich die Modelle beider Objekte lesen lassen, vergleicht Mod Mallet ihre Formen; sonst nur den Kasten um jedes Modell. Ein Objekt mit viel freiem Raum, etwa ein Torbogen, kann dann gemeldet werden, obwohl sichtbar nichts zusammenstößt.
    .remedy = Sieh auf den Seiten beider Mods nach einem Kompatibilitäts-Patch. Gibt es keinen, sieh dir die genannten Orte im Spiel an. Steht dort etwas im Weg, entscheide, welche der beiden Mods du für diesen Ort behalten willst.

objects-touching = Objekte zweier Mods ragen ineinander
    .headline =
        { $first } und { $second }: { $count ->
            [one] 1 Objekt ragt
           *[other] { $count } Objekte ragen
        } in ein anderes
    .summary =
        Objekte von { $first } und von { $second } berühren sich oder ragen ein Stück ineinander, an { $count ->
            [one] 1 Ort
           *[other] { $count } Orten
        }: Ihre Modelle schneiden sich, aber keins steht größtenteils im anderen. Zum Beispiel: { $examples }. Angegeben ist jeweils der Ort: ein Innenraum mit seinem internen Namen, draußen Weltraum und Zelle.
    .explanation = Zwei Mods, die Dinge in dieselbe Gegend stellen, wussten nichts voneinander. So läuft ein Zaun in eine Mauer, ein Karren steht halb in einem Marktstand oder eine Laterne wächst aus einem Dach. Mod Mallet hat die Formen beider Modelle verglichen, nicht nur die Kästen um sie herum. Innerhalb einer Mod sind solche Berührungen meist gewollt, deshalb werden sie nur zwischen Mods gemeldet, die nichts voneinander wissen.
    .remedy = Sieh dir die genannten Orte im Spiel oder auf der Karte an. Oft fällt es nicht auf; wo doch, entscheide, welches Objekt du behalten willst, oder suche nach einem Kompatibilitäts-Patch beider Mods.

doors-stacked = Türen zweier Mods stehen übereinander
    .headline =
        { $first } und { $second }: { $count ->
            [one] 1 Tür steht
           *[other] { $count } Türen stehen
        } auf einer anderen
    .summary =
        { $first } und { $second } setzen jeweils eine Tür an dieselbe Stelle, höchstens ein paar Zentimeter auseinander, an { $count ->
            [one] 1 Ort
           *[other] { $count } Orten
        }. Zum Beispiel: { $examples }. Angegeben ist jeweils der Ort: ein Innenraum mit seinem internen Namen, draußen Weltraum und Zelle.
    .explanation = Viele Mods fügen Türen hinzu, und oft setzt eine zweite Mod ihre eigene Tür dorthin, wo schon die der ersten oder die des Spiels ist: ein Stück davor oder dahinter, weil ihre Wand dicker ist oder ihr Rahmen woanders sitzt. Das Spiel zeigt beide. Eine flackert durch die andere, du öffnest die, die vorne steht, und die führt vielleicht woandershin als die, die du siehst. Die Figuren des Spiels gehen durch die Tür, die ihre Wege nennen, und das kann die andere sein. Eine zweite Tür absichtlich direkt hinter der ersten, etwa ein Windfang mit Innentür, ist selten.
    .remedy = Öffne die Stelle auf der Seite der Kollisionen. Dort stehen die Türen nebeneinander, mit dem, wohin jede führt, und welche Mod Mallet zu behalten vorschlägt: meist die, deren andere Seite zurückführt und durch die Figuren gehen. Wähle „In diese zusammenführen“: Die anderen werden ausgeblendet, und was sie benutzt hat, soll die behaltene Tür benutzen.

doors-merge-refused = Türen, die du zu einer zusammengeführt hast, lassen sich nicht mehr zusammenführen
    .headline =
        { $first } und { $second }: { $count ->
            [one] 1 Zusammenführung von Türen hält
           *[other] { $count } Zusammenführungen von Türen halten
        } nicht mehr
    .summary =
        Du hast Türen von { $first } und { $second } von Hand zu einer zusammengeführt, an { $count ->
            [one] 1 Ort
           *[other] { $count } Orten
        }, und seitdem { $reason ->
            [missing] fehlt eine davon: Ihre Mod wurde entfernt, ausgeschaltet oder geändert
            [unseen] ist eine davon im Spiel nicht mehr zu sehen
            [other-place] hat eine Mod eine davon an einen anderen Ort versetzt
            [far-apart] hat eine Mod eine davon zu weit von der anderen weggerückt, um ein Durchgang zu sein
            [lead-apart] führen sie an verschiedene Orte
            [one-way] führt die eine zur anderen
           *[other] können sie nicht mehr eine Tür sein
        }. Zum Beispiel: { $examples }. Angegeben ist jeweils der Ort: ein Innenraum mit seinem internen Namen, draußen Weltraum und Zelle.
    .explanation = Stehen zwei Türen an derselben Stelle, kann Mod Mallet sie zu einer zusammenführen: Eine wird ausgeblendet, und was zu ihr geführt hat, die Tür auf der anderen Seite und die Wege der Figuren, wird zu der Tür geführt, die bleibt. Eine Zusammenführung von Hand bleibt in den Einstellungen von Mod Mallet und wird bei jedem Scan neu geprüft. Hier lässt der Scan sie nicht mehr zu, meist nach dem Update einer Mod. Die Tür, die sie ausgeblendet hat, ist weiter ausgeblendet, aber nichts führt mehr zur anderen Tür, sodass die Tür auf der anderen Seite und die Wege, die die ausgeblendete Tür benutzt haben, jetzt ins Leere führen können.
    .remedy = Öffne den Eintrag in den Aufgaben und löse die Zusammenführung auf: Beide Türen sind wieder zu sehen, so wie die Mods sie gesetzt haben. Sieh dir dann den Ort in der 3D-Ansicht an; wo die Türen weiter übereinander stehen, bietet der Scan sie wieder als übereinanderstehende Türen an.

navmeshes-door-cut-off = Figuren können Türen einer Mod nicht mehr benutzen
    .headline =
        { $winner } schneidet { $count ->
            [one] 1 Tür
           *[other] { $count } Türen
        } von { $loser } ab
    .summary =
        { $loser } bindet { $count ->
            [one] eine Tür, die Mods hinzufügen,
           *[other] { $count } Türen, die Mods hinzufügen,
        } an die Wege an, auf denen Figuren laufen. { $winner } ersetzt diese Wege durch eine Fassung, die ohne { $loser } erstellt wurde und in der { $count ->
            [one] die Tür nicht angebunden ist
           *[other] die Türen nicht angebunden sind
        }. Zum Beispiel: { $places }. Angegeben ist ein Innenraum mit seinem internen Namen, draußen Weltraum und Zelle.
    .explanation = Das Spiel legt auf den Boden jedes Ortes ein unsichtbares Netz, über das Figuren ihren Weg finden: sein Navigationsnetz. Eine Tür können Figuren nur benutzen, wenn das Netz zu ihr führt. Eine Mod, die ein Haus hinzufügt, bindet das Netz an die Tür des Hauses an. Ersetzt eine spätere Mod dasselbe Netz durch ihre eigene Fassung, ist die Tür nicht mehr angebunden: Begleiter, Wachen und Bewohner bleiben davor stehen oder gehen nie hinein, und Quests, die jemanden hindurchschicken, können hängen bleiben. Nur du kannst sie noch öffnen.
    .remedy = Öffne diese Orte auf der Seite Wege. Wo die spätere Mod dort nur die alten Wege des Spiels mitbringt oder die Tür auf Wegen liegt, die beide Mods teilen, kann Mod Mallet die Tür mit deinem Patch wieder anschließen. Anderswo sieh auf den Seiten beider Mods nach einem Kompatibilitäts-Patch, oder entscheide, welche der beiden Mods du für diese Orte behalten willst. Die Mod mit der Tür später zu laden, verschiebt das Problem nur: Dann gehen die Wege der anderen Mod verloren.

navmeshes-changes-undone = Eine Mod macht rückgängig, wo eine andere Mod Figuren laufen lässt
    .headline =
        { $winner } macht { $count ->
            [one] 1 Laufweg
           *[other] { $count } Laufwege
        } von { $loser } rückgängig
    .summary =
        { $loser } und { $winner } ändern beide, wo Figuren { $count ->
            [one] an einem Ort
           *[other] an { $count } Orten
        } laufen können. Das Spiel verwendet nur die Fassung von { $winner }, die nicht mit { $loser } erstellt wurde. Zum Beispiel: { $places }. Angegeben ist ein Innenraum mit seinem internen Namen, draußen Weltraum und Zelle.
    .explanation = Das Spiel legt auf den Boden jedes Ortes ein unsichtbares Netz, über das Figuren ihren Weg finden: sein Navigationsnetz. Ein Navigationsnetz wird immer als Ganzes ersetzt. Ändern zwei Mods dasselbe, zählt nur die Fassung der späteren Mod. Das kommt zwischen Mods oft vor und fällt meist nicht auf. Wo Mod Mallet den Wegen folgen konnte, erreichen Figuren mit der späteren Fassung jede Tür, jedes Bett und jeden Ort, die sie mit der früheren erreicht haben; höchstens laufen sie etwas anders oder durch eine Ecke eines Gebäudes der früheren Mod.
    .remedy = Nichts zu tun, solange dir an diesen Orten keine Figuren auffallen, die hängen bleiben. Die Seite Wege führt sie unter „Geändert, funktioniert“.

navmeshes-paths-broken = Figuren kommen nicht mehr zu Orten einer Mod
    .headline =
        { $winner } macht { $count ->
            [one] 1 Ort
           *[other] { $count } Orte
        } von { $loser } unerreichbar
    .summary =
        { $loser } und { $winner } ändern beide, wo Figuren laufen können, und das Spiel verwendet nur die Fassung von { $winner }, die ohne { $loser } erstellt wurde. Mod Mallet ist den Wegen mit beiden Fassungen gefolgt: Mit der von { $winner } kommen Figuren nicht mehr zu { $count ->
            [one] einer Tür, einem Bett oder einem Ort
           *[other] { $count } Türen, Betten oder Orten
        }, zu denen sie mit der von { $loser } kamen. Zum Beispiel in: { $places }. Angegeben ist ein Innenraum mit seinem internen Namen, draußen Weltraum und Zelle.
    .explanation = Das Spiel legt auf den Boden jedes Ortes ein unsichtbares Netz, über das Figuren ihren Weg finden: sein Navigationsnetz. Ein Navigationsnetz wird immer als Ganzes ersetzt. Ändern zwei Mods dasselbe, zählt nur die Fassung der späteren Mod. Meist fällt das nicht auf. Hier schon: Eine Tür, die die frühere Mod angebunden hat, führt für Figuren nirgendwohin, der Boden vor einem Bett oder einem Arbeitsplatz fehlt, oder kein Weg führt mehr zu einem Ort. Begleiter, Wachen und Bewohner bleiben dort stehen oder gehen nie hinein, und Quests, die jemanden dorthin schicken, können hängen bleiben.
    .remedy = Öffne die Seite Wege. Dort steht jeder Ort mit dem, was verloren ist. Wo die spätere Mod nur die alten Wege des Spiels mitbringt, kann Mod Mallet die Wege der früheren Mod mit deinem Patch zurückholen. Anderswo sieh auf den Seiten beider Mods nach einem Kompatibilitäts-Patch, oder entscheide, welche der beiden Mods du für diese Orte behalten willst.

navmeshes-paths-stacked = Zwei Mods haben Wege übereinander gelegt
    .headline =
        { $game ->
            [yes] { $first } hat Wege über die des Spiels gelegt
           *[other] { $first } und { $second } haben Wege übereinander gelegt
        }, an { $count ->
            [one] 1 Ort
           *[other] { $count } Orten
        }
    .summary =
        { $game ->
            [yes] { $first } legt eigene Wege dorthin, wo das Spiel schon Wege hat, auf demselben Boden, ohne beide zu verbinden
           *[other] { $first } und { $second } legen beide eigene Wege an dieselben Stellen, auf demselben Boden, ohne sie zu verbinden
        } ({ $count ->
            [one] 1 Ort
           *[other] { $count } Orte
        }). Zum Beispiel in: { $places }. Angegeben ist ein Innenraum mit seinem internen Namen, draußen Weltraum und Zelle.
    .explanation = Das Spiel legt auf den Boden jedes Ortes ein unsichtbares Netz, über das Figuren ihren Weg finden: sein Navigationsnetz. Eine Mod, die etwas baut, ändert meist das Netz, das schon da ist. Hier hat eine Mod ein zweites, eigenes Netz über ein anderes gelegt, auf demselben Boden, und die beiden sind nicht verbunden. An jeder Stelle nimmt das Spiel nur eines davon. Figuren laufen dort deshalb seltsam, bleiben an einer unsichtbaren Kante stehen, stecken fest oder nehmen einen Umweg.
    .remedy = Öffne die Seite Wege: Dort steht jeder Ort mit beiden Netzen. Sieh auf den Seiten beider Mods nach einem Kompatibilitäts-Patch; genau dafür gibt es oft einen. Sonst entscheide, welche der beiden Mods du für diesen Ort behalten willst. Laufen die Figuren dort gut, ist nichts zu tun. Mod Mallet repariert das nicht selbst.

navmeshes-objects-without-paths = Eine Mod hat Dinge dorthin gestellt, wo Figuren gehen, ohne Wege dafür
    .headline =
        { $plugin } hat Dinge auf die Wege der Figuren gestellt, an { $count ->
            [one] 1 Ort
           *[other] { $count } Orten
        }
    .summary =
        { $plugin } hat { $objects ->
            [one] 1 Gebäude, eine Mauer oder Plattform
           *[other] { $objects } Gebäude, Mauern oder Plattformen
        } aufgestellt, ohne die Wege der Figuren dort zu ändern: Die Wege des Spiels laufen mitten hindurch, oder es gibt darauf Boden zum Gehen ohne Wege. Betroffen sind etwa { $metres } Quadratmeter, an { $count ->
            [one] 1 Ort
           *[other] { $count } Orten
        }. { $unmeasured ->
            [0] {""}
            [one] 1 Ding ist zu groß zum Ausmessen: Der Boden darauf ist in dieser Fläche nicht mitgezählt.
           *[other] { $unmeasured } Dinge sind zu groß zum Ausmessen: Der Boden darauf ist in dieser Fläche nicht mitgezählt.
        } Zum Beispiel in: { $places }. Angegeben ist ein Innenraum mit seinem internen Namen, draußen Weltraum und Zelle.
    .explanation = Das Spiel legt auf den Boden jedes Ortes ein unsichtbares Netz, über das Figuren ihren Weg finden: sein Navigationsnetz. Eine Mod, die etwas baut, sollte dieses Netz ändern, damit Figuren um ihre Mauern herum und auf ihre Böden hinauf gehen. Diese Mod hat ihre Dinge aufgestellt, ohne das zu tun. Figuren versuchen dann, geradewegs durch eine Mauer oder einen Felsen zu gehen, bleiben davor stehen oder betreten nie ein Deck oder einen Boden, den die Mod hinzugefügt hat.
    .remedy = Öffne die Seite Wege: Dort steht jeder Ort, und man sieht, wo die Wege des Spiels durch die Dinge der Mod laufen. Sieh auf der Seite der Mod nach einem Update oder Patch, der ihre Wege hinzufügt. Sonst kann Mod Mallet auf deinen Klick Wege für einen Ort bauen, als Versuch: Es schneidet die Wege um die Dinge der Mod heraus und legt neue um sie herum und auf ihre Böden. Sieh dir das Ergebnis in der Ansicht an, bevor du es behältst, und beobachte die Figuren dort im Spiel. Laufen sie dort gut, ist nichts zu tun.

navmeshes-paths-damaged = Einige Wege an einem Ort sind vergraben, stecken in Dingen oder hängen in der Luft
    .headline = Beschädigte Wege in { $place }
    .summary =
        In { $place } liegen { $buried ->
            [one] 1 Wegstück
           *[other] { $buried } Wegstücke
        } vergraben im Boden, { $inside ->
            [one] 1 Wegstück steckt
           *[other] { $inside } Wegstücke stecken
        } in einem festen Objekt, { $floating ->
            [one] 1 Wegstück hängt
           *[other] { $floating } Wegstücke hängen
        } in der Luft, ohne dass etwas darunter ist, und { $islands ->
            [one] 1 kleines Stück ist
           *[other] { $islands } kleine Stücke sind
        } vom Rest abgeschnitten. Ein Ort ist draußen mit Weltraum und Zelle angegeben, innen mit seinem internen Namen.
    .explanation = Das Spiel legt auf den Boden jedes Ortes ein unsichtbares Netz, über das Figuren ihren Weg finden: sein Navigationsnetz. Ändert eine Mod den Boden oder stellt etwas Großes hin, können Teile dieses Netzes unter den Boden, in einen Felsen oder eine Mauer oder hoch in die Luft geraten, wo nichts mehr zum Stehen ist. Figuren bleiben dort dann stehen oder nehmen einen langen Umweg. Die Wege des Spiels liegen an vielen Stellen ein Stück im Boden, das lässt Mod Mallet in Ruhe. Das ist nur ein Hinweis: Er senkt die Gesundheit deines Setups nicht.
    .remedy = Laufen die Figuren dort gut, ist nichts zu tun. Mod Mallet hat nur hingesehen; es ändert von sich aus nichts.

meshes-made-for-other-game = Modelle einer Mod wurden für ein anderes Spiel gemacht
    .headline =
        { $count ->
            [one] 1 Modell
           *[other] { $count } Modelle
        } für { $madeFor }
    .summary =
        { $count ->
            [one] Ein Modell dieser Mod liegt
           *[other] { $count } Modelle dieser Mod liegen
        } im Format von { $madeFor } vor, nicht in dem des Spiels, das du spielst{ $skinned ->
            [0] .
            [one] . Eines davon bewegt sich mit einem Skelett, wie Kleidung oder Rüstung – stürzt etwas ab oder bleibt unsichtbar, sieh zuerst nach diesem.
           *[other] . { $skinned } davon bewegen sich mit einem Skelett, wie Kleidung oder Rüstung – stürzt etwas ab oder bleibt unsichtbar, sieh zuerst nach diesen.
        } Zum Beispiel: { $examples }.
    .explanation = Ein Modell ist die 3D-Form eines Dings im Spiel. Jedes Spiel und jede Ausgabe eines Spiels liest Modelle in einer eigenen Variante des Formats. Mods für das ursprüngliche Skyrim von 2011 sind oft mit einigen unveränderten Modellen in die Special Edition gekommen, und auch viele gepflegte Mods bringen solche Modelle mit. Die meisten funktionieren. Manche nicht: Dann bleibt das Ding, zu dem sie gehören, unsichtbar, sieht falsch aus, oder das Spiel schließt sich, sobald es erscheint – am ehesten bei Kleidung, Rüstungen und Kreaturen, die sich mit einem Skelett bewegen. Dieser Hinweis ist eine Spur für den Fall, dass so etwas passiert, kein Zeichen, dass es passieren wird.
    .remedy = Nichts zu tun, solange das Spiel gut läuft. Stürzt etwas dieser Mod das Spiel ab oder bleibt unsichtbar, sieh auf der Seite der Mod nach einer Fassung für dein Spiel und installiere stattdessen diese. Gibt es keine, lassen sich die Modelle mit Cathedral Assets Optimizer umwandeln, einem kostenlosen Werkzeug genau dafür. Installiere die umgewandelten Dateien dann als eigene Mod, die diese überschreibt.

meshes-texture-missing = Modelle einer Mod verwenden Texturen, die im Spiel fehlen
    .headline =
        { $count ->
            [one] 1 Textur fehlt
           *[other] { $count } Texturen fehlen
        } für { $meshes ->
            [one] 1 Modell
           *[other] { $meshes } Modelle
        }
    .summary =
        { $meshes ->
            [one] Ein Modell dieser Mod verwendet
           *[other] { $meshes } Modelle dieser Mod verwenden
        } für Farbe oder Oberfläche { $count ->
            [one] eine Textur
           *[other] { $count } Texturen
        }, die keine Mod und kein Archiv in deinem Spiel mitbringt: { $examples }.{ $offCount ->
        [0] {""}
        [one] {" "}1 davon liegt in { $offMods }, installiert, aber ausgeschaltet.
       *[other] {" "}{ $offCount } davon liegen in { $offMods }, installiert, aber ausgeschaltet.
    }
    .explanation = Ein Modell ist die 3D-Form eines Dings; Farbe und feine Oberfläche bekommt es aus Texturen, eigenen Bilddateien, die das Modell nennt. Fehlt eine genannte Textur, malt das Spiel die Fläche grell lila, oder dunkel und flach, wo die Oberflächendetails fehlen. Meist ist dann ein Teil der Mod nicht installiert, zum Beispiel ihre Texturen in einem eigenen Download, oder die Mod gehört zu einer anderen Mod, die du nicht hast. Modelle, die eine Mod für eine Mod mitinstalliert, die du nicht verwendest, werden nie gezeigt; ihre fehlenden Texturen schaden dann nicht.
    .remedy = Nennt Mod Mallet eine Mod, die sie mitbringt, aber ausgeschaltet ist, schalte sie in Vortex ein. Sonst sieh auf der Seite der Mod nach Dateien, die dazugehören, etwa einem Textur-Download oder einer Mod, die sie braucht, und installiere sie. Gehören die Modelle zu einem Patch für eine Mod, die du nicht hast, kannst du sie lassen.

meshes-retexture-bypassed = Textur-Mod erreicht ersetzte Modelle nicht
    .headline =
        { $textureMod } erreicht { $count ->
            [one] 1 Modell
           *[other] { $count } Modelle
        } { $meshOrigin ->
            [unmanaged] ohne Mod-Manager
           *[mod] von { $meshMod }
        } nicht
    .summary =
        { $textureMod } ersetzt Texturen, die von { $count ->
            [one] 1 Modell
           *[other] { $count } Modellen
        } { $meshOrigin ->
            [unmanaged] ohne Mod-Manager
           *[mod] aus { $meshMod }
        } nicht mehr verwendet werden. { $count ->
            [one] Das neue Modell verweist
           *[other] Die neuen Modelle verweisen
        } stattdessen auf andere Texturen. Zum Beispiel: { $examples }.
    .explanation = Ein Modell (Mesh) nennt die Texturen, die es verwendet, über ihren Pfad. Eine Textur-Mod wirkt, indem sie neue Dateien unter den Pfaden bereitstellt, die die ursprünglichen Modelle nennen. Ersetzt eine andere Mod ein Modell und nennt ihre Fassung andere Pfade, meist Texturen im eigenen Ordner dieser Mod, erreicht die Textur-Mod das Objekt nicht mehr. Das Objekt behält sein Aussehen, während alles drumherum das neue bekommt: eine helle Mauer neben dunklen, ein scharfes Dach neben unscharfen. Wie stark das auffällt, hängt davon ab, wie verschieden die beiden Textursätze sind.
    .remedy = Prüfe, ob die Textur-Mod eine Option oder einen Patch für die Modell-Mod anbietet; viele tun das. Andernfalls entscheide, welches Aussehen du willst: Entferne die genannten Modelle der Modell-Mod, damit die ursprünglichen Modelle und die Textur-Mod greifen, oder behalte sie und nimm den Unterschied in Kauf.

assets-loose-over-archive = Lose Dateien überdecken Dateien im Archiv einer anderen Mod
    .headline =
        { $winnerOrigin ->
            [unmanaged] Dateien ohne Mod-Manager überdecken
           *[mod] { $winnerMod } überdeckt
        } { $count ->
            [one] 1 Datei
           *[other] { $count } Dateien
        } von { $archiveMod }
    .summary =
        { $winnerOrigin ->
            [unmanaged] Dateien, die kein Mod-Manager installiert hat,
           *[mod] Lose Dateien von { $winnerMod }
        } ersetzen { $count ->
            [one] 1 Datei
           *[other] { $count } Dateien
        } in { $archive } von { $archiveMod }. Zum Beispiel: { $examples }.
    .explanation = Eine Mod kann ihre Dateien in ein Archiv gepackt oder als lose Dateien mitbringen. Das Spiel zieht eine lose Datei immer derselben Datei in einem Archiv vor, egal in welcher Reihenfolge die Mods stehen. Mod-Manager zeigen Konflikte zwischen losen Dateien, diese Art aber nicht, weil eine Seite im Archiv verborgen ist. Oft ist das gewollt, etwa bei einem Texturpaket über einer älteren Mod. Zum Problem wird es, wenn nur ein Teil zusammengehöriger Dateien ersetzt wird, etwa ein Modell ohne seine Textur: Dann erscheinen Objekte lila oder an der falschen Stelle.
    .remedy = Nichts zu tun, wenn die losen Dateien gewinnen sollen. Sieht die Mod aus dem Archiv im Spiel kaputt aus, deaktiviere die Mod mit den losen Dateien oder sieh auf ihrer Seite nach, ob beide zusammenpassen.

assets-archive-over-archive = Ein Archiv überdeckt Dateien im Archiv einer anderen Mod
    .headline =
        { $winnerOrigin ->
            [unmanaged] { $winnerArchive }
           *[mod] { $winnerMod }
        } überdeckt { $count ->
            [one] 1 Datei
           *[other] { $count } Dateien
        } von { $archiveMod }
    .summary =
        { $winnerOrigin ->
            [unmanaged] { $winnerArchive }
           *[mod] { $winnerArchive } von { $winnerMod }
        } wird später geladen und ersetzt { $count ->
            [one] 1 Datei
           *[other] { $count } Dateien
        } in { $archive } von { $archiveMod }. Zum Beispiel: { $examples }.
    .explanation = Archive werden in der Reihenfolge der Plugins geladen, zu denen sie gehören. Enthalten zwei Archive dieselbe Datei, verwendet das Spiel die aus dem später geladenen. Mod-Manager zeigen das nicht, weil beide Seiten in Archiven verborgen sind. Harmlos ist es, wenn die spätere Mod auf der früheren aufbauen soll. Ein Problem ist es, wenn das spätere Archiv ältere Kopien von Dateien enthält, die es mit der früheren Mod teilt.
    .remedy = Nichts zu tun, wenn die spätere Mod gewinnen soll. Andernfalls ändere die Ladereihenfolge der beiden Plugins so, dass das gewünschte Archiv zuletzt geladen wird.

setup-file-unreadable = Eine Datei des Setups konnte nicht gelesen werden
    .headline = { $file } ist nicht lesbar
    .summary = { $file } konnte nicht gelesen werden: { $reason }
    .explanation = Mod Mallet hat diese Datei übersprungen. Probleme, an denen sie beteiligt ist, werden deshalb nicht gemeldet. Ist die Datei beschädigt, kann auch das Spiel Schwierigkeiten mit ihr haben. Meist steckt ein beschädigter Download dahinter.
    .remedy = Installiere die Mod, zu der die Datei gehört, neu. Kommt das Spiel mit der Datei zurecht und Mod Mallet nicht, melde das bitte.

setup-load-order-unknown = Die Ladereihenfolge konnte nicht gelesen werden
    .headline = Die Ladereihenfolge ist nicht lesbar
    .summary = Plugins und Archive wurden nicht geprüft: { $reason }
    .explanation = Mod Mallet muss wissen, welche Plugins aktiv sind und in welcher Reihenfolge das Spiel sie lädt. Ohne das lässt sich nicht sagen, welche Dateien und Einträge gewinnen, deshalb sind diese Prüfungen nicht gelaufen. Die übrigen Prüfungen sind davon nicht betroffen.
    .remedy = Starte das Spiel oder deinen Mod-Manager einmal, damit die Liste der Plugins geschrieben wird, und scanne dann erneut. Ist das Spiel an einem ungewöhnlichen Ort installiert, gib Mod Mallet den Ort an.

crashes-recent = Das Spiel ist kürzlich abgestürzt
    .headline =
        { $count ->
            [one] 1 Absturz
           *[other] { $count } Abstürze
        } in den letzten { $days } Tagen, zuletzt am { $last }
    .summary =
        Ein Crash-Logger hat { $count ->
            [one] einen Absturz
           *[other] { $count } Abstürze
        } des Spiels in den letzten { $days } Tagen aufgezeichnet, zuletzt am { $last }. Wo das Spiel versagt hat: { $examples }.
    .explanation = Ein Crash-Logger ist eine kleine Erweiterung des Script Extenders, die bei jedem Absturz einen Bericht schreibt. Der Bericht sagt, in welcher Programmdatei das Spiel versagt hat, und nennt, was in der Nähe war: Figuren, Objekte, Modelle und die Mods, aus denen sie stammen. Ihn zu lesen ist eine Frage der Wahrscheinlichkeit, nicht der Gewissheit. Mod Mallet sieht sich die Berichte der letzten Wochen an und sagt, auf welche Mods sie hindeuten; ein Absturz im Spiel selbst, bei dem nichts von einer Mod in der Nähe war, wird gezählt, aber niemandem angelastet.
    .remedy = Sieh dir die übrigen Meldungen zu Abstürzen an, falls es welche gibt. Stürzt das Spiel immer wieder an derselben Stelle ab, merke dir, was du gerade getan hast; das hilft jedem, der der Sache nachgeht.

crashes-in-dll = Das Spiel ist in einer Programmdatei einer Mod abgestürzt
    .headline =
        { $file }: { $count ->
            [one] 1 Absturz
           *[other] { $count } Abstürze
        } darin in letzter Zeit
    .summary =
        { $count ->
            [one] Ein Absturz in letzter Zeit, am { $last }, geschah
           *[other] { $count } Abstürze in letzter Zeit, zuletzt am { $last }, geschahen
        } in { $file }, einer Programmdatei, die eine Mod dem Script Extender hinzufügt.
    .explanation = Manche Mods bringen eine eigene Programmdatei mit, eine DLL, die der Script Extender ins Spiel lädt. Stürzt das Spiel ab, während es den Code dieser Datei ausführt, ist sie die wahrscheinlichste Ursache: Sie passt vielleicht nicht zur Version des Spiels, verträgt sich nicht mit einer anderen solchen Datei oder hat einen Fehler. Sicher ist das nicht: Die Datei kann auch von etwas anderem kaputte Daten bekommen haben.
    .remedy = Sieh auf der Seite der Mod nach einem Update und nach bekannten Problemen mit deiner Spielversion. Hören die Abstürze nicht auf, deaktiviere die Mod eine Weile und sieh, ob sie dann ausbleiben.

crashes-mod-involved = Absturzberichte deuten auf eine Mod hin
    .headline =
        { $count ->
            [one] 1 Absturzbericht deutet
           *[other] { $count } Absturzberichte deuten
        } auf diese Mod hin
    .summary =
        { $count ->
            [one] Ein Absturzbericht aus letzter Zeit, vom { $last }, nennt
           *[other] { $count } Absturzberichte aus letzter Zeit, zuletzt vom { $last }, nennen
        } Dinge dieser Mod in der Nähe des Absturzes: { $examples }.
    .explanation = Absturzberichte zählen auf, was gerade in Gebrauch war, als das Spiel versagt hat: Figuren, Objekte, Modelle und Programmdateien auf dem Weg zum Absturz. Tauchen dort Dinge einer Mod auf, kann die Mod beteiligt sein, etwa durch ein kaputtes Modell oder eine Figur mit ungewöhnlichem Aufbau. Sie kann auch nur zufällig in der Nähe gewesen sein, vor allem an belebten Orten. Je mehr Berichte auf dieselbe Mod deuten, desto wahrscheinlicher ist sie beteiligt.
    .remedy = Deuten mehrere Berichte auf diese Mod, sieh auf ihrer Seite nach bekannten Abstürzen und Patches. Um sicherzugehen, deaktiviere sie eine Weile oder meide den oben genannten Ort oder Gegenstand und sieh, ob die Abstürze ausbleiben.
mods-collides-widely = Vorschlag: Eine Mod kollidiert an vielen Orten mit anderen Mods
    .headline =
        Vorschlag: { $mod } kollidiert an { $count ->
            [one] 1 Ort
           *[other] { $count } Orten
        } mit anderen Mods
    .summary =
        { $objects } der { $total } Objekte, die { $mod } in die Welt stellt, stehen in oder an Objekten { $modCount ->
            [one] einer anderen Mod
           *[other] von { $modCount } anderen Mods
        }, an { $count } Orten: { $others }. Die Zahl hinter jeder Mod sagt, an wie vielen Orten sie mit { $mod } zusammenstößt. { $interiors ->
            [0] {""}
            [one] { $mod } richtet außerdem 1 eigenen Innenraum ein, den diese Mods kaum berühren, mit { $interiorObjects } Objekten: Schaltest du sie aus, ist dieser Raum weg. Behalte sie also und entscheide nur die Orte, an denen sie zusammenstoßen.
           *[other] { $mod } richtet außerdem { $interiors } eigene Innenräume ein, die diese Mods kaum berühren, mit { $interiorObjects } Objekten: Schaltest du sie aus, sind diese Räume weg. Behalte sie also und entscheide nur die Orte, an denen sie zusammenstoßen.
        } { $lootCount ->
            [0] {""}
           *[other] LOOT sagt dazu: { $loot }
        } { $dependentModCount ->
            [0] Kein Plugin einer anderen Mod baut auf { $mod } auf.
            [one] 1 andere Mod braucht { $mod }: { $dependents }. Entfernst du { $mod }, geht sie kaputt, außer du entfernst sie mit.
           *[other] { $dependentModCount } andere Mods brauchen { $mod }: { $dependents }. Entfernst du { $mod }, gehen sie kaputt, außer du entfernst sie mit.
        } { $assetCount ->
            [0] {""}
           *[other] Objekte anderer Mods zeigen Modelle, die nur { $mod } mitbringt ({ $assetUsers }); ohne sie würden sie fehlen.
        }
    .explanation = Das ist nur ein Vorschlag; kaputt ist nichts. Zwei Mods, die denselben Teil der Welt verändern, stellen ihre Gebäude, Bäume und Zäune dorthin, wo die andere schon etwas hat, auch Mods desselben Autors, wenn die eine dort nicht auf die andere abgestimmt ist. Ein paar solcher Orte sind normal und stehen einzeln unter den Kollisionen. Kollidiert eine Mod so oft, passen die beiden an diesen Orten so nicht zusammen, oder es fehlt ein Patch, der sie aufeinander abstimmt.
    .remedy = Entscheide, welche Fassung dieser Orte dir lieber ist. Nennt LOOT einen Patch, installiere ihn zuerst und scanne erneut. Ist dir die Fassung der anderen Mods lieber, behalte die Mod und lass sie in der Liste der Kollisionen an allen Orten auf einmal gegen die anderen Mods verlieren; schalte sie nur aus, wenn sie sonst nichts mitbringt, was du willst, etwa eigene Räume. Gefällt dir die Mod, behalte sie und suche auf ihrer Seite nach einem Patch, der sie mit den anderen Mods verträglich macht.

mods-mostly-overridden = Vorschlag: Von einer Mod kommt kaum etwas im Spiel an
    .headline = Vorschlag: Nur { $percent } % von { $mod } kommen im Spiel an
    .summary = Von den { $total } Teilen von { $mod }, die Mod Mallet verglichen hat, kommen nur { $surviving } im Spiel an. Den Rest ersetzen Mods, die später geladen werden: { $overriders }. Die Zahl hinter jeder sagt, wie viele Teile sie ersetzt.
    .explanation = Das ist nur ein Vorschlag; kaputt ist nichts. Ändern zwei Mods dasselbe, nimmt das Spiel die Fassung der Mod, die es später lädt. Mod Mallet hat die Objekte verglichen, die die Mod in die Welt stellt, die Figuren, die sie ändert, und die Dateien in ihren Archiven. Eine Mod kann noch mehr mitbringen, etwa Quests, Gegenstände oder Skripte; die sind hier nicht mitgezählt.
    .remedy = Fehlt dir im Spiel nichts von dieser Mod, kannst du sie in deinem Mod-Manager ausschalten; das macht das Setup übersichtlicher und lädt schneller. Sieh vorher auf ihrer Seite nach: Manche Mods werden von anderen gebraucht, und die würden dann nicht mehr funktionieren. Ist dir ihre Fassung lieber, lade ihr Plugin nach den oben genannten Mods.

mods-duplicates-another = Vorschlag: Eine Mod stellt größtenteils dieselben Objekte auf wie eine andere
    .headline = Vorschlag: Behalte { $mod } oder { $other }, nicht beide
    .summary =
        { $count } der { $total } Objekte, die { $mod } in die Welt stellt, stellt auch { $other } auf, dasselbe Modell am selben Ort. { $patchCount ->
            [0] Für { $mod } allein ist keine andere Mod gemacht.
            [one] Für { $mod } allein ist ein Plugin gemacht: { $patches }.
           *[other] Für { $mod } allein sind { $patchCount } Plugins gemacht: { $patches }.
        } { $otherPatchCount ->
            [0] Für { $other } allein ist keine andere Mod gemacht.
            [one] Für { $other } allein ist ein Plugin gemacht: { $otherPatches }.
           *[other] Für { $other } allein sind { $otherPatchCount } Plugins gemacht: { $otherPatches }.
        } { $lootCount ->
            [0] {""}
           *[other] LOOT sagt dazu: { $loot }
        }
    .explanation = Das ist nur ein Vorschlag; kaputt ist nichts. Sammlungen („all in one“) enthalten oft Mods, die es auch einzeln gibt, und zwei Mods können denselben Ort auf dieselbe Weise umbauen. Sind beide installiert, stehen dieselben Gebäude doppelt am selben Ort, und ihre Oberflächen flackern. Ein Plugin, das für eine der beiden gemacht ist, etwa ein Kompatibilitäts-Patch, funktioniert nur mit dieser, und das ist ein guter Grund, sie zu behalten.
    .remedy = Behalte die, die dir lieber ist, und schalte die andere in deinem Mod-Manager aus; nimm lieber die, für die die Patches gemacht sind, die du benutzt. Bevor du eine ausschaltest, sieh nach, ob sie etwas mitbringt, das der anderen fehlt, etwa einen Innenraum: Dann behalte beide und lass in der Liste der Kollisionen eine von ihnen an allen Orten auf einmal verlieren.

plugins-switched-off-but-loaded = Eine Mod, die du ausgeschaltet hast, ist noch im Spiel
    .headline = { $mod } ist ausgeschaltet, aber das Spiel lädt { $plugin } trotzdem
    .summary =
        { $mod } ist in deinem Mod-Manager ausgeschaltet, aber das Spiel lädt { $plugin } trotzdem. { $deployed ->
            [1] Dein Mod-Manager hat seit dem Ausschalten nicht bereitgestellt (Deploy), darum liegen ihre Dateien noch im Data-Ordner des Spiels: { $files }. Stelle in deinem Mod-Manager bereit, dann nimmt er sie heraus.
           *[other] { $fileCount ->
                [one] Eine Kopie ihres Plugins liegt
               *[other] Kopien ihrer Dateien liegen
            } noch im Data-Ordner des Spiels: { $files }. Dein Mod-Manager hat sie nicht dorthin gelegt: { $fileCount ->
                [one] Sie lag
               *[other] Sie lagen
            } schon vor der Installation der Mod im Ordner, und beim Ausschalten und Bereitstellen { $fileCount ->
                [one] ist sie
               *[other] sind sie
            } liegen geblieben.
        } Solange { $plugin } im Spiel ist, sind ihre Kollisionen echt und bleiben in der Liste; was du über sie entscheidest, bleibt für den Fall erhalten, dass du die Mod wieder einschaltest. { $dependentCount ->
            [0] {""}
            [one] Ein Plugin baut darauf auf: { $dependents }. Nimm es auch heraus, sonst startet das Spiel nicht mehr, sobald { $plugin } weg ist.
           *[other] { $dependentCount } Plugins bauen darauf auf: { $dependents }. Nimm sie auch heraus, sonst startet das Spiel nicht mehr, sobald { $plugin } weg ist.
        }
    .explanation = Wenn ein Mod-Manager eine Mod installiert, legt er ihre Dateien in den Data-Ordner des Spiels; schaltest du die Mod aus, nimmt er sie beim nächsten Bereitstellen wieder heraus. Bis dahin lädt das Spiel sie weiter. Und lag dort schon vorher eine Datei gleichen Namens, von einer Installation von Hand oder durch ein anderes Werkzeug, legt der Mod-Manager sie beiseite und legt sie zurück, wenn die Mod geht. Das Spiel findet das Plugin dann weiterhin, und der Mod-Manager lässt es in der Liste der aktiven Plugins. So oder so ist die Mod im Mod-Manager aus, im Spiel aber noch da.
    .remedy = Hat dein Mod-Manager noch nicht bereitgestellt, stelle bereit. Bleiben die Dateien, gehörten sie nicht dem Mod-Manager: Schalte das Plugin in seiner Plugin-Liste aus, zusammen mit den Plugins anderer Mods, die darauf aufbauen (Vortex kann von hier aus darum gebeten werden). Das Spiel lädt es dann nicht mehr, auch nicht das Archiv mit demselben Namen. Zum Aufräumen verschiebe die hier genannten Dateien danach aus dem Data-Ordner des Spiels, zum Beispiel in einen Ordner „_aussortiert“ daneben; lösche sie erst, wenn du sicher bist, dass nichts fehlt. Scanne danach erneut. Willst du die Mod doch, schalte sie in deinem Mod-Manager stattdessen wieder ein.

plugins-switched-off-left-behind = Dateien einer ausgeschalteten Mod liegen noch im Data-Ordner
    .headline = { $mod } ist aus dem Spiel, aber { $fileCount ->
        [one] eine Datei davon liegt
       *[other] { $fileCount } Dateien davon liegen
    } noch im Data-Ordner
    .summary = Das Spiel lädt { $plugin } nicht mehr, { $mod } ist also aus dem Spiel. Aber { $fileCount ->
        [one] diese Datei liegt
       *[other] diese Dateien liegen
    } noch im Data-Ordner des Spiels: { $files }. Dein Mod-Manager hat sie nicht dorthin gelegt, darum nimmt er sie auch nicht weg. Solange { $plugin } ausgeschaltet ist, { $fileCount ->
        [one] schadet sie
       *[other] schaden sie
    } nicht.
    .explanation = Eine Kopie, die schon vor der Installation einer Mod im Data-Ordner lag, legt der Mod-Manager beiseite, solange die Mod an ist, und legt sie zurück, wenn sie geht. Solche Reste vergisst man leicht: Schaltest du die Mod wieder ein, legt der Mod-Manager sie erneut beiseite; setzt du den Haken bei ihrem Plugin in der Plugin-Liste wieder, lädt das Spiel die alte Kopie.
    .remedy = Verschiebe die hier genannten Dateien aus dem Data-Ordner des Spiels, zum Beispiel in einen Ordner „_aussortiert“ daneben, und scanne erneut. Behalte sie, bis du sicher bist, dass nichts fehlt.

patch-hides-walkway = Der Patch von Mod Mallet versteckt etwas, worauf Figuren laufen
    .headline =
        Der Patch versteckt { $count ->
            [one] ein Objekt
           *[other] { $count } Objekte
        } von { $plugin }, auf { $count ->
            [one] dem
           *[other] denen
        } Figuren laufen
    .summary =
        Die Wege, denen die Figuren im Spiel folgen, führen über { $count ->
            [one] ein Objekt
           *[other] { $count } Objekte
        } von { $plugin }, die der Patch von Mod Mallet versteckt: { $objects }. { $triangles ->
            [one] Ein Wegstück liegt
           *[other] { $triangles } Wegstücke liegen
        } darauf, an { $placeCount ->
            [one] einem Ort
           *[other] { $placeCount } Orten
        }: { $places }. Diese Wege stammen aus { $navmeshes }. Angegeben ist ein Innenraum mit seinem internen Namen, draußen Weltraum und Zelle.{ $unreachable ->
            [0] {""}
            [one] {" "}Ein Ort, zu dem Figuren gehen, etwa eine Tür, ein Bett oder ein Sitz, ist nur über das Versteckte zu erreichen oder steht darauf: { $unreachableNames }.
           *[other] {" "}{ $unreachable } Orte, zu denen Figuren gehen, etwa Türen, Betten oder Sitze, sind nur über das Versteckte zu erreichen oder stehen darauf: { $unreachableNames }.
        }{ $longer ->
            [0] {""}
            [one] {" "}Ohne die Wege darüber erreichten Figuren einen anderen Ort nur auf einem viel längeren Weg.
           *[other] {" "}Ohne die Wege darüber erreichten Figuren { $longer } andere Orte nur auf viel längeren Wegen.
        }
    .explanation = Figuren im Spiel finden ihren Weg über ein unsichtbares Netz, das über allem liegt, worauf sie laufen können: über dem Boden, aber auch über Brücken, Stegen, Schiffsdecks und Treppen. Der Patch von Mod Mallet versteckt ein Objekt, indem er es unsichtbar macht und alle hindurchlässt, doch das Netz bleibt, wie es gemacht wurde. Wo es über ein verstecktes Deck, einen Steg oder eine Brücke führt, laufen Bewohner, Wachen, Begleiter und Tiere durch die Luft oder bleiben an der Kante hängen, und eine Quest, die jemanden hinüberschickt, kann stehen bleiben. Du selbst fällst dort hindurch, wo das Objekt war.
    .remedy = Entscheide, was dir hier wichtiger ist. Behalte das Objekt: Lass auf der Seite der Kollisionen stattdessen das Objekt der anderen Mod weichen, oder behalte beide. Oder nimm es bewusst in Kauf, wenn dort niemand laufen muss, etwa auf einem Schiff, das niemand betritt. Oder repariere die Wege: Wo die Warnung auf der Seite der Kollisionen oder beim Durchgehen erscheint, nimmt „Wege reparieren“ die Wege über dem Objekt heraus und legt neue auf den Boden darunter, und zeigt beides, bevor du wählst.

plugins-game-rewrote-load-order = Das Spiel hat deine Ladereihenfolge umgeschrieben und Plugins ausgeschaltet
    .headline = { $game } hat beim letzten Start { $count ->
        [one] 1 Plugin
       *[other] { $count } Plugins
    } ausgeschaltet
    .summary = { $game } hat beim letzten Start deine Ladereihenfolge umgeschrieben und { $count ->
        [one] 1 Plugin
       *[other] { $count } Plugins
    } ausgeschaltet ({ $plugins }), weil { $cause ->
        [missing-master] { $count ->
            [one] es
           *[other] sie
        } { $masters } { $count ->
            [one] braucht
           *[other] brauchen
        }, { $masterCount ->
            [one] das
           *[other] die
        } das Spiel nicht lädt. { $masterModCount ->
            [0] { $masterCount ->
                [one] Es ist
               *[other] Sie sind
            } nicht installiert: Installiere die Mod, die { $masterCount ->
                [one] es
               *[other] sie
            } enthält, oder schalte { $count ->
                [one] das Plugin
               *[other] diese Plugins
            } aus.
           *[other] { $masterMods } { $masterModCount ->
                [one] enthält
               *[other] enthalten
            } { $masterCount ->
                [one] es
               *[other] sie
            }, { $masterModCount ->
                [one] ist
               *[other] sind
            } aber ausgeschaltet. Schalte { $masterMods } ein, oder schalte { $count ->
                [one] das Plugin
               *[other] diese Plugins
            } aus.
        }
        [not-found] { $count ->
            [one] seine Datei
           *[other] ihre Dateien
        } nicht im Data-Ordner { $count ->
            [one] liegt
           *[other] liegen
        }.
        [unreadable] es { $count ->
            [one] seine Datei
           *[other] ihre Dateien
        } nicht als Plugin lesen kann.
        [too-many] mehr Plugins eingeschaltet sind, als es laden kann.
        [mixed] einige davon { $masters } brauchen, das Spiel lädt sie aber nicht, und es die anderen gar nicht laden konnte.
       *[other] es { $count ->
            [one] es
           *[other] sie
        } nicht laden konnte; warum, konnte Mod Mallet nicht herausfinden.
    }{ $manager ->
        [vortex] {" "}Die Knöpfe unten erledigen beides in Vortex, wenn du sie anklickst. Wenn Vortex meldet, dass ein anderes Programm deine Ladereihenfolge geändert hat: Das war { $game }, nicht Mod Mallet.
       *[other] {""}
    }
    .explanation = Bevor das Spiel startet, schreibt dein Mod-Manager die Liste der Plugins, die das Spiel lädt: Plugins.txt. Findet das Spiel ein Plugin, das es nicht laden kann, meist eines, das ein anderes, fehlendes Plugin braucht, schaltet es dieses Plugin aus und schreibt die Liste selbst neu. Beim nächsten Start findet dein Mod-Manager eine Liste, die er nicht selbst geschrieben hat, und meldet, dass ein anderes Programm deine Ladereihenfolge geändert hat. Dieses Programm war das Spiel, nicht Mod Mallet: Mod Mallet liest die Liste nur. Bis das geklärt ist, überspringt das Spiel diese Plugins bei jedem Start, und was sie ändern, fehlt in deinem Spiel.
    .remedy = Braucht das Plugin ein anderes, fehlendes Plugin, schalte die Mod ein oder installiere sie, die es enthält. Brauchst du das Plugin nicht, schalte es stattdessen in deinem Mod-Manager aus. So oder so schreibt dein Mod-Manager die Liste danach neu, und das Spiel lässt sie in Ruhe. Fragt dein Mod-Manager, ob er die Änderung eines anderen Programms übernehmen soll, kannst du zustimmen: Das Spiel hat nur ausgeschaltet, was es nicht laden konnte.

plugins-stray-in-data = Ein Plugin liegt im Data-Ordner, das kein Mod-Manager dorthin gelegt hat
    .headline = { $plugin } liegt im Data-Ordner des Spiels, aber dein Mod-Manager hat es nicht dorthin gelegt
    .summary = Das Spiel lädt { $plugin }, doch keine Mod in deinem Mod-Manager bringt es mit. { $fileCount ->
        [one] Betroffen ist nur diese Datei: { $files }.
       *[other] Betroffen sind diese Dateien: { $files }.
    }{ $twinCount ->
        [one] { " " }Eine ausgeschaltete Mod, { $twin }, hat ein Plugin mit demselben Namen.
       *[other] { "" }
    }
    .explanation = Dateien, die schon vor dem Mod-Manager im Data-Ordner lagen oder von Hand dorthin kopiert wurden, bleiben dort, wenn der Mod-Manager Mods installiert. Am häufigsten ist eine alte Kopie einer Mod, die der Mod-Manager jetzt noch einmal installiert: Das Spiel lädt dann zwei Fassungen derselben Mod, und was die eine ändert, kann die andere zurücknehmen. Mod Mallet kann eine vergessene Kopie nicht von etwas unterscheiden, das du willst, darum sagt es es nur, statt etwas zu tun.
    .remedy = Wenn du die Datei nicht kennst, verschiebe das Plugin und die gleichnamigen Archive aus dem Data-Ordner des Spiels, zum Beispiel in einen Ordner „_aussortiert“ daneben, und scanne erneut. Behalte sie, bis du sicher bist, dass nichts fehlt. Willst du die Mod, installiere sie über deinen Mod-Manager.
