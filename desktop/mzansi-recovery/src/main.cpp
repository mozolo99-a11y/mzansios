#include "recoverybackend.hpp"

#include <QGuiApplication>
#include <QIcon>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickWindow>
#include <QTimer>

int main(int argc, char **argv)
{
    QGuiApplication app(argc, argv);

    QString screenshotPath;
    bool fullscreenMode = false;
    const QStringList arguments = app.arguments();
    for (int i = 1; i < arguments.size(); ++i) {
        const QString &argument = arguments.at(i);
        if (argument == QStringLiteral("--screenshot") && i + 1 < arguments.size()) {
            screenshotPath = arguments.at(++i);
        } else if (argument == QStringLiteral("--fullscreen")) {
            fullscreenMode = true;
        }
    }
    const bool screenshotMode = !screenshotPath.isEmpty();

    app.setApplicationName(QStringLiteral("mzansi-recovery-manager"));
    app.setApplicationDisplayName(QStringLiteral("Mzansi Recovery Manager"));
    app.setOrganizationName(QStringLiteral("Mzansi OS"));
    app.setDesktopFileName(QStringLiteral("mzansi-recovery"));

    QIcon::setThemeName(QStringLiteral("breeze"));
    QIcon::setFallbackThemeName(QStringLiteral("hicolor"));
    app.setWindowIcon(QIcon::fromTheme(QStringLiteral("mzansi-logo")));

    RecoveryBackend backend;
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
    QTimer::singleShot(120, &backend, [&backend]() { backend.refresh(); });
    if (screenshotMode) {
        QTimer::singleShot(1100, &app, [window, screenshotPath]() {
            const QImage image = window->grabWindow();
            if (!image.isNull()) {
                image.save(screenshotPath, "PNG");
            } else {
                qWarning("mzansi-recovery: screenshot capture failed");
            }
            QCoreApplication::quit();
        });
    }
    return app.exec();
}
