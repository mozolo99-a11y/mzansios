#pragma once

#include <QObject>
#include <QString>

/// Minimal bridge used only to prove that the Qt 6 / KF6 / QML toolchain builds
/// and executes in the Mzansi OS builder. It is not a product component.
class SmokeBridge final : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QString coreVersion READ coreVersion CONSTANT)
    Q_PROPERTY(QString engineName READ engineName CONSTANT)
    Q_PROPERTY(QString kf6RoundTrip READ kf6RoundTrip CONSTANT)

public:
    explicit SmokeBridge(QObject *parent = nullptr);

    [[nodiscard]] QString coreVersion() const;
    [[nodiscard]] QString engineName() const;
    [[nodiscard]] QString kf6RoundTrip() const;
};
