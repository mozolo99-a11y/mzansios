#pragma once

#include "desktopentry.hpp"

#include <QList>
#include <QObject>
#include <QStringList>
#include <QVariantList>

/// Backend for the Mzansi Start application menu.
///
/// It discovers XDG desktop entries, keeps pinned/recent state in a per-user
/// config file, launches applications without invoking a shell, and drives
/// session shutdown through the KDE session D-Bus service.
class StartBackend final : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QVariantList applications READ applications NOTIFY applicationsChanged)
    Q_PROPERTY(QStringList pinnedIds READ pinnedIds NOTIFY pinnedChanged)
    Q_PROPERTY(QStringList recentIds READ recentIds NOTIFY recentChanged)
    Q_PROPERTY(QString userName READ userName CONSTANT)
    Q_PROPERTY(QString fullName READ fullName CONSTANT)
    Q_PROPERTY(QString hostName READ hostName CONSTANT)
    Q_PROPERTY(QString avatarInitials READ avatarInitials CONSTANT)
    Q_PROPERTY(QString errorMessage READ errorMessage NOTIFY errorMessageChanged)

public:
    explicit StartBackend(QObject *parent = nullptr);

    [[nodiscard]] QVariantList applications() const;
    [[nodiscard]] QStringList pinnedIds() const;
    [[nodiscard]] QStringList recentIds() const;
    [[nodiscard]] QString userName() const;
    [[nodiscard]] QString fullName() const;
    [[nodiscard]] QString hostName() const;
    [[nodiscard]] QString avatarInitials() const;
    [[nodiscard]] QString errorMessage() const;

    /// Launch an application by desktop file id (e.g. org.kde.dolphin.desktop).
    Q_INVOKABLE bool launch(const QString &id);

    /// Add or remove an application from the pinned section.
    Q_INVOKABLE void togglePin(const QString &id);

    /// Rescan desktop entries and reload pinned/recent state from disk.
    Q_INVOKABLE void refresh();

    /// Clear the current transient error message.
    Q_INVOKABLE void clearError();

    /// Open KDE System Settings.
    Q_INVOKABLE void openSettings();

    /// Session actions via org.kde.Shutdown.
    Q_INVOKABLE void sessionLogout();
    Q_INVOKABLE void sessionReboot();
    Q_INVOKABLE void sessionPowerOff();

signals:
    void applicationsChanged();
    void pinnedChanged();
    void recentChanged();
    void errorMessageChanged();

private:
    static QStringList defaultPinned();
    static QString settingsPath();
    void loadSettings();
    void saveSettings();
    void scanApplications();
    void setError(const QString &message);
    void requestSessionAction(const QString &method);
    [[nodiscard]] const DesktopEntry *findEntry(const QString &id) const;

    QList<DesktopEntry> m_entries;
    QStringList m_pinned;
    QStringList m_recent;
    QString m_errorMessage;
    QString m_userName;
    QString m_fullName;
    QString m_hostName;
    QString m_avatarInitials;
};
