#include "explorerbackend.hpp"
#include "themeimageprovider.hpp"

#include <QGuiApplication>
#include <QIcon>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickWindow>
#include <QTimer>
#include <QUrl>

int main(int argc, char **argv)
{
    QGuiApplication app(argc, argv);

    // Optional arguments:
    //   mzansi-explorer [location]         open a folder or URL (file path, smb://, sftp://...)
    //   --location <url-or-path>           same, explicit form
    //   --fullscreen                       deterministic full-screen window for UI tests
    //   --screenshot <file>                offscreen capture, then exit
    QString screenshotPath;
    QString initialLocation;
    bool fullscreenMode = false;
    const QStringList arguments = app.arguments();
    for (int i = 1; i < arguments.size(); ++i) {
        const QString &argument = arguments.at(i);
        if (argument == QStringLiteral("--screenshot") && i + 1 < arguments.size()) {
            screenshotPath = arguments.at(++i);
        } else if (argument == QStringLiteral("--location") && i + 1 < arguments.size()) {
            initialLocation = arguments.at(++i);
        } else if (argument == QStringLiteral("--fullscreen")) {
            fullscreenMode = true;
        } else if (!argument.startsWith(QLatin1Char('-')) && initialLocation.isEmpty()) {
            initialLocation = argument;
        }
    }
    const bool screenshotMode = !screenshotPath.isEmpty();

    app.setApplicationName(QStringLiteral("mzansi-explorer"));
    app.setApplicationDisplayName(QStringLiteral("Mzansi Explorer"));
    app.setOrganizationName(QStringLiteral("Mzansi OS"));
    app.setDesktopFileName(QStringLiteral("mzansi-explorer"));

    QIcon::setThemeName(QStringLiteral("breeze"));
    QIcon::setFallbackThemeName(QStringLiteral("hicolor"));
    app.setWindowIcon(QIcon::fromTheme(QStringLiteral("mzansi-logo")));

    ExplorerBackend backend;
    if (!initialLocation.isEmpty()) {
        backend.openUrl(initialLocation);
    }

    QQmlApplicationEngine engine;
    engine.addImageProvider(QStringLiteral("theme"), new ThemeImageProvider);
    engine.rootContext()->setContextProperty(QStringLiteral("backend"), &backend);
    engine.rootContext()->setContextProperty(QStringLiteral("initialFullscreen"), fullscreenMode);

    engine.load(QUrl(QStringLiteral("qrc:/qml/Main.qml")));
    if (engine.rootObjects().isEmpty()) {
        return 1;
    }
    auto *window = qobject_cast<QQuickWindow *>(engine.rootObjects().constFirst());
    if (window == nullptr) {
        return 1;
    }
    if (fullscreenMode) {
        window->showFullScreen();
    } else {
        window->show();
    }

    if (screenshotMode) {
        QTimer::singleShot(1200, &app, [window, screenshotPath]() {
            const QImage image = window->grabWindow();
            if (!image.isNull()) {
                image.save(screenshotPath, "PNG");
            } else {
                qWarning("mzansi-explorer: screenshot capture failed");
            }
            QCoreApplication::quit();
        });
    }
    return app.exec();
}
