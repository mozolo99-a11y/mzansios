#include "startbackend.hpp"

#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusPendingCall>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QDir>
#include <QDirIterator>
#include <QFileInfo>
#include <QProcess>
#include <QSettings>
#include <QStandardPaths>
#include <QSysInfo>

#include <algorithm>
#include <pwd.h>
#include <unistd.h>

StartBackend::StartBackend(QObject *parent)
    : QObject(parent)
{
    const QString login = QString::fromLocal8Bit(qgetenv("USER"));
    m_userName = login.isEmpty() ? QDir::home().dirName() : login;

    QString fullName;
    if (const struct passwd *pw = ::getpwuid(::getuid()); pw != nullptr && pw->pw_gecos != nullptr) {
        fullName = QString::fromLocal8Bit(pw->pw_gecos).section(QLatin1Char(','), 0, 0).trimmed();
    }
    m_fullName = fullName.isEmpty() ? m_userName : fullName;
    m_hostName = QSysInfo::machineHostName();

    const QStringList parts = m_fullName.split(QLatin1Char(' '), Qt::SkipEmptyParts);
    if (parts.size() >= 2) {
        m_avatarInitials = (parts.first().left(1) + parts.at(1).left(1)).toUpper();
    } else {
        m_avatarInitials = m_fullName.left(2).toUpper();
    }

    loadSettings();
    scanApplications();
}

QString StartBackend::settingsPath()
{
    return QStandardPaths::writableLocation(QStandardPaths::ConfigLocation) + QStringLiteral("/mzansi-startrc");
}

QStringList StartBackend::defaultPinned()
{
    return {
        QStringLiteral("org.kde.dolphin.desktop"),
        QStringLiteral("org.kde.konsole.desktop"),
        QStringLiteral("mzansi-settings.desktop"),
        QStringLiteral("systemsettings.desktop"),
    };
}

void StartBackend::loadSettings()
{
    QSettings settings(settingsPath(), QSettings::IniFormat);
    settings.beginGroup(QStringLiteral("Start"));
    if (settings.contains(QStringLiteral("pinned"))) {
        m_pinned = settings.value(QStringLiteral("pinned")).toStringList();
    } else {
        m_pinned = defaultPinned();
    }
    if (settings.contains(QStringLiteral("recent"))) {
        m_recent = settings.value(QStringLiteral("recent")).toStringList();
    }
    settings.endGroup();
    m_pinned.removeDuplicates();
    m_recent.removeDuplicates();
    m_recent = m_recent.mid(0, 8);
}

void StartBackend::saveSettings()
{
    const QString path = settingsPath();
    QDir().mkpath(QFileInfo(path).absolutePath());
    QSettings settings(path, QSettings::IniFormat);
    settings.beginGroup(QStringLiteral("Start"));
    settings.setValue(QStringLiteral("pinned"), m_pinned);
    settings.setValue(QStringLiteral("recent"), m_recent);
    settings.endGroup();
    settings.sync();
}

void StartBackend::scanApplications()
{
    QList<DesktopEntry> discovered;
    const QStringList directories = {
        QStandardPaths::writableLocation(QStandardPaths::AppDataLocation) + QStringLiteral("/applications"),
        QStringLiteral("/usr/local/share/applications"),
        QStringLiteral("/usr/share/applications"),
        QStandardPaths::writableLocation(QStandardPaths::GenericDataLocation) + QStringLiteral("/flatpak/exports/share/applications"),
        QStringLiteral("/var/lib/flatpak/exports/share/applications"),
    };

    // Higher-priority directories are scanned first. A desktop id seen there
    // masks lower-priority files even when the override is NoDisplay/Hidden.
    QStringList seenIds;
    for (const QString &directory : directories) {
        if (!QDir(directory).exists()) {
            continue;
        }
        QDirIterator iterator(directory, {QStringLiteral("*.desktop")}, QDir::Files, QDirIterator::Subdirectories);
        while (iterator.hasNext()) {
            const QString path = iterator.next();
            const QString id = QDir(directory).relativeFilePath(path);
            if (seenIds.contains(id)) {
                continue;
            }
            seenIds.append(id);
            DesktopEntry entry = DesktopEntry::fromFile(path, id);
            if (entry.isLaunchable()) {
                discovered.append(entry);
            }
        }
    }

    std::sort(discovered.begin(), discovered.end(), [](const DesktopEntry &a, const DesktopEntry &b) {
        const int byName = QString::localeAwareCompare(a.name, b.name);
        return byName != 0 ? byName < 0 : a.id < b.id;
    });
    m_entries = std::move(discovered);
}

const DesktopEntry *StartBackend::findEntry(const QString &id) const
{
    for (const DesktopEntry &entry : m_entries) {
        if (entry.id == id) {
            return &entry;
        }
    }
    return nullptr;
}

