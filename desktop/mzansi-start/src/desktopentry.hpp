#pragma once

#include <QString>
#include <QStringList>

/// A single parsed freedesktop.org desktop entry from an applications directory.
/// Only the keys needed by Mzansi Start are interpreted; unknown keys are ignored.
struct DesktopEntry
{
    QString id;
    QString desktopFile;
    QString name;
    QString genericName;
    QString comment;
    QString icon;
    QString exec;
    QString path;
    QString categories;
    QString keywords;
    QStringList onlyShowIn;
    QStringList notShowIn;
    QString tryExec;
    bool terminal = false;
    bool noDisplay = false;
    bool hidden = false;
    bool valid = false;

    /// Parse the [Desktop Entry] group from a .desktop file.
    static DesktopEntry fromFile(const QString &filePath, const QString &desktopId);

    /// Whether this entry should be offered as a launchable application on a
    /// KDE Plasma desktop. Checks Type/NoDisplay/Hidden/OnlyShowIn/NotShowIn and
    /// TryExec availability.
    [[nodiscard]] bool isLaunchable() const;

    /// Resolve the Exec= line into program + arguments: quote handling, removal
    /// of field codes, and %% unescaping. An empty list means the line is unusable.
    /// Terminal=true is not applied here; the backend decides how to wrap it.
    [[nodiscard]] QStringList command() const;

    /// Split a Desktop Entry Exec value into argv without applying field codes.
    static QStringList splitExec(const QString &commandLine);

    /// Expand/remove desktop field codes from one argument.
    [[nodiscard]] QString expandFieldCodes(const QString &argument) const;
};
