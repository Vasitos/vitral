// The menu Plasma itself opens on an icon of the desktop, over an invisible window that covers the monitor.
// Arguments: the folder, the file, the monitor, the point of the click, and where the name of the icon is (x y width).
import QtQuick
import QtQuick.Controls
import org.kde.kquickcontrolsaddons
import org.kde.layershell as Shell
import org.kde.private.desktopcontainment.folder

Window {
    id: over

    readonly property var args: Qt.application.arguments.slice(-8)
    property int row: -1
    property bool listed: false
    // Being the owner of what was copied: the clipboard empties when its owner leaves.
    property bool copied: false

    // Only once it has the keyboard does Wayland let it open a menu.
    function open() {
        if (row >= 0 || !listed || !focus.activeFocus)
            return;
        const wanted = new URL(args[1]).href;
        for (let i = 0; i < model.rowCount() && row < 0; i++)
            if (new URL(model.data(model.index(i, 0), 0x07A263FF).url).href === wanted) // KDirModel::FileItemRole
                row = i;
        if (row < 0)
            return Qt.exit(0);
        try {
            model.setSelected(row);
            for (const name of ["cut", "copy"])
                model.action(name).triggered.connect(() => copied = true);
            model.openContextMenu(spot, Qt.NoModifier, false);
        } catch (e) {
            console.warn(e);
            Qt.exit(3);
        }
    }

    // What was chosen goes on without this window: the program ends by itself when its dialogs and its work do.
    function leave() {
        if (name.visible)
            return;
        flags |= Qt.WindowTransparentForInput;
        Shell.Window.keyboardInteractivity = Shell.Window.KeyboardInteractivityNone;
        end.start();
    }

    screen: Qt.application.screens.find(s => s.name === args[2]) ?? Qt.application.screens[0]
    visible: true
    color: "transparent"
    flags: Qt.FramelessWindowHint
    Shell.Window.layer: Shell.Window.LayerOverlay
    Shell.Window.anchors: Shell.Window.AnchorTop | Shell.Window.AnchorBottom | Shell.Window.AnchorLeft | Shell.Window.AnchorRight
    Shell.Window.exclusionZone: -1
    Shell.Window.keyboardInteractivity: Shell.Window.KeyboardInteractivityExclusive
    onActiveChanged: if (!active && row >= 0) leave()

    // An invisible window that covers everything must never stay.
    Timer {
        interval: 3000
        running: true
        onTriggered: if (over.row < 0) Qt.exit(3)
    }

    Timer {
        id: end
        interval: 400
        onTriggered: over.copied ? over.hide() : over.close()
    }

    Clipboard {
        onContentChanged: if (over.copied && !over.visible) Qt.quit()
    }

    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        onPressed: name.visible ? name.accepted() : over.leave()
    }

    Item {
        id: focus
        focus: true
        // The menu takes the focus, and gives it back when it closes.
        onActiveFocusChanged: if (activeFocus) over.row < 0 ? over.open() : over.leave()
        Keys.onEscapePressed: over.leave()
    }

    Item {
        id: spot
        x: over.args[3]
        y: over.args[4]
        width: 1
        height: 1
    }

    TextField {
        id: name
        visible: false
        width: Math.max(over.args[7], Math.min(contentWidth + leftPadding + rightPadding + 8, 400))
        x: Math.max(0, Math.min(Number(over.args[5]) + (over.args[7] - width) / 2, over.width - width))
        y: over.args[6]
        horizontalAlignment: TextInput.AlignHCenter
        function done() {
            visible = false;
            over.leave();
        }
        onAccepted: {
            model.rename(over.row, text);
            done();
        }
        Keys.onEscapePressed: done()
    }

    FolderModel {
        id: model
        url: over.args[0]
        usedByContainment: true
        onListingCompleted: {
            over.listed = true;
            over.open();
        }
        onRequestRename: {
            name.text = data(index(over.row, 0), 0);
            name.visible = true;
            name.forceActiveFocus();
            name.select(0, fileExtensionBoundary(over.row));
        }
    }
}
