#include "startbackend.hpp"
#include "themeimageprovider.hpp"

#include <QGuiApplication>
#include <QIcon>
#include <QLocalServer>
#include <QLocalSocket>
#include <QMargins>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickWindow>
#include <QScreen>
#include <QTimer>
#include <QUrl>

#include <LayerShellQt/Window>

#include <unistd.h>

namespace
{
QString instanceSocketName()
{
    return QStringLiteral("mzansi-start-%1").arg(static_cast<qulonglong>(::getuid()));
}
} // namespace

int main(int argc, char **argv)
{
    QGuiApplication app(argc, argv);
    qInfo("mzansi-start: launching (pid %lld)", static_cast<long long>(::getpid()));

    // Offscreen visual-regression aid: --screenshot <file> renders the menu,
    // saves the window as PNG, and exits. Not used in normal desktop sessions.
    QString screenshotPath;
    const QStringList arguments = app.arguments();
    for (int i = 1; i + 1 < arguments.size(); ++i) {
        if (arguments.at(i) == QStringLiteral("--screenshot")) {
            screenshotPath = arguments.at(i + 1);
        }
    }
    const bool testMode = !screenshotPath.isEmpty();

    app.setApplicationName(QStringLiteral("mzansi-start"));
    app.setApplicationDisplayName(QStringLiteral("Mzansi Start"));
    app.setOrganizationName(QStringLiteral("Mzansi OS"));
    app.setDesktopFileName(QStringLiteral("mzansi-start"));

    QIcon::setThemeName(QStringLiteral("breeze"));
    QIcon::setFallbackThemeName(QStringLiteral("hicolor"));
    app.setWindowIcon(QIcon::fromTheme(QStringLiteral("mzansi-logo")));

    // Single-instance toggle: if an instance is already open, ask it to close
    // and exit. The panel button therefore toggles the menu like Windows Start.
    const QString socketName = instanceSocketName();
    {
        QLocalSocket probe;
        probe.connectToServer(socketName);
        if (probe.waitForConnected(250)) {
            probe.write("close\n");
            probe.flush();
            probe.waitForBytesWritten(250);
            return 0;
        }
    }
    QLocalServer::removeServer(socketName);
    QLocalServer server;
    server.setSocketOptions(QLocalServer::UserAccessOption);
    if (!server.listen(socketName)) {
        qWarning("mzansi-start: could not create single-instance socket: %s", qPrintable(server.errorString()));
    }

    QQuickWindow::setDefaultAlphaBuffer(true);

    StartBackend backend;
    QQmlApplicationEngine engine;
    engine.addImageProvider(QStringLiteral("theme"), new ThemeImageProvider);
    engine.rootContext()->setContextProperty(QStringLiteral("backend"), &backend);
    engine.rootContext()->setContextProperty(QStringLiteral("testMode"), testMode);

    const QUrl url(QStringLiteral("qrc:/qml/Main.qml"));
    engine.load(url);
    if (engine.rootObjects().isEmpty()) {
        return 1;
    }
    auto *window = qobject_cast<QQuickWindow *>(engine.rootObjects().constFirst());
    if (window == nullptr) {
        return 1;
    }

    if (QGuiApplication::platformName().startsWith(QStringLiteral("wayland"))) {
        if (LayerShellQt::Window *layer = LayerShellQt::Window::get(window)) {
            LayerShellQt::Window::Anchors anchors;
            anchors.setFlag(LayerShellQt::Window::AnchorLeft);
            anchors.setFlag(LayerShellQt::Window::AnchorBottom);
            layer->setAnchors(anchors);
            layer->setLayer(LayerShellQt::Window::LayerOverlay);
            layer->setKeyboardInteractivity(LayerShellQt::Window::KeyboardInteractivityExclusive);
            layer->setScope(QStringLiteral("mzansi-start"));
            // Layer-shell anchors within the area left free by the panel's
            // exclusive zone, so only a small gap above the panel is needed.
            layer->setMargins(QMargins(16, 0, 0, 6));
        }
    } else if (QScreen *screen = window->screen()) {
        // Plain X11/offscreen fallback (layer-shell is Wayland-only): place the
        // window above the lower-left corner like a Start menu.
        const QRect available = screen->availableGeometry();
        window->setPosition(available.x() + 16, available.y() + qMax(0, available.height() - window->height() - 58));
    }

    QObject::connect(&server, &QLocalServer::newConnection, &app, [&server, window]() {
        while (QLocalSocket *connection = server.nextPendingConnection()) {
            connection->close();
            connection->deleteLater();
        }
        window->close();
        QCoreApplication::quit();
    });

    window->show();
    if (testMode) {
        QTimer::singleShot(900, &app, [window, screenshotPath]() {
            const QImage image = window->grabWindow();
            if (!image.isNull()) {
                image.save(screenshotPath, "PNG");
            } else {
                qWarning("mzansi-start: screenshot capture failed");
            }
            QCoreApplication::quit();
        });
    }
    return app.exec();
}
