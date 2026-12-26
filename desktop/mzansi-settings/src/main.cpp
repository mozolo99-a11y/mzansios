#include "settingsbackend.hpp"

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
    //   mzansi-settings <page-id>          open a hub page (for Start/desktop links)
    //   --page <page-id>                   same, explicit form
    //   --query <text>                     pre-fill the settings search box
    //   --fullscreen                       open full screen (deterministic UI tests)
    //   --screenshot <file>                offscreen visual-regression capture, then exit
    QString screenshotPath;
    QString pageId;
    QString initialQuery;
    bool fullscreenMode = false;
    const QStringList arguments = app.arguments();
    for (int i = 1; i < arguments.size(); ++i) {
        const QString &argument = arguments.at(i);
        if (argument == QStringLiteral("--screenshot") && i + 1 < arguments.size()) {
            screenshotPath = arguments.at(++i);
        } else if (argument == QStringLiteral("--page") && i + 1 < arguments.size()) {
            pageId = arguments.at(++i);
        } else if (argument == QStringLiteral("--query") && i + 1 < arguments.size()) {
            initialQuery = arguments.at(++i);
        } else if (argument == QStringLiteral("--fullscreen")) {
            fullscreenMode = true;
        } else if (!argument.startsWith(QLatin1Char('-')) && pageId.isEmpty()) {
            pageId = argument;
        }
    }
    const bool screenshotMode = !screenshotPath.isEmpty();

    app.setApplicationName(QStringLiteral("mzansi-settings"));
    app.setApplicationDisplayName(QStringLiteral("Mzansi Settings"));
    app.setOrganizationName(QStringLiteral("Mzansi OS"));
    app.setDesktopFileName(QStringLiteral("mzansi-settings"));

    QIcon::setThemeName(QStringLiteral("breeze"));
    QIcon::setFallbackThemeName(QStringLiteral("hicolor"));
    app.setWindowIcon(QIcon::fromTheme(QStringLiteral("mzansi-logo")));

    SettingsBackend backend;
    QQmlApplicationEngine engine;
    engine.rootContext()->setContextProperty(QStringLiteral("backend"), &backend);
    engine.rootContext()->setContextProperty(QStringLiteral("initialPage"), pageId);
    engine.rootContext()->setContextProperty(QStringLiteral("initialQuery"), initialQuery);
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
        QTimer::singleShot(900, &app, [window, screenshotPath]() {
            const QImage image = window->grabWindow();
            if (!image.isNull()) {
                image.save(screenshotPath, "PNG");
            } else {
                qWarning("mzansi-settings: screenshot capture failed");
            }
            QCoreApplication::quit();
        });
    }
    return app.exec();
}