QVariantList StartBackend::applications() const
{
    QVariantList list;
    list.reserve(m_entries.size());
    for (const DesktopEntry &entry : m_entries) {
        QVariantMap map;
        map.insert(QStringLiteral("id"), entry.id);
        map.insert(QStringLiteral("name"), entry.name);
        map.insert(QStringLiteral("genericName"), entry.genericName);
        map.insert(QStringLiteral("comment"), entry.comment);
        map.insert(QStringLiteral("icon"), entry.icon.isEmpty() ? QStringLiteral("application-x-executable") : entry.icon);
        map.insert(QStringLiteral("desktopFile"), entry.desktopFile);
        map.insert(QStringLiteral("categories"), entry.categories);
        map.insert(QStringLiteral("keywords"), entry.keywords);
        map.insert(QStringLiteral("terminal"), entry.terminal);
        map.insert(QStringLiteral("pinned"), m_pinned.contains(entry.id));
        const int recentIndex = m_recent.indexOf(entry.id);
        map.insert(QStringLiteral("recent"), recentIndex >= 0);
        map.insert(QStringLiteral("recentIndex"), recentIndex);
        list.append(map);
    }
    return list;
}

QStringList StartBackend::pinnedIds() const
{
    return m_pinned;
}

QStringList StartBackend::recentIds() const
{
    return m_recent;
}

QString StartBackend::userName() const
{
    return m_userName;
}

QString StartBackend::fullName() const
{
    return m_fullName;
}

QString StartBackend::hostName() const
{
    return m_hostName;
}

QString StartBackend::avatarInitials() const
{
    return m_avatarInitials;
}

QString StartBackend::errorMessage() const
{
    return m_errorMessage;
}

void StartBackend::setError(const QString &message)
{
    if (m_errorMessage == message) {
        return;
    }
    m_errorMessage = message;
    emit errorMessageChanged();
}

void StartBackend::clearError()
{
    setError(QString());
}

bool StartBackend::launch(const QString &id)
{
    const DesktopEntry *entry = findEntry(id);
    if (entry == nullptr) {
        setError(tr("Application not found: %1").arg(id));
        return false;
    }

    QStringList command = entry->command();
    if (command.isEmpty()) {
        setError(tr("“%1” has an invalid launch command.").arg(entry->name));
        return false;
    }

    if (entry->terminal) {
        QString terminal = QStandardPaths::findExecutable(QStringLiteral("konsole"));
        if (terminal.isEmpty()) {
            terminal = QStandardPaths::findExecutable(QStringLiteral("xterm"));
        }
        if (terminal.isEmpty()) {
            setError(tr("No terminal emulator is installed for “%1”.").arg(entry->name));
            return false;
        }
        command.prepend(QStringLiteral("-e"));
        command.prepend(terminal);
    }

    const QString program = command.takeFirst();
    QString workingDirectory = entry->path;
    if (workingDirectory.isEmpty() || !QFileInfo(workingDirectory).isDir()) {
        workingDirectory = QDir::homePath();
    }

    // Detach the child and bind its stdin/stdout/stderr to /dev/null. Using a
    // configured QProcess (rather than the static startDetached overload) is
    // important when Mzansi Start itself was launched by the Plasma applet's
    // executable data engine: the engine captures this process's streams in a
    // pipe, and a child inheriting that pipe can die from SIGPIPE once the menu
    // exits and the pipe's read end closes.
    QProcess process;
    process.setProgram(program);
    process.setArguments(command);
    process.setWorkingDirectory(workingDirectory);
    process.setStandardInputFile(QProcess::nullDevice());
    process.setStandardOutputFile(QProcess::nullDevice());
    process.setStandardErrorFile(QProcess::nullDevice());
    qint64 pid = 0;
    if (!process.startDetached(&pid)) {
        setError(tr("Could not launch “%1”.").arg(entry->name));
        return false;
    }

    clearError();
    m_recent.removeAll(id);
    m_recent.prepend(id);
    m_recent = m_recent.mid(0, 8);
    saveSettings();
    emit recentChanged();
    emit applicationsChanged();
    return true;
}

void StartBackend::togglePin(const QString &id)
{
    if (findEntry(id) == nullptr) {
        return;
    }
    if (m_pinned.contains(id)) {
        m_pinned.removeAll(id);
    } else {
        m_pinned.append(id);
    }
    saveSettings();
    emit pinnedChanged();
    emit applicationsChanged();
}

void StartBackend::refresh()
{
    loadSettings();
    scanApplications();
    emit pinnedChanged();
    emit recentChanged();
    emit applicationsChanged();
}

void StartBackend::openSettings()
{
    if (!launch(QStringLiteral("systemsettings.desktop"))) {
        // launch() already set an error; this branch keeps the intent explicit.
        return;
    }
}

void StartBackend::requestSessionAction(const QString &method)
{
    const QDBusMessage message = QDBusMessage::createMethodCall(
        QStringLiteral("org.kde.Shutdown"),
        QStringLiteral("/Shutdown"),
        QStringLiteral("org.kde.Shutdown"),
        method);
    QDBusPendingCall pending = QDBusConnection::sessionBus().asyncCall(message);
    auto *watcher = new QDBusPendingCallWatcher(pending, this);
    connect(watcher, &QDBusPendingCallWatcher::finished, this, [this, method](QDBusPendingCallWatcher *self) {
        const QDBusPendingReply<> reply = *self;
        if (reply.isError()) {
            setError(tr("Session action “%1” failed: %2").arg(method, reply.error().message()));
        } else {
            clearError();
        }
        self->deleteLater();
    });
}

void StartBackend::sessionLogout()
{
    requestSessionAction(QStringLiteral("logout"));
}

void StartBackend::sessionReboot()
{
    requestSessionAction(QStringLiteral("logoutAndReboot"));
}

void StartBackend::sessionPowerOff()
{
    requestSessionAction(QStringLiteral("logoutAndShutdown"));
}
