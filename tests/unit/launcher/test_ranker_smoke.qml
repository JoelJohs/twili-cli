import QtQuick 2.15
import "../../../src/quickshell/files/twili/panels/launcher/launcher_ranker.js" as Ranker

Item {
    id: root

    Component.onCompleted: {
        console.log("=== Ejecutando Smoke Test en motor QML nativo ===");

        if (typeof Ranker.rankEntries !== "function") {
            console.error("FAIL: Ranker.rankEntries no está definido como función");
            Qt.quit();
            return;
        }

        var sampleEntries = [
            { id: "firefox.desktop", name: "Firefox", comment: "Web Browser", exec: "firefox" },
            { id: "kitty.desktop", name: "Kitty", comment: "Terminal", exec: "kitty" }
        ];

        var history = {};
        var results = Ranker.rankEntries("fire", sampleEntries, history);

        if (!results || results.length === 0 || results[0].id !== "firefox.desktop") {
            console.error("FAIL: rankEntries('fire') no priorizó firefox.desktop");
            Qt.quit();
            return;
        }

        console.log("PASS: Ranker ejecutado correctamente dentro del motor QML nativo.");
        Qt.quit();
    }
}
