#include "installerbackend.hpp"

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

    // Arguments:
    //   mzansi-app-installer <installer.exe|installer.msi>
    //   --file <path>              installer to inspect (same as positional)
    //   --arg <value>              pass an argument to the installer (repeatable, for managed/automated installs)
    //   --screenshot <file>        capture the window after inspection and exit (visual regression)
    //   --fullscreen               open full screen (deterministic VM tests)
    QString filePath;
    QString screenshotPath;
    QStringList installerArguments;
    bool fullscreenMode = false;
    const QStringList arguments = app.arguments();
    for (int i = 1; i < arguments.size(); ++i) {
        const QString &argument = arguments.at(i);
        if (argument == QStringLiteral("--file") && i + 1 < arguments.size()) {
            filePath = arguments.at(++i);
        } else if (argument == QStringLiteral("--arg") && i + 1 < arguments.size()) {
            installerArguments.append(arguments.at(++i));
        } else if (argument == QStringLiteral("--screenshot") && i + 1 < arguments.size()) {
            screenshotPath = arguments.at(++i);
        } else if (argument == QStringLiteral("--fullscreen")) {
            fullscreenMode = true;
        } else if (!argument.startsWith(QLatin1Char('-')) && filePath.isEmpty()) {
            filePath = argument;
        }
    }
    if (filePath.startsWith(QStringLiteral("file://"))) {
        filePath = QUrl(filePath).toLocalFile();
    }

    app.setApplicationName(QStringLiteral("mzansi-app-installer"));
    app.setApplicationDisplayName(QStringLiteral("Mzansi App Installer"));
    app.setOrganizationName(QStringLiteral("Mzansi OS"));
    app.setDesktopFileName(QStringLiteral("mzansi-app-installer"));

    QIcon::setThemeName(QStringLiteral("breeze"));
    QIcon::setFallbackThemeName(QStringLiteral("hicolor"));
    app.setWindowIcon(QIcon::fromTheme(QStringLiteral("mzansi-logo")));

    InstallerBackend backend;
    backend.setInstallerArguments(installerArguments);
    QQmlApplicationEngine engine;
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
    if (!filePath.isEmpty()) {
        QTimer::singleShot(80, &backend, [&backend, filePath]() { backend.inspect(filePath); });
    }
    if (!screenshotPath.isEmpty()) {
        QTimer::singleShot(1100, &app, [window, screenshotPath]() {
            const QImage image = window->grabWindow();
            if (!image.isNull()) {
                image.save(screenshotPath, "PNG");
            } else {
                qWarning("mzansi-app-installer: screenshot capture failed");
            }
            QCoreApplication::quit();
        });
    }
    return app.exec();
}
